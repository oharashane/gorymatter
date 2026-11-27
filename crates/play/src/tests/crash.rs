//! Physical car crashes (D-171; the owner, 2026-11-14: "car crashes must be physical"): what a
//! crash does to whoever sits in the car, measured on their own body in its seat.
//!
//! `crash_run` drives a car into a wall (or brakes it hard, or over a kerb) with its driver and,
//! if asked, a passenger, and follows each one's body: the most it slowed (g, over three ticks),
//! the speed it lost in a quarter second, whether it left its seat and how, alive or dead, and
//! where it ended against the car. `crashes_table` (ignored) prints the table D-171 records.

use super::*;
use crate::seats::Car;

/// Where these measures stand: the far floor east of the town (its top at 0).
const AT: Vec3 = Vec3::new(1000.0, 0.0, 0.0);

/// What a crash is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum What {
    /// Nose first into a wall square across its way.
    Wall,
    /// S held from the speed on open ground.
    Brake,
    /// Over a kerb 15 cm high.
    Kerb,
}

/// How one occupant came out of it.
#[derive(Debug, Default, Clone)]
pub(super) struct Who {
    /// The most their body slowed over three ticks (g), and the most speed (3D) it lost within a
    /// quarter second (km/h).
    pub peak_g: f32,
    pub lost: f32,
    /// When they were thrown from the seat, when they died (s after the start), and whether they
    /// died at all.
    pub thrown: Option<f32>,
    pub died: Option<f32>,
    /// Where their body ended, in the car's frame (its left +x, up +y, ahead +z), and how far
    /// from the car's middle; whether that is inside the car's box.
    pub local: Vec3,
    pub off: f32,
    pub inside: bool,
    /// What they were at the end: "seat", "thrown", "walk", "dead".
    pub mode: &'static str,
}

/// What one crash did.
#[derive(Debug, Default, Clone)]
pub(super) struct CrashRun {
    /// The car's speed as it began to lose it (km/h), the most its chassis lost in a quarter second
    /// by `ignition::crash_speed` (the rule D-77 judged a death by, km/h), the most it slowed over
    /// three ticks (g).
    pub met: f32,
    pub car_lost: f32,
    pub car_g: f32,
    pub driver: Who,
    pub passenger: Option<Who>,
    /// Its windscreen still on, it blew up.
    pub glass: bool,
    pub blew: bool,
}

fn mode_word(m: Mode) -> &'static str {
    match m {
        Mode::Drive { .. } | Mode::Ride { .. } | Mode::Beam { .. } => "seat",
        Mode::Thrown { .. } => "thrown",
        Mode::Bubble { .. } => "bubble",
        Mode::Walk => "walk",
        Mode::Dead { .. } => "dead",
    }
}

/// Where player `k`'s body is and how fast it goes: their seat body in a car, their thrown body,
/// their corpse's head dead, their feet on foot.
pub(super) fn body_of(g: &Game, k: usize) -> Option<(Vec3, Vec3)> {
    let at = |b: BodyId| {
        g.world
            .body(b)
            .ok()
            .map(|b| (Vec3::from(b.position()), Vec3::from(b.linear_velocity())))
    };
    match g.players[k].mode {
        Mode::Drive { veh } => at(g.vehs[veh].seat.as_ref()?.body),
        Mode::Ride { .. } => {
            let id = g.players[k].id;
            at(g.riders.iter().find(|r| r.id == id)?.seat.as_ref()?.body)
        }
        Mode::Thrown { body, .. } | Mode::Bubble { body, .. } => at(body),
        // (a body left in its seat is drawn where its seat body is, its parts posed, D-171)
        Mode::Dead { obj, .. } => {
            // (left in the car: where its seat body is; a ragdoll: its head)
            if let Some(s) = g.crash.seated.iter().find(|s| s.parts.contains(&obj)) {
                return at(s.body);
            }
            let o = g.objs.get(obj)?;
            match (o.body, o.fixed) {
                (Some(b), _) => at(b),
                (None, Some((p, _))) => Some((p, Vec3::ZERO)),
                _ => None,
            }
        }
        Mode::Walk => {
            let c = g.world.character(g.players[k].character?).ok()?;
            Some((Vec3::from(c.position()), Vec3::from(c.linear_velocity())))
        }
        Mode::Beam { .. } => None,
    }
}

/// A game on the far floor with two players (the horde and the spiders sent away), a `what` set up
/// ahead of a fresh `model` facing +z, player 0 at its wheel with its engine running and, with
/// `passenger`, player 1 in its first passenger seat; its slot.
pub(super) fn set_up(model: &str, what: What, passenger: bool) -> (Game, usize) {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    for _ in 0..2 {
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        g.join(tx);
    }
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(60.0, 1.0, 400.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(AT.x, -1.0, AT.z))
                .friction(0.9),
        )
        .unwrap();
    match what {
        What::Wall => {
            g.world
                .create_body(
                    &Shape::new_box(oxijolt::Vec3::new(8.0, 2.5, 0.5)).unwrap(),
                    &BodySettings::new_static()
                        .position(v3(AT + Vec3::new(0.0, 2.5, 0.5)))
                        .friction(0.8),
                )
                .unwrap();
        }
        What::Kerb => {
            g.world
                .create_body(
                    &Shape::new_box(oxijolt::Vec3::new(8.0, 0.075, 0.3)).unwrap(),
                    &BodySettings::new_static()
                        .position(v3(AT + Vec3::new(0.0, 0.075, 0.3)))
                        .friction(0.8),
                )
                .unwrap();
        }
        What::Brake => {}
    }
    crate::tests::smart::clear(&mut g);
    // (the muscle car and the track car are made at the first step, D-110)
    g.step();
    let slot = g
        .vehs
        .iter()
        .position(|v| v.model == model)
        .or_else(|| g.roadster_slot())
        .expect("a slot");
    let model: &'static str = match g.vehs.iter().position(|v| v.model == model) {
        Some(s) => g.vehs[s].model,
        None => Box::leak(model.to_string().into_boxed_str()),
    };
    let group = g.vehs[slot].group;
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
    tune(&mut file);
    g.despawn_vehicle(slot);
    // (its front 12 m short of the wall)
    let start = AT - Vec3::Z * 14.0;
    let slot = g
        .spawn_vehicle(model, file, group, start, 0.0, false, None)
        .unwrap();
    for _ in 0..60 {
        g.step();
    }
    g.enter_running(0, slot).expect("at the wheel");
    // (in the gear a driver would be in at the speed it is sent at, `gear_for`, set by `crash_run`)
    // (beside the driver where it has a seat for one)
    if passenger && g.passenger_seats(Car::Jolt(slot)) > 0 {
        g.ride_shotgun_in(1, Car::Jolt(slot), 0)
            .expect("in the passenger seat");
    }
    for _ in 0..40 {
        g.step();
    }
    (g, slot)
}

/// Every body of car `slot` and of whoever sits in it, set going at `v`.
pub(super) fn launch(g: &mut Game, slot: usize, v: Vec3) {
    let veh = &g.vehs[slot];
    let bodies: Vec<BodyId> = std::iter::once(veh.built.chassis)
        .chain(veh.built.panels.iter().map(|p| p.body))
        .chain(veh.seat.as_ref().map(|s| s.body))
        .chain(
            g.riders
                .iter()
                .filter(|r| r.car == Car::Jolt(slot))
                .filter_map(|r| r.seat.as_ref().map(|s| s.body)),
        )
        .collect();
    for b in bodies {
        if let Ok(mut b) = g.world.body_mut(b) {
            b.activate();
            let _ = b.set_linear_velocity(v.into());
        }
    }
}

/// Follows player `k`'s body a tick: their g over three ticks and their quarter second's speed.
struct Follow {
    vels: VecDeque<Vec3>,
    speeds: VecDeque<f32>,
    who: Who,
}

impl Follow {
    fn new() -> Self {
        Follow {
            vels: VecDeque::new(),
            speeds: VecDeque::new(),
            who: Who::default(),
        }
    }

    fn tick(&mut self, g: &Game, k: usize, t: f32) {
        let mode = g.players[k].mode;
        if self.who.thrown.is_none() && matches!(mode, Mode::Thrown { .. }) {
            self.who.thrown = Some(t);
        }
        if self.who.died.is_none() && matches!(mode, Mode::Dead { .. }) {
            self.who.died = Some(t);
            // (a body made anew: its speeds start again)
            self.vels.clear();
            self.speeds.clear();
        }
        // (on foot again they are out of it: a character's speed is the walk's; dead in a seat,
        // their parts are drawn on a body whose speed the seat body's is)
        if matches!(mode, Mode::Walk) || self.who.died.is_some() {
            return;
        }
        let Some((_, v)) = body_of(g, k) else {
            self.vels.clear();
            self.speeds.clear();
            return;
        };
        if !v.is_finite() {
            return;
        }
        self.vels.push_back(v);
        if self.vels.len() > 4 {
            self.vels.pop_front();
        }
        if self.vels.len() == 4 {
            let a = (self.vels[3] - self.vels[0]).length() / (3.0 * DT) / 9.81;
            self.who.peak_g = self.who.peak_g.max(a);
        }
        let s = v.length();
        self.speeds.push_back(s);
        if self.speeds.len() > RAM_TICKS {
            self.speeds.pop_front();
        }
        let was = self.speeds.iter().copied().fold(0.0, f32::max);
        self.who.lost = self.who.lost.max((was - s) * 3.6);
    }

    fn end(mut self, g: &Game, k: usize, slot: usize) -> Who {
        let (cp, cr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap_or_default();
        let at = body_of(g, k).map_or(Vec3::NAN, |b| b.0);
        let local = cr.inverse() * (at - cp);
        let (lo, hi) = g.vehs[slot].bounds;
        self.who.local = local;
        self.who.off = local.length();
        self.who.inside = local.cmpge(lo).all() && local.cmple(hi).all();
        self.who.mode = mode_word(g.players[k].mode);
        self.who
    }
}

/// `model` driven at `kmh` into `what`, with a passenger if asked, followed `secs` s.
pub(super) fn crash_run(model: &str, kmh: f32, what: What, passenger: bool, secs: f32) -> CrashRun {
    let (mut g, slot) = set_up(model, what, passenger);
    if what == What::Brake {
        g.players[0].input.f = -1.0;
    }
    // (in the gear a driver would be in at that speed, the lowest under 90% of its redline, as the
    // loop's measure has it: in first at 100 km/h its engine was dragged past its redline and blew
    // up 2.5 s on, D-47)
    if !g.vehs[slot].file.engine.electric {
        let file = &g.vehs[slot].file;
        let top = file.gearbox.ratios.len() as i32;
        let rpm = |n: i32| {
            kmh / 3.6 / file.wheels.radius
                * file.gearbox.ratios[(n - 1) as usize]
                * file.gearbox.final_ratio
                * 60.0
                / std::f32::consts::TAU
        };
        let gear = (1..=top)
            .find(|&n| rpm(n) < 0.9 * file.engine.rpm[1])
            .unwrap_or(top);
        g.set_gear(slot, gear);
    }
    launch(&mut g, slot, Vec3::Z * kmh / 3.6);
    let passenger = passenger && g.riding(1).is_some();
    let mut run = CrashRun::default();
    let (mut driver, mut rider) = (Follow::new(), Follow::new());
    let mut car_speeds: VecDeque<f32> = VecDeque::new();
    let mut car_vels: VecDeque<Vec3> = VecDeque::new();
    let chassis = g.vehs[slot].built.chassis;
    for i in 0..(secs / DT) as usize {
        g.step();
        let t = (i + 1) as f32 * DT;
        if let Ok(b) = g.world.body(chassis) {
            let v = Vec3::from(b.linear_velocity());
            let s = ignition::crash_speed(v, Quat::from(b.rotation()));
            car_speeds.push_back(s);
            if car_speeds.len() > RAM_TICKS {
                car_speeds.pop_front();
            }
            let was = car_speeds.iter().copied().fold(0.0, f32::max);
            if (was - s) * 3.6 > run.car_lost {
                run.car_lost = (was - s) * 3.6;
                run.met = was * 3.6;
            }
            car_vels.push_back(v);
            if car_vels.len() > 4 {
                car_vels.pop_front();
            }
            if car_vels.len() == 4 {
                let a = (car_vels[3] - car_vels[0]).length() / (3.0 * DT) / 9.81;
                run.car_g = run.car_g.max(a);
            }
        }
        // (`CRASH_TRACE=1`: each tick, the car's speed and the driver's body against the car)
        if std::env::var_os("CRASH_TRACE").is_some() {
            let (cp, cr) = pose(&g.world, chassis).unwrap_or_default();
            let cv = g
                .world
                .body(chassis)
                .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
            let b = body_of(&g, 0);
            let weld = seat_weld(&g, 0)
                .and_then(|w| g.world.constraint(w).ok())
                .map_or(0.0, |c| Vec3::from(c.total_lambda_position()).length() / DT);
            println!(
                "CRASHTRACE {t:.3} s car {:.1} km/h up {:.2}; driver {} at {:?} going {:.1} km/h; weld {:.1} kN; in its cabin {}",
                cv.length() * 3.6,
                (cr * Vec3::Y).y,
                mode_word(g.players[0].mode),
                b.map(|b| {
                    let l = cr.inverse() * (b.0 - cp);
                    [
                        (l.x * 100.0).round() / 100.0,
                        (l.y * 100.0).round() / 100.0,
                        (l.z * 100.0).round() / 100.0,
                    ]
                }),
                b.map_or(0.0, |b| b.1.length() * 3.6),
                weld / 1000.0,
                b.is_some_and(|b| g.in_cabin(slot, b.0))
            );
        }
        driver.tick(&g, 0, t);
        if passenger {
            rider.tick(&g, 1, t);
        }
        run.blew |= g.vehs[slot].burning;
    }
    run.glass = g.vehs[slot]
        .built
        .panels
        .iter()
        .find(|p| p.id == "windscreen")
        .is_some_and(|p| p.weld.is_some());
    run.driver = driver.end(&g, 0, slot);
    if passenger {
        run.passenger = Some(rider.end(&g, 1, slot));
    }
    run
}

fn who_line(w: &Who) -> String {
    format!(
        "{:.0} g, {:.0} km/h lost; thrown {}, died {}; ends {} at ({:.2}, {:.2}, {:.2}) {:.2} m from its middle, {}",
        w.peak_g,
        w.lost,
        w.thrown.map_or("no".into(), |t| format!("{t:.2} s")),
        w.died.map_or("no".into(), |t| format!("{t:.2} s")),
        w.mode,
        w.local.x,
        w.local.y,
        w.local.z,
        w.off,
        if w.inside { "inside" } else { "outside" }
    )
}

pub(super) fn crash_line(model: &str, kmh: f32, what: What, r: &CrashRun) -> String {
    format!(
        "CRASH {model} {what:?} at {kmh:.0} km/h ({:.0} mph): met {:.0} km/h; car {:.0} g, {:.0} km/h lost (crash_speed); windscreen on {}, blew up {}; DRIVER {}{}",
        kmh / 1.609_344,
        r.met,
        r.car_g,
        r.car_lost,
        r.glass,
        r.blew,
        who_line(&r.driver),
        r.passenger
            .as_ref()
            .map_or(String::new(), |p| format!("; PASSENGER {}", who_line(p)))
    )
}

fn list(k: &str, or: &str) -> Vec<String> {
    std::env::var(k)
        .unwrap_or_else(|_| or.to_string())
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// `cargo test -p play --release crashes_table -- --ignored --nocapture`: each model
/// (`CRASH_MODELS`) into a wall at each speed (`CRASH_KMH`), braking hard from 100 and over a kerb
/// at 50, a passenger beside the driver where the car has a seat for one (`CRASH_RIDER=0` not);
/// one line each.
#[test]
#[ignore]
fn crashes_table() {
    let rider = std::env::var("CRASH_RIDER").map_or(true, |v| v != "0");
    let secs: f32 = std::env::var("CRASH_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(4.0);
    for model in list("CRASH_MODELS", "sedan,cyber,bus") {
        let mut runs: Vec<(What, f32)> = list("CRASH_KMH", "30,40,50,70,100,130")
            .iter()
            .filter_map(|s| s.parse().ok())
            .map(|k| (What::Wall, k))
            .collect();
        if std::env::var_os("CRASH_WALL_ONLY").is_none() {
            runs.push((What::Brake, 100.0));
            for k in list("CRASH_KERB", "50") {
                if let Ok(k) = k.parse() {
                    runs.push((What::Kerb, k));
                }
            }
        }
        for (what, kmh) in runs {
            let r = crash_run(&model, kmh, what, rider, secs);
            println!("{}", crash_line(&model, kmh, what, &r));
        }
    }
}

/// The welds holding player `k`'s seat body (their driver's or passenger's), if they sit in one.
fn seat_weld(g: &Game, k: usize) -> Option<ConstraintId<FixedConstraint>> {
    match g.players[k].mode {
        Mode::Drive { veh } => g.vehs[veh].seat.as_ref().map(|s| s.weld),
        Mode::Ride { .. } => {
            let id = g.players[k].id;
            g.riders
                .iter()
                .find(|r| r.id == id)
                .and_then(|r| r.seat.as_ref().map(|s| s.weld))
        }
        _ => None,
    }
}

/// D-171: killed in a parked sedan (as a round or a blast kills, D-84, D-77), the driver's body
/// stays in the seat, slumped and drawn for everyone, the seat taken: E at the driver's door does
/// not seat anyone, the seat is not free; pulled out (`body_out_of_seat`, what the hands' and doors'
/// `pull_out` calls, D-172) it is a body among the dead where it was, the seat free again.
#[test]
fn killed_in_a_parked_car_the_body_stays_in_its_seat() {
    let (mut g, slot) = set_up("sedan", What::Brake, false);
    let car = Car::Jolt(slot);
    let (seat_at, _) = pose(&g.world, g.vehs[slot].seat.as_ref().unwrap().body).unwrap();
    let corpses = g.corpses.len();
    g.kill_aboard(0, crate::stats::Cause::Car);
    for _ in 0..60 {
        g.step();
    }
    let dead = matches!(g.players[0].mode, Mode::Dead { .. });
    let held = g.seat_occupant(car, None);
    let body = match held {
        Some(crate::hands::Occupant::Body(b)) => b,
        other => panic!("a body in the seat: {other:?}"),
    };
    let (at, _) = pose(&g.world, body).unwrap();
    // (drawn: its parts' poses on the body, the head over the seat)
    let s = g.crash.seated.iter().find(|s| s.body == body).unwrap();
    let head = g.objs[s.parts[h::HEAD]].fixed.map(|f| f.0);
    let watched = matches!(g.players[0].mode, Mode::Dead { obj, .. } if obj == s.parts[h::HEAD]);
    // E at the driver's door, player 1 beside it
    let door = g.door_at(car, None);
    let (cp, cr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    crate::seats::tests::put(&mut g, 1, cp + cr * Vec3::new(1.6, 0.0, 0.2));
    for _ in 0..10 {
        g.step();
    }
    // (E opens its door, D-172; E again would seat you)
    g.look_at(1, door);
    crate::seats::tests::press_e(&mut g, 1);
    for _ in 0..45 {
        g.step();
    }
    g.look_at(1, g.door_at(car, None));
    let offered = g.usable(1);
    crate::seats::tests::press_e(&mut g, 1);
    let got_in = matches!(g.players[1].mode, Mode::Drive { .. });
    let free_before = g.seat_free(car, None);
    let hold = g.body_out_of_seat(body).expect("pulled out");
    g.step();
    let free_after = g.seat_free(car, None);
    let still_a_box = g.crash.seated.iter().any(|s| s.body == body) && g.corpses.len() == corpses;
    // (taken out by its door: the test sets it 2.5 m out on the driver's side, as a hand would
    // bring it; clear of the car it is a body among the dead)
    let out = cp + cr * Vec3::new(2.5, 0.3, -0.15);
    let _ = g
        .world
        .body_mut(hold[0])
        .map(|mut b| b.set_position(v3(out), oxijolt::Activation::Activate));
    g.step();
    let made = g.corpses.last().map(|c| c.parts[h::PELVIS]);
    let pelvis = made
        .and_then(|p| pose(&g.world, p))
        .map_or(Vec3::NAN, |p| p.0);
    println!(
        "CRASH killed parked: dead {dead}; the body in the seat {:.3} m from where the seat body sat; head drawn at {head:?}; watched from its head {watched}; E at the door offered {offered:?}, got in {got_in}; seat free {free_before}; pulled out: seat free {free_after}, a body in the car still {still_a_box}; set 2.5 m out: a body among the dead ({} more), its pelvis {:.2} m from where it was set",
        at.distance(seat_at),
        g.corpses.len() - corpses,
        pelvis.distance(out)
    );
    assert!(dead && watched);
    assert!(at.distance(seat_at) < 0.15, "in its seat");
    assert!(
        head.is_some_and(|h| h.distance(seat_at) < 1.0),
        "drawn on it"
    );
    assert!(
        !got_in && offered.is_none() && !free_before,
        "the seat is taken"
    );
    assert!(
        free_after && still_a_box,
        "the seat free, the body still in the car"
    );
    assert!(
        g.corpses.len() == corpses + 1,
        "clear of it, among the dead"
    );
    assert!(pelvis.distance(out) < 1.0, "where it was");
}

/// D-174 with D-171 (the coordinator, 2026-11-15: "Dying in a seat leaves the gun and the wand with
/// the body in the car (on the seat or floor beside it, physically, as real bodies), not outside.
/// When the body is pulled out or fades after 10 minutes, the gun and wand stay where they lie"):
/// killed at the wheel of a parked sedan carrying a rifle and the wand, both lie in the cabin beside
/// the body, at rest, nothing outside; pulled out, the body goes and they stay; another player takes
/// the rifle with E at the open door; driven off hard and stopped hard, the wand stays in the car.
#[test]
fn dying_in_a_seat_leaves_the_gun_and_the_wand_in_the_car() {
    use crate::guns::{Gun, Kind};
    let (mut g, slot) = set_up("sedan", What::Brake, false);
    let car = Car::Jolt(slot);
    g.players[0].gun = Some(Gun::full(Kind::Rifle));
    g.give_wand(0, crate::Tool::Beam);
    g.step();
    let guns0: Vec<usize> = g.guns.iter().map(|x| x.0).collect();
    let seat_at = pose(&g.world, g.vehs[slot].seat.as_ref().unwrap().body)
        .unwrap()
        .0;
    g.kill_aboard(0, crate::stats::Cause::Car);
    let rifle = |g: &Game| {
        g.guns
            .iter()
            .find(|(o, _)| !guns0.contains(o))
            .and_then(|(o, gun)| Some((g.objs[*o].body?, gun.rounds())))
    };
    let wand = |g: &Game| g.loose.iter().find(|w| w.why == "died").map(|w| w.body);
    // (where each lies in the car's frame, how fast against it, whether in its cabin)
    let lies = |g: &Game, b: BodyId| {
        let (cp, cr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        let cv = Vec3::from(
            g.world
                .body(g.vehs[slot].built.chassis)
                .unwrap()
                .linear_velocity(),
        );
        let at = g.body_at(b);
        let v = Vec3::from(g.world.body(b).unwrap().linear_velocity());
        (
            cr.inverse() * (at - cp),
            (v - cv).length(),
            g.in_cabin(slot, at),
            at,
        )
    };
    let mut rest = (None, None);
    for t in 0..180 {
        g.step();
        let still = |b: Option<BodyId>| b.is_some_and(|b| lies(&g, b).1 < 0.02);
        if rest.0.is_none() && still(rifle(&g).map(|r| r.0)) {
            rest.0 = Some((t + 1) as f32 * DT);
        }
        if rest.1.is_none() && still(wand(&g)) {
            rest.1 = Some((t + 1) as f32 * DT);
        }
    }
    let (rb, rounds) = rifle(&g).expect("the rifle lies");
    let wb = wand(&g).expect("the wand lies");
    let (rl, rv, rin, rat) = lies(&g, rb);
    let (wl, wv, win, wat) = lies(&g, wb);
    let body = match g.seat_occupant(car, None) {
        Some(crate::hands::Occupant::Body(b)) => b,
        other => panic!("a body in the seat: {other:?}"),
    };
    let held = (g.players[0].carried_gun().is_none(), !g.players[0].has_wand);
    println!(
        "CRASH gun in the seat: the rifle ({rounds} in it) at {rl:.2?} in the car's frame, {:.2} m from the seat body, at rest after {:?} s ({rv:.3} m/s), in the cabin {rin}; the wand at {wl:.2?}, {:.2} m, at rest after {:?} s ({wv:.3} m/s), in the cabin {win}; aboard kept {}; the dead carry nothing {held:?}",
        rat.distance(seat_at),
        rest.0,
        wat.distance(seat_at),
        rest.1,
        g.crash.aboard.len()
    );
    assert!(rin && win, "in the car, not outside");
    assert!(
        rest.0.is_some() && rest.1.is_some(),
        "come to rest as bodies"
    );
    assert!(
        rat.distance(seat_at) < 0.9 && wat.distance(seat_at) < 0.9,
        "beside the body"
    );
    assert_eq!(rounds, Gun::full(Kind::Rifle).rounds());
    assert!(held.0 && held.1 && g.crash.aboard.len() == 2);
    // pulled out: the body goes, they stay where they lie
    let hold = g.body_out_of_seat(body).expect("pulled out");
    let (cp, cr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let _ = g.world.body_mut(hold[0]).map(|mut b| {
        b.set_position(
            v3(cp + cr * Vec3::new(2.5, 0.3, -0.15)),
            oxijolt::Activation::Activate,
        )
    });
    for _ in 0..60 {
        g.step();
    }
    let moved = (g.body_at(rb).distance(rat), g.body_at(wb).distance(wat));
    println!(
        "CRASH gun in the seat: the body pulled out and set clear; the rifle moved {:.3} m, the wand {:.3} m",
        moved.0, moved.1
    );
    assert!(moved.0 < 0.05 && moved.1 < 0.05, "they stay where they lie");
    // another player at the open driver's door takes the rifle with E
    let door = g.door_at(car, None);
    crate::seats::tests::put(&mut g, 1, cp + cr * Vec3::new(1.4, 0.0, 0.1));
    for _ in 0..10 {
        g.step();
    }
    g.look_at(1, door);
    crate::seats::tests::press_e(&mut g, 1);
    for _ in 0..45 {
        g.step();
    }
    // (in the open doorway, leaning in as far as standing lets: by the door's middle, 0.35 m out;
    // its middle along the car the door's own, carscale: at the seat's, beside it, the sedan made
    // 1.1 times its size has its fixed side window between the eyes and the rifle)
    let dl = cr.inverse() * (door - cp);
    let dz = g.vehs[slot]
        .file
        .panels
        .iter()
        .find(|p| p.id == "door_l")
        .map_or(dl.z, |p| p.at[2]);
    crate::seats::tests::put(&mut g, 1, cp + cr * Vec3::new(dl.x + 0.35, 0.0, dz));
    for _ in 0..10 {
        g.step();
    }
    let at = g.body_at(rb);
    g.look_at(1, at);
    let offered = g.usable(1);
    crate::seats::tests::press_e(&mut g, 1);
    let took = g.players[1].gun.map(|g| g.kind);
    println!("CRASH gun in the seat: at the open door E would use {offered:?}; took {took:?}");
    assert!(matches!(offered, Some(crate::usable::Use::Gun(_))) && took == Some(Kind::Rifle));
    // driven off hard and stopped hard: the wand stays in the car
    g.enter_running(1, slot).expect("at the wheel");
    let mut fastest = 0.0f32;
    for t in 0..300 {
        g.players[1].input.f = if t < 180 { 1.0 } else { -1.0 };
        g.step();
        let v = Vec3::from(
            g.world
                .body(g.vehs[slot].built.chassis)
                .unwrap()
                .linear_velocity(),
        );
        fastest = fastest.max(v.length());
    }
    g.players[1].input.f = 0.0;
    for _ in 0..60 {
        g.step();
    }
    let (wl2, wv2, win2, _) = lies(&g, wb);
    println!(
        "CRASH gun in the seat: driven to {:.1} km/h in 3 s and braked 2 s: the wand at {wl2:.2?} in the car's frame, {wv2:.3} m/s against it, in the cabin {win2}; aboard kept {}",
        fastest * 3.6,
        g.crash.aboard.len()
    );
    assert!(fastest * 3.6 > 15.0, "it was driven");
    assert!(win2, "the wand stayed in the car");
}

/// D-174 with D-171: a passenger killed in their seat leaves their pistol and wand with their body in
/// the car, beside it; when the body fades after its 10 minutes, they stay where they lie.
#[test]
fn a_passenger_s_gun_and_wand_stay_in_the_car_when_the_dead_fade() {
    use crate::guns::{Gun, Kind};
    let (mut g, slot) = set_up("sedan", What::Brake, true);
    assert!(matches!(g.players[1].mode, Mode::Ride { .. }), "riding");
    g.players[1].arms.slung = Some(Gun::pistol());
    g.give_wand(1, crate::Tool::Sword);
    g.step();
    let guns0: Vec<usize> = g.guns.iter().map(|x| x.0).collect();
    let seat_at = g.body_at(g.riders[0].seat.as_ref().unwrap().body);
    g.kill_aboard(1, crate::stats::Cause::Other);
    for _ in 0..120 {
        g.step();
    }
    let gun = g
        .guns
        .iter()
        .find(|(o, _)| !guns0.contains(o))
        .and_then(|(o, gun)| Some((g.objs[*o].body?, gun.kind)));
    let wand = g.loose.iter().find(|w| w.why == "died").map(|w| w.body);
    let (Some((gb, kind)), Some(wb)) = (gun, wand) else {
        panic!("both lie: {gun:?} {wand:?}");
    };
    let (ga, wa) = (g.body_at(gb), g.body_at(wb));
    let (gin, win) = (g.in_cabin(slot, ga), g.in_cabin(slot, wa));
    let (cp, cr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    println!(
        "CRASH passenger: in the car's frame the seat body {:.2?}, the gun {:.2?}, the wand {:.2?}",
        cr.inverse() * (seat_at - cp),
        cr.inverse() * (ga - cp),
        cr.inverse() * (wa - cp)
    );
    // (the body's ten minutes up: it fades and goes)
    let tick = g.tick;
    let n = g.crash.seated.len();
    for s in g.crash.seated.iter_mut() {
        s.since = tick + 60 - crate::crash::SEATED_LIES;
    }
    for _ in 0..(120 + (crate::tidy::FADE_SECS / DT) as usize + 10) {
        g.step();
    }
    let gone = g.crash.seated.is_empty();
    let lie = |b: BodyId| {
        g.guns.iter().any(|(o, _)| g.objs[*o].body == Some(b))
            || g.loose.iter().any(|w| w.body == b)
    };
    let moved = (g.body_at(gb).distance(ga), g.body_at(wb).distance(wa));
    println!(
        "CRASH passenger: the {kind:?} {:.2} m from the seat body, in the cabin {gin}; the wand {:.2} m, in the cabin {win}; the body ({n}) faded and gone {gone}; still lying {} {}, moved {:.3} and {:.3} m",
        ga.distance(seat_at),
        wa.distance(seat_at),
        lie(gb),
        lie(wb),
        moved.0,
        moved.1
    );
    assert!(kind == Kind::Pistol && gin && win);
    assert!(ga.distance(seat_at) < 0.9 && wa.distance(seat_at) < 0.9);
    assert!(gone && lie(gb) && lie(wb));
    assert!(moved.0 < 0.05 && moved.1 < 0.05, "where they lay");
}

/// D-171 (the owner, Q68): a body dead in a seat goes after 10 minutes, fading on every page.
#[test]
fn the_dead_in_a_seat_fade_after_ten_minutes() {
    let (mut g, slot) = set_up("sedan", What::Brake, false);
    let car = Car::Jolt(slot);
    g.kill_aboard(0, crate::stats::Cause::Car);
    g.step();
    assert!(matches!(
        g.seat_occupant(car, None),
        Some(crate::hands::Occupant::Body(_))
    ));
    let objs: Vec<usize> = g.crash.seated[0].parts.clone();
    // (9 minutes 58 s on: still there)
    let tick = g.tick;
    g.crash.seated[0].since = tick + 2 * 60 - crate::crash::SEATED_LIES;
    g.events.clear();
    for _ in 0..60 {
        g.step();
    }
    let still = matches!(
        g.seat_occupant(car, None),
        Some(crate::hands::Occupant::Body(_))
    );
    for _ in 0..120 {
        g.step();
    }
    let faded = g.events.iter().any(|e| e["k"] == "fade");
    let free = g.seat_free(car, None);
    for _ in 0..((crate::tidy::FADE_SECS / DT) as usize + 10) {
        g.step();
    }
    let gone = objs.iter().all(|&o| !g.objs[o].alive) && g.crash.seated.is_empty();
    println!(
        "CRASH ten minutes: at 9:59 still there {still}; at 10:01 fading {faded}, the seat free {free}; gone after the fade {gone}"
    );
    assert!(still && faded && free && gone);
}

/// D-171 (Q73): Q out of a sedan going 64 km/h (40 mph): out on the driver's side clear of its width
/// (D-170's `exit_out`), going as fast as it, drawn for everyone as they tumble; they come to rest
/// on their feet, alive, well ahead of where they left it. Out at a walk it is the door as before.
#[test]
fn bailing_out_at_speed_tumbles_on() {
    let (mut g, slot) = set_up("sedan", What::Brake, false);
    let start = pose(&g.world, g.vehs[slot].built.chassis).unwrap().0;
    // (no wall: the floor runs on 400 m)
    launch(&mut g, slot, Vec3::Z * 64.0 / 3.6);
    if let Some(b) = g.vehs[slot].seat.as_ref().map(|s| s.body) {
        let _ = g
            .world
            .body_mut(b)
            .map(|mut b| b.set_linear_velocity((Vec3::Z * 64.0 / 3.6).into()));
    }
    g.step();
    let car_v = Vec3::from(
        g.world
            .body(g.vehs[slot].built.chassis)
            .unwrap()
            .linear_velocity(),
    );
    g.players[0].input.quits += 1;
    g.step();
    let thrown = matches!(g.players[0].mode, Mode::Thrown { .. });
    let (at, v) = body_of(&g, 0).unwrap();
    let (cp, cr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let side = (cr.inverse() * (at - cp)).x;
    let drawn = g.players[0].stride.pose.is_some();
    let (mut least, mut inside) = (f32::INFINITY, false);
    let mut drawn_all = drawn;
    let mut t = 0.0;
    while matches!(g.players[0].mode, Mode::Thrown { .. }) && t < 8.0 {
        g.step();
        t += DT;
        if let Some((p, _)) = body_of(&g, 0) {
            let (cp, cr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
            let l = cr.inverse() * (p - cp);
            least = least.min(l.x.abs());
            let (lo, hi) = g.vehs[slot].bounds;
            inside |= l.cmpge(lo).all() && l.cmple(hi).all();
        }
        drawn_all &=
            !matches!(g.players[0].mode, Mode::Thrown { .. }) || g.players[0].stride.pose.is_some();
    }
    let alive = g.players[0].mode == Mode::Walk;
    let feet = crate::tests::collide::feet(&g, 0);
    println!(
        "CRASH bail at 40 mph: thrown {thrown}, drawn {drawn_all}; out {side:.2} m to its left going {:.1} km/h (the car {:.1}); its body no nearer its middle than {least:.2} m across, inside its box {inside}; on their feet {alive} after {t:.2} s, {:.1} m on from the start ({:.1} m ahead of where they left)",
        v.length() * 3.6,
        car_v.length() * 3.6,
        (feet - start).z,
        (feet - at).z
    );
    assert!(thrown && drawn_all, "tumbling, seen");
    assert!(
        side > 1.0 && (v.length() - car_v.length()).abs() < 2.0,
        "out beside it at its speed"
    );
    assert!(!inside, "never in the car");
    assert!(alive && (feet - at).z > 5.0, "rolled on, alive");

    // out at a walk (2 m/s): the door, on their feet at once
    let (mut g, slot) = set_up("sedan", What::Brake, false);
    launch(&mut g, slot, Vec3::Z * 2.0);
    g.step();
    g.players[0].input.quits += 1;
    g.step();
    // (out by the door along a path, D-193: not tumbled)
    let tumbled = matches!(g.players[0].mode, Mode::Thrown { .. });
    g.settle_transits();
    assert!(!tumbled, "not tumbled out at a walk");
    println!("CRASH out at 2 m/s: {:?}", mode_word(g.players[0].mode));
    assert!(g.players[0].mode == Mode::Walk);
}

/// D-171: a passenger bails out by E toward their door as a driver does by Q.
#[test]
fn a_passenger_bails_out_by_their_door() {
    let (mut g, slot) = set_up("sedan", What::Brake, true);
    let car = Car::Jolt(slot);
    launch(&mut g, slot, Vec3::Z * 64.0 / 3.6);
    g.step();
    let door = g.door_at(car, Some(0));
    g.look_at(1, door);
    let offered = g.usable(1);
    crate::seats::tests::press_e(&mut g, 1);
    let (at, v) = body_of(&g, 1).unwrap();
    let (cp, cr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let side = (cr.inverse() * (at - cp)).x;
    println!(
        "CRASH passenger bail: offered {offered:?}; {} {side:.2} m across going {:.1} km/h",
        mode_word(g.players[1].mode),
        v.length() * 3.6
    );
    assert!(matches!(g.players[1].mode, Mode::Thrown { .. }) && side < -1.0);
    assert!(v.length() > 15.0);
}

/// `cargo test -p play --release crash_contacts -- --ignored --nocapture`: what the seat bodies touch,
/// tick by tick, in `CRASH_MODELS`' first model over the kerb at 50 km/h with a passenger (D-171's
/// look for why the sedan rolled over there).
#[test]
#[ignore]
fn crash_contacts() {
    let model = list("CRASH_MODELS", "sedan")[0].clone();
    let (mut g, slot) = set_up(&model, What::Kerb, true);
    launch(&mut g, slot, Vec3::Z * 50.0 / 3.6);
    let ground = g
        .world
        .cast_ray(
            &oxijolt::RayCast::new(
                v3(AT + Vec3::new(30.0, 5.0, 0.0)),
                oxijolt::Vec3::new(0.0, -10.0, 0.0),
            ),
            &QueryFilter::new(),
        )
        .ok()
        .flatten()
        .map(|h| h.body);
    for i in 0..150 {
        g.step();
        let t = (i + 1) as f32 * DT;
        let boxes: Vec<(usize, BodyId)> = (0..2)
            .filter_map(|k| {
                let b = match g.players[k].mode {
                    Mode::Drive { veh } => g.vehs[veh].seat.as_ref().map(|s| s.body),
                    Mode::Ride { .. } => {
                        let id = g.players[k].id;
                        g.riders
                            .iter()
                            .find(|r| r.id == id)
                            .and_then(|r| r.seat.as_ref().map(|s| s.body))
                    }
                    Mode::Thrown { body, .. } => Some(body),
                    _ => None,
                }?;
                Some((k, b))
            })
            .collect();
        let v = &g.vehs[slot];
        let mut named: Vec<(String, BodyId)> = vec![("chassis".into(), v.built.chassis)];
        named.extend(v.built.panels.iter().map(|p| (p.id.clone(), p.body)));
        if let Some(gb) = ground {
            named.push(("ground".into(), gb));
        }
        let up = pose(&g.world, v.built.chassis).map_or(1.0, |p| (p.1 * Vec3::Y).y);
        for (k, b) in boxes {
            let touching: Vec<&str> = named
                .iter()
                .filter(|(_, o)| g.world.were_bodies_in_contact(b, *o).unwrap_or(false))
                .map(|(n, _)| n.as_str())
                .collect();
            if !touching.is_empty() {
                println!("CONTACTS {t:.3} s up {up:.2}: player {k} touches {touching:?}");
            }
        }
    }
}

/// D-171: into a wall at 40 km/h the sedan's driver is thrown by the stop (their hold torn) and
/// stays in the car: drawn for everyone the whole time (before D-171 a thrown driver was drawn by
/// nobody), never moved but by the world (no tick's move longer than its speed allows), and in the
/// cabin until they sit up in their seat again or step out of it; alive.
#[test]
fn thrown_about_in_a_crash_stays_in_the_car_and_is_seen() {
    let (mut g, slot) = set_up("sedan", What::Wall, false);
    launch(&mut g, slot, Vec3::Z * 40.0 / 3.6);
    let (mut thrown, mut drawn, mut jump, mut out) = (false, true, 0.0f32, false);
    let mut last: Option<Vec3> = None;
    for _ in 0..240 {
        g.step();
        if let Mode::Thrown { body, .. } = g.players[0].mode {
            thrown = true;
            drawn &= g.players[0].stride.pose.is_some();
            let (p, v) = pose(&g.world, body)
                .map(|p| p.0)
                .zip(
                    g.world
                        .body(body)
                        .ok()
                        .map(|b| Vec3::from(b.linear_velocity())),
                )
                .unwrap();
            if let Some(l) = last {
                jump = jump.max(p.distance(l) - v.length() * DT * 2.0);
            }
            last = Some(p);
            out |= !g.in_cabin(slot, p);
        }
    }
    let end = mode_word(g.players[0].mode);
    println!(
        "CRASH thrown at 40 km/h: thrown {thrown}, drawn throughout {drawn}, the most a tick moved it past its speed {jump:.3} m, out of the cabin {out}; at the end {end}"
    );
    assert!(thrown && drawn, "thrown and seen");
    assert!(jump < 0.05, "moved by the world alone");
    assert!(!out && end == "seat", "in the car, sat up again");
}
