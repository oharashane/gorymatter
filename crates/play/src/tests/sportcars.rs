//! The sports saloon and the rally car (D-117; the owner: "old bmw (great control and
//! acceleration)", "rally car (amazing control and acceleration, not as light/fast as track car)")
//! against the sedan, the police car, the muscle car and the track car. Each alone on the
//! fishtail pad (`fishtail::Rig`: 3 km square, the town's ground, driven through player 0's keys
//! as the page sends them, the paddle up at 90% of the dash's revs off the gas), with the world's
//! shared grip at 0 (every new car's own tyres, as at the default 1) and at 2 (every car's tyres
//! share their grip, each on its `shared_tyre`): `grip::measure`'s manoeuvres, 0 to 100 km/h and
//! the top, the stop from 50, the springs standing and running straight at 60, a held turn's lean,
//! a kerb and a strip of rough ground; the wall at 30 and 50 km/h; the dirt track from the
//! trailhead in the town; what a step costs.
//!
//! `SPORT=saloon,sedan cargo test -p play --release sport_table -- --ignored --nocapture` prints
//! the table; `sport_grip`, `sport_ground`, `sport_walls`, `sport_track` and `sport_cost` the rest.

use super::fishtail::{Rig, SPUN};
use super::*;
use crate::settings::K;

/// The cars measured, the new ones last.
const CARS: [&str; 7] = [
    "sedan", "police", "muscle", "trackcar", "jeep2", "saloon", "rally",
];

/// `all`, or those of them named in the environment variable `var` (comma-separated).
fn chosen(var: &str, all: &[&'static str]) -> Vec<&'static str> {
    match std::env::var(var) {
        Ok(v) => all
            .iter()
            .copied()
            .filter(|m| v.split(',').any(|x| x == *m))
            .collect(),
        Err(_) => all.to_vec(),
    }
}

/// A model's mass as built: its file's chassis and panels (kg).
fn mass_of(model: &str) -> f32 {
    let f = vehicle::load(&repo_root().join(vehicle::model_path(model))).expect("its file");
    f.chassis.mass + f.panels.iter().map(|p| p.mass).sum::<f32>()
}

/// `model` on the pad with the world's shared grip at `setting`, shifting by the dash's revs.
fn rig(model: &'static str, setting: f32) -> Rig {
    let mut r = Rig::with_settings(model, &[(K::SharedGrip, setting)], |_| {});
    r.by_revs = true;
    r.t = 0.0;
    r
}

/// A straight run from a standstill, W held: 0 to 60 and to 100 km/h (s, NaN if never), the most
/// it reached (km/h) and the most body slip on the way (deg, past 10 km/h).
#[derive(Debug, Clone, Copy)]
struct Run {
    to_60: f32,
    to_100: f32,
    top: f32,
    slip: f32,
}

/// W held until it goes no faster in its top gear over 3 s, or 70 s.
fn run(model: &'static str, setting: f32) -> Run {
    let mut r = rig(model, setting);
    let top_gear = r.g.vehs[r.slot].file.gearbox.ratios.len() as i32;
    let mut out = Run {
        to_60: f32::NAN,
        to_100: f32::NAN,
        top: 0.0,
        slip: 0.0,
    };
    let mut kmhs: Vec<f32> = Vec::new();
    for _ in 0..(70.0 / DT) as usize {
        let t = r.step(1.0, 0.0);
        if t.kmh > 10.0 {
            out.slip = out.slip.max(t.beta.abs());
        }
        if out.to_60.is_nan() && t.kmh >= 60.0 {
            out.to_60 = t.t;
        }
        if out.to_100.is_nan() && t.kmh >= 100.0 {
            out.to_100 = t.t;
        }
        out.top = out.top.max(t.kmh);
        kmhs.push(t.kmh);
        let n = kmhs.len();
        if t.gear == top_gear && n > 180 && t.kmh - kmhs[n - 181] < 0.2 {
            break;
        }
    }
    out
}

/// From 50 km/h, S held, straight, to a stop: metres.
fn stop_from_50(model: &'static str) -> f32 {
    let mut r = rig(model, 0.0);
    r.up_to(50.0, 20.0);
    let (a, _, _) = r.pose();
    for _ in 0..(10.0 / DT) as usize {
        if r.step(-1.0, 0.0).kmh < 0.3 {
            break;
        }
    }
    let (b, _, _) = r.pose();
    (b - a).with_y(0.0).length()
}

/// Its wheels' states now (a Jolt car's).
fn wheel_states(r: &Rig) -> Vec<oxijolt::WheelState> {
    match r.g.vehs[r.slot].built.vehicle {
        Ride::Car(id) => r.g.world.vehicle(id).map_or(vec![], |c| c.wheels()),
        Ride::Bike(_) => vec![],
        Ride::Tracked(_) => vec![],
    }
}

/// How many of its wheels stand on their bump stops now (as `grip`'s count: on the ground and
/// pressed onto the hard stop).
fn on_stops(r: &Rig) -> usize {
    wheel_states(r)
        .iter()
        .filter(|w| w.contact.is_some() && w.hit_hard_point)
        .count()
}

/// Its lean now (deg): its up's angle from upright across its length.
fn lean(r: &Rig) -> f32 {
    pose(&r.g.world, r.g.vehs[r.slot].built.chassis).map_or(0.0, |(_, q)| {
        let up = q * Vec3::Y;
        let fwd = (q * Vec3::Z).with_y(0.0).normalize_or_zero();
        let side = Vec3::Y.cross(fwd).normalize_or_zero();
        up.dot(side).asin().to_degrees().abs()
    })
}

/// Fed the gas to hold `kmh`.
fn hold(r: &Rig, kmh: f32) -> f32 {
    ((kmh - r.forward() * 3.6) * 0.3).clamp(-0.3, 1.0)
}

/// Its springs: each wheel's length standing (m), its travel (shortest, longest, as the game
/// tunes it), how many stood on their stops standing; running straight at 60 km/h 3 s, the
/// shortest any wheel was, the most on their stops at once and the share of ticks any was.
#[derive(Debug, Clone)]
struct Springs {
    standing: Vec<f32>,
    front_share: f32,
    travel: [f32; 2],
    standing_stops: usize,
    straight_shortest: f32,
    straight_most: usize,
    straight_share: f32,
}

fn springs(model: &'static str) -> Springs {
    let mut r = rig(model, 0.0);
    let travel = r.g.vehs[r.slot].file.wheels.suspension;
    let standing: Vec<f32> = wheel_states(&r)
        .iter()
        .map(|w| w.suspension_length)
        .collect();
    let standing_stops = on_stops(&r);
    let loads: Vec<f32> = wheel_states(&r)
        .iter()
        .map(|w| w.suspension_lambda)
        .collect();
    let front_share = (loads[0] + loads[1]) / loads.iter().sum::<f32>().max(1e-6);
    r.up_to(60.0, 30.0);
    for _ in 0..(1.0 / DT) as u32 {
        let f = hold(&r, 60.0);
        r.step(f, 0.0);
    }
    let (mut shortest, mut most, mut any) = (f32::MAX, 0usize, 0u32);
    let n = (3.0 / DT) as u32;
    for _ in 0..n {
        let f = hold(&r, 60.0);
        r.step(f, 0.0);
        for w in &wheel_states(&r) {
            shortest = shortest.min(w.suspension_length);
        }
        let k = on_stops(&r);
        most = most.max(k);
        if k > 0 {
            any += 1;
        }
    }
    Springs {
        standing,
        front_share,
        travel,
        standing_stops,
        straight_shortest: shortest,
        straight_most: most,
        straight_share: any as f32 / n as f32,
    }
}

/// The held turn at 60 km/h with W held (D 3 s, as `grip`'s), read for its lean: the most lean
/// (deg), the most wheels on their stops at once, and the most body slip (deg).
fn held_lean(model: &'static str, setting: f32) -> (f32, usize, f32) {
    let mut r = rig(model, setting);
    r.up_to(60.0, 30.0);
    for _ in 0..(1.0 / DT) as u32 {
        let f = hold(&r, 60.0);
        r.step(f, 0.0);
    }
    let (mut most_lean, mut most_stops, mut slip) = (0.0f32, 0usize, 0.0f32);
    for i in 0..(5.0 / DT) as u32 {
        let s = if (i as f32) * DT < 3.0 { 1.0 } else { 0.0 };
        let t = r.step(1.0, s);
        most_lean = most_lean.max(lean(&r));
        most_stops = most_stops.max(on_stops(&r));
        if t.kmh > 20.0 {
            slip = slip.max(t.beta.abs());
        }
    }
    (most_lean, most_stops, slip)
}

/// A deterministic run of numbers in [0, 1) (rule 4: no `thread_rng`).
struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 40) as f32) / (1u64 << 24) as f32
    }
}

/// What a car did over something on the pad, holding its speed: the chassis's rise and fall
/// (highest less lowest, m), the most it was thrown up or down (g, its vertical acceleration
/// over 3 ticks), the most it pitched and leaned (deg), the ticks any wheel was on its stop and
/// the most at once, the ticks a wheel was off the ground, and the speed it held (km/h, mean).
#[derive(Debug, Default, Clone, Copy)]
struct Over {
    rise: f32,
    g: f32,
    pitch: f32,
    lean: f32,
    stop_ticks: u32,
    stops_most: usize,
    off_ticks: u32,
    kmh: f32,
}

/// Over `what` ("kerb": one 12 cm high met square; "rough": 40 m of slabs 2 to 8 cm high, 0.4 to
/// 1.2 m along with gaps 0.3 to 1.0 m, the left and right wheels' lanes laid apart) at `kmh`, the
/// gas fed: from its front wheels meeting it, 2 s for the kerb, until its rear wheels are past
/// the strip for the rough.
fn over(model: &'static str, what: &str, kmh: f32) -> Over {
    let mut r = rig(model, 0.0);
    r.up_to(kmh, 30.0);
    for _ in 0..(1.5 / DT) as u32 {
        let f = hold(&r, kmh);
        r.step(f, 0.0);
    }
    let (p, h, _) = r.pose();
    let fwd = Vec3::new(h.sin(), 0.0, h.cos());
    let side = Vec3::Y.cross(fwd);
    let f = &r.g.vehs[r.slot].file;
    let (base, track) = (f.wheels.wheelbase, f.wheels.track);
    let nose = f
        .panels
        .iter()
        .map(|q| q.at[2] + q.size[2] / 2.0)
        .fold(0.0f32, f32::max);
    let start = nose + 8.0;
    let rot = Quat::from_rotation_arc(Vec3::Z, fwd);
    let slab = |g: &mut Game, along: f32, across: f32, len: f32, wide: f32, high: f32| {
        let at = p.with_y(0.0) + fwd * (along + len / 2.0) + side * across + Vec3::Y * (high / 2.0);
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(wide / 2.0, high / 2.0, len / 2.0)).unwrap(),
                &BodySettings::new_static()
                    .position(v3(at))
                    .rotation(rot.into())
                    .friction(0.9),
            )
            .unwrap();
    };
    let length = if what == "kerb" {
        slab(&mut r.g, start, 0.0, 0.6, 8.0, 0.12);
        0.6
    } else {
        let mut rng = Lcg(0x5eed_0117);
        for lane in [-1.0f32, 1.0] {
            let mut along = start;
            while along < start + 40.0 {
                let len = 0.4 + 0.8 * rng.next();
                let high = 0.02 + 0.06 * rng.next();
                slab(&mut r.g, along, lane * track / 2.0, len, 0.7, high);
                along += len + 0.3 + 0.7 * rng.next();
            }
        }
        40.0
    };
    let mut o = Over::default();
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    let mut vys: VecDeque<f32> = VecDeque::new();
    let (mut started, mut ticks, mut kmh_sum) = (None, 0u32, 0.0f32);
    for t in 0..(30.0 / DT) as u32 {
        let f = hold(&r, kmh);
        let tk = r.step(f, 0.0);
        let (q, _, v) = r.pose();
        let along = (q - p).dot(fwd);
        if started.is_none() && along + base / 2.0 + 0.35 >= start {
            started = Some(t);
        }
        let Some(s) = started else { continue };
        let done = if what == "kerb" {
            t > s + (2.0 / DT) as u32
        } else {
            along - base / 2.0 - 0.4 > start + length
        };
        if done {
            break;
        }
        ticks += 1;
        kmh_sum += tk.kmh;
        lo = lo.min(q.y);
        hi = hi.max(q.y);
        vys.push_back(v.y);
        if vys.len() > 4 {
            vys.pop_front();
            o.g = o.g.max(((vys[3] - vys[0]) / (3.0 * DT)).abs() / 9.81);
        }
        if let Some((_, rq)) = pose(&r.g.world, r.g.vehs[r.slot].built.chassis) {
            o.pitch = o.pitch.max((rq * Vec3::Z).y.asin().abs().to_degrees());
        }
        o.lean = o.lean.max(lean(&r));
        let k = on_stops(&r);
        o.stops_most = o.stops_most.max(k);
        if k > 0 {
            o.stop_ticks += 1;
        }
        if wheel_states(&r).iter().any(|w| w.contact.is_none()) {
            o.off_ticks += 1;
        }
    }
    o.rise = hi - lo;
    o.kmh = kmh_sum / ticks.max(1) as f32;
    o
}

fn fmt_over(o: &Over) -> String {
    format!(
        "rose and fell {:.3} m, {:.2} g at most, pitched {:.1}°, leaned {:.1}°, a wheel on its stop {} ticks (at most {} at once), a wheel off the ground {} ticks, at {:.1} km/h",
        o.rise, o.g, o.pitch, o.lean, o.stop_ticks, o.stops_most, o.off_ticks, o.kmh
    )
}

/// The table (`SPORT=` some of `CARS`): mass, the straight run at 0 and at 2, the stop, the
/// springs and the held turn's lean.
#[test]
#[ignore = "a measure: SPORT=saloon,sedan cargo test -p play --release sport_table -- --ignored --nocapture"]
fn sport_table() {
    for model in chosen("SPORT", &CARS) {
        let clock = std::time::Instant::now();
        let a = run(model, 0.0);
        let b = run(model, 2.0);
        let stop = stop_from_50(model);
        let sp = springs(model);
        let (lean0, stops0, slip0) = held_lean(model, 0.0);
        let (lean2, stops2, slip2) = held_lean(model, 2.0);
        println!(
            "SPORT {model}: {:.0} kg | own tyres: 0-60 {:.2} s, 0-100 {:.2} s, top {:.1} km/h, slip {:.1}° | shared: 0-60 {:.2} s, 0-100 {:.2} s, top {:.1} km/h, slip {:.1}° | stop from 50 {:.1} m | springs {:.2}..{:.2} m (the game's): standing {:?}, {} on stops, the front's share of the weight on them {:.2}; straight at 60 shortest {:.3} m, at most {} on stops, any {:.0}% of ticks | held turn at 60, W held: own tyres lean {:.2}°, at most {} on stops, slip {:.1}°; shared lean {:.2}°, {} on stops, slip {:.1}°{} ({:.0} s)",
            mass_of(model),
            a.to_60,
            a.to_100,
            a.top,
            a.slip,
            b.to_60,
            b.to_100,
            b.top,
            b.slip,
            stop,
            sp.travel[0],
            sp.travel[1],
            sp.standing
                .iter()
                .map(|l| format!("{l:.3}"))
                .collect::<Vec<_>>(),
            sp.standing_stops,
            sp.front_share,
            sp.straight_shortest,
            sp.straight_most,
            sp.straight_share * 100.0,
            lean0,
            stops0,
            slip0,
            lean2,
            stops2,
            slip2,
            if slip2 > SPUN { " SPUN" } else { "" },
            clock.elapsed().as_secs_f32()
        );
    }
}

/// `grip`'s manoeuvres (`SPORT=` some of `CARS`) at the setting 0 and 2, in its format.
#[test]
#[ignore = "a measure: SPORT=saloon cargo test -p play --release sport_grip -- --ignored --nocapture"]
fn sport_grip() {
    for model in chosen("SPORT", &CARS) {
        for shared in [false, true] {
            let clock = std::time::Instant::now();
            let m = super::grip::measure(model, shared);
            println!(
                "GRIP {model} {}: {} ({:.0} s)",
                if shared { "shared" } else { "own   " },
                super::grip::fmt_grip(&m),
                clock.elapsed().as_secs_f32()
            );
        }
    }
}

/// Over a kerb at 20 and 40 km/h and the rough strip at 30 and 50 (`SPORT=`).
#[test]
#[ignore = "a measure: SPORT=rally,sedan cargo test -p play --release sport_ground -- --ignored --nocapture"]
fn sport_ground() {
    for model in chosen("SPORT", &CARS) {
        for (what, kmh) in [
            ("kerb", 20.0),
            ("kerb", 40.0),
            ("rough", 30.0),
            ("rough", 50.0),
        ] {
            let o = over(model, what, kmh);
            println!("GROUND {model} {what} at {kmh}: {}", fmt_over(&o));
        }
    }
}

/// Into a wall square on at 30 and 50 km/h (`into_a_wall`, `SPORT=`).
#[test]
#[ignore = "a measure: SPORT=saloon,rally,sedan cargo test -p play --release sport_walls -- --ignored --nocapture"]
fn sport_walls() {
    for model in chosen("SPORT", &CARS) {
        for kmh in [30.0, 50.0] {
            let w = into_a_wall(&repo_root().join(vehicle::model_path(model)), kmh, 0.0, 0.0);
            println!(
                "WALL {model} at {kmh} km/h: {:.1} g; lost {:?}; crushed {:?}; frame {:?}; swung {:?}; let go {:?}",
                w.g,
                w.lost,
                w.crushed
                    .iter()
                    .map(|(id, m)| format!("{id} {m:.2}"))
                    .collect::<Vec<_>>(),
                w.frame
                    .iter()
                    .map(|(id, a)| format!("{id} {a:.1}°"))
                    .collect::<Vec<_>>(),
                w.swung
                    .iter()
                    .map(|(id, a)| format!("{id} {a:.0}°"))
                    .collect::<Vec<_>>(),
                w.released
            );
        }
    }
}

/// The town's step with `model` driven on the pad, full gas and the wheel swinging, 10 s: its
/// mean and its slowest tenth (ms), and the car's bodies.
fn cost(model: &'static str) -> (f64, f64, usize) {
    let mut r = rig(model, 0.0);
    let mut ms: Vec<f64> = Vec::new();
    for i in 0..660 {
        let s = ((i as f32) * DT * 0.8).sin() * 0.3;
        let now = std::time::Instant::now();
        r.step(1.0, s);
        if i >= 60 {
            ms.push(now.elapsed().as_secs_f64() * 1000.0);
        }
    }
    let mean = ms.iter().sum::<f64>() / ms.len() as f64;
    ms.sort_by(|a, b| a.total_cmp(b));
    let slow = ms[ms.len() * 9 / 10..].iter().sum::<f64>() / (ms.len() - ms.len() * 9 / 10) as f64;
    (mean, slow, 1 + r.g.vehs[r.slot].built.panels.len())
}

#[test]
#[ignore = "a measure: LAB_JOBS=single cargo test -p play --release sport_cost -- --ignored --nocapture"]
fn sport_cost() {
    for model in chosen("SPORT", &["sedan", "saloon", "rally"]) {
        let (mean, slow, bodies) = cost(model);
        println!(
            "COST {model}: the town's step {mean:.2} ms on average, the slowest tenth {slow:.2} ms; {bodies} bodies"
        );
    }
}

/// A file's numbers changed for a try (`TUNE`): `key=value` pairs split by `;`, tries by `|`.
fn tuned(file: &mut VehicleFile, spec: &str) {
    for kv in spec.split(';').filter(|s| !s.is_empty()) {
        let (k, v) = kv.split_once('=').expect("key=value");
        let x: f32 = v.parse().expect("a number");
        let w = &mut file.wheels;
        match k {
            // (the file's numbers: the game's tune multiplies some, as `tune` does)
            "torque" => file.engine.torque = x * settings::now(K::CarTorque),
            "final" => file.gearbox.final_ratio = x,
            "lsd" => file.gearbox.limited_slip = Some(x),
            "peak" => {
                let t = w.shared_tyre.get_or_insert(vehicle::SharedTyre {
                    peak_along: 0.06,
                    grip_along: None,
                });
                t.peak_along = x;
            }
            "galong" => {
                let t = w.shared_tyre.get_or_insert(vehicle::SharedTyre {
                    peak_along: 0.06,
                    grip_along: None,
                });
                t.grip_along = Some(x);
            }
            "grip" => w.grip = x,
            "rear_grip" => w.rear_grip = x * 1.25,
            "freq" => w.frequency = x * 0.85,
            "ffreq" => w.front_frequency = Some(x * 0.85),
            "bar" => w.anti_roll = x * 1.5,
            "steer" => w.steer = x,
            "com_z" => file.chassis.centre_of_mass[2] = x,
            "com_y" => file.chassis.centre_of_mass[1] = x - 0.2,
            "inertia" => file.engine.inertia = x,
            "wheelbase" => w.wheelbase = x,
            "mass" => file.chassis.mass = x,
            "damping" => w.damping = x.max(0.7),
            "clutch" => file.gearbox.clutch = x,
            _ => panic!("no {k}"),
        }
    }
}

/// Tries (`TUNE`, on `SPORT`'s first car): for each, at 0 and 2, the held turn's and the lane
/// change's most slip and yaw, out of the slow turn's slip, and 0 to 100.
#[test]
#[ignore = "a probe: SPORT=saloon TUNE='torque=200|peak=0.14' cargo test -p play --release sport_tune -- --ignored --nocapture"]
fn sport_tune() {
    use super::fishtail::{Move, judge};
    let model = chosen("SPORT", &CARS)[0];
    let tries = std::env::var("TUNE").unwrap_or_default();
    for spec in tries.split('|') {
        for setting in [0.0f32, 2.0] {
            let mk = || {
                let mut r =
                    Rig::with_settings(model, &[(K::SharedGrip, setting)], |f| tuned(f, spec));
                r.by_revs = true;
                r.t = 0.0;
                r
            };
            let mut out = Vec::new();
            // (and the held turn with W tapped: on a fifth of a second, off a fifth)
            {
                let mut r = mk();
                r.up_to(60.0, 30.0);
                for _ in 0..(1.5 / DT) as u32 {
                    let f = hold(&r, 60.0);
                    r.step(f, 0.0);
                }
                let mv = Move::Held;
                let ticks: Vec<_> = (0..(mv.length() / DT).round() as u32)
                    .map(|i| {
                        let t = i as f32 * DT;
                        let (_, s) = mv.keys(t);
                        let f = if (t / 0.2) as u32 % 2 == 0 { 1.0 } else { 0.0 };
                        r.step(f, s)
                    })
                    .collect();
                let v = judge(mv, &ticks);
                out.push(format!(
                    "tapped: yaw {:.1}°/s slip {:.1}°{}",
                    v.peak_yaw,
                    v.peak_beta,
                    if v.spun { " SPUN" } else { "" }
                ));
            }
            for (mv, kmh) in [(Move::Held, 60.0), (Move::Lane(0.5), 80.0)] {
                let mut r = mk();
                r.up_to(kmh, 30.0);
                for _ in 0..(1.5 / DT) as u32 {
                    let f = hold(&r, kmh);
                    r.step(f, 0.0);
                }
                let mut most_lean = 0.0f32;
                let ticks: Vec<_> = (0..(mv.length() / DT).round() as u32)
                    .map(|i| {
                        let (f, s) = mv.keys(i as f32 * DT);
                        let t = r.step(f, s);
                        most_lean = most_lean.max(lean(&r));
                        t
                    })
                    .collect();
                let v = judge(mv, &ticks);
                out.push(format!(
                    "{}: yaw {:.1}°/s slip {:.1}° swings {}, leaned {:.2}°{}",
                    if mv == Move::Held { "held" } else { "lane" },
                    v.peak_yaw,
                    v.peak_beta,
                    v.swings,
                    most_lean,
                    if v.spun { " SPUN" } else { "" }
                ));
            }
            // out of a slow turn, as `grip`'s
            {
                let mut r = mk();
                r.up_to(25.0, 30.0);
                for _ in 0..(2.0 / DT) as u32 {
                    let f = hold(&r, 25.0);
                    r.step(f, 1.0);
                }
                let mut slip = 0.0f32;
                for i in 0..(3.75 / DT) as u32 {
                    let s = if (i as f32) * DT < 0.75 { 1.0 } else { 0.0 };
                    let t = r.step(1.0, s);
                    if t.kmh > 10.0 {
                        slip = slip.max(t.beta.abs());
                    }
                }
                out.push(format!("exit slip {slip:.1}°"));
            }
            if setting == 0.0 {
                let mut r = mk();
                let mut t100 = f32::NAN;
                for i in 0..(30.0 / DT) as u32 {
                    if r.step(1.0, 0.0).kmh >= 100.0 {
                        t100 = (i + 1) as f32 * DT;
                        break;
                    }
                }
                out.push(format!("0-100 {t100:.2} s"));
            }
            println!("TUNE {model} [{spec}] at {setting}: {}", out.join(" | "));
        }
    }
}

/// The off-road ground's dirt track in the town (D-54), from the first trailhead, where the rally
/// car stands, round its loop (over the muddy ford, the hill, the mud hole, up the mesa's south
/// side and down its face, the rock garden, the gravel ford), driven by `grow`'s driver (steering
/// at the line ahead, holding a speed on the gas) at 22 km/h (`grow`'s lap) and at 40: how many
/// marks it passed in how long, stuck or rolled (`SPORT=`).
#[test]
#[ignore = "a measure: SPORT=rally,sedan cargo test -p play --release sport_track -- --ignored --nocapture"]
fn sport_track() {
    use crate::grow::tests::{at_the_wheel, drive, on, said};
    let o = city::generate(1987).outskirts.unwrap();
    for model in chosen("SPORT", &CARS) {
        for kmh in [22.0, 40.0] {
            let t0 = o.track[0];
            let (mut g, car) = at_the_wheel(model, o.trailhead.x, o.trailhead.z, 180.0);
            let mut path = vec![on(&g, o.trailhead.x, o.trailhead.z)];
            path.extend(o.track.iter().skip(1).map(|p| on(&g, p[0], p[1])));
            path.push(on(&g, t0[0], t0[1]));
            let r = drive(&mut g, car, &path, kmh, 300.0);
            println!("TRACK {model} at {kmh} km/h: {}", said(&r));
        }
    }
}

/// A keyboard player's held turn at 60 km/h (D held 3 s, W held) and lane change at 80 (D 0.5 s,
/// A 0.5 s, W held), as `grip`'s, at `setting`: each one's judge.
fn turns(
    model: &'static str,
    setting: f32,
) -> (super::fishtail::Verdict, super::fishtail::Verdict) {
    use super::fishtail::{Move, judge};
    let one = |mv: Move, kmh: f32| {
        let mut r = rig(model, setting);
        r.up_to(kmh, 30.0);
        for _ in 0..(1.5 / DT) as u32 {
            let f = hold(&r, kmh);
            r.step(f, 0.0);
        }
        let ticks: Vec<_> = (0..(mv.length() / DT).round() as u32)
            .map(|i| {
                let (f, s) = mv.keys(i as f32 * DT);
                r.step(f, s)
            })
            .collect();
        judge(mv, &ticks)
    };
    (one(Move::Held, 60.0), one(Move::Lane(0.5), 80.0))
}

fn said_turn(v: &super::fishtail::Verdict) -> String {
    format!(
        "yaw {:.1}°/s, slip {:.1}°, swings {}, settled in {:.2} s{}",
        v.peak_yaw,
        v.peak_beta,
        v.swings,
        v.settle,
        if v.spun { ", spun" } else { "" }
    )
}

/// "old bmw (great control and acceleration)": quicker to 100 km/h than the sedan by a second and
/// more, its tyres gripping (little slip on the way); with W held through a turn at 60 km/h and a
/// lane change at 80, at the default (its own tyres) it neither spins nor swings.
#[test]
fn the_saloon_is_quick_and_keeps_its_line() {
    let (saloon, sedan) = (run("saloon", 1.0), run("sedan", 1.0));
    let (held, lane) = turns("saloon", 1.0);
    println!(
        "SALOON: 0-100 km/h {:.2} s (the sedan {:.2}), slip on the way {:.1}°, top {:.1} km/h; held turn {}; lane change {}",
        saloon.to_100,
        sedan.to_100,
        saloon.slip,
        saloon.top,
        said_turn(&held),
        said_turn(&lane)
    );
    assert!(saloon.to_100 < sedan.to_100 - 1.0 && saloon.slip < 3.0);
    for v in [held, lane] {
        assert!(!v.spun && v.peak_beta < 5.0 && v.swings == 0, "{v:?}");
    }
}

/// "rally car (amazing control and acceleration, not as light/fast as track car)": heavier than
/// the track car, slower to 100 km/h and at the top, quicker to 100 than the sedan by half and
/// more; with W held through the turn and the lane change it neither spins nor slides past 2° at
/// the default, nor spins at the world's shared grip (2), where every rear-drive car spins.
#[test]
fn the_rally_car_is_quick_and_keeps_its_line() {
    let (rally, track) = (run("rally", 1.0), run("trackcar", 1.0));
    let (held, lane) = turns("rally", 1.0);
    let (held2, lane2) = turns("rally", 2.0);
    println!(
        "RALLY: {:.0} kg (the track car {:.0}); 0-100 km/h {:.2} s (the track car {:.2}), top {:.1} km/h ({:.1}); held turn {}; lane change {}; shared: held turn {}; lane change {}",
        mass_of("rally"),
        mass_of("trackcar"),
        rally.to_100,
        track.to_100,
        rally.top,
        track.top,
        said_turn(&held),
        said_turn(&lane),
        said_turn(&held2),
        said_turn(&lane2)
    );
    assert!(mass_of("rally") > mass_of("trackcar") * 1.5);
    assert!(rally.to_100 > track.to_100 + 0.3 && rally.to_100 < 6.0);
    assert!(rally.top < track.top - 20.0);
    for v in [held, lane] {
        assert!(!v.spun && v.peak_beta < 2.0 && v.swings == 0, "{v:?}");
    }
    for v in [held2, lane2] {
        assert!(!v.spun && v.peak_beta < 10.0, "shared: {v:?}");
    }
}

/// Both stand on their springs, not their stops (the bus's lesson, D-111's addition): standing
/// and running straight at 60 km/h no wheel is on its stop, and in a held turn at 60 they lean.
#[test]
fn the_sports_cars_sit_on_their_springs() {
    for model in ["saloon", "rally"] {
        let s = springs(model);
        let (lean, stops, slip) = held_lean(model, 1.0);
        println!(
            "SPRINGS {model}: {:.2}..{:.2} m; standing {:?}, {} on stops; straight at 60 the shortest {:.3} m, at most {} on stops; the held turn leaned {lean:.2}°, {stops} on stops, slip {slip:.1}°",
            s.travel[0],
            s.travel[1],
            s.standing
                .iter()
                .map(|l| format!("{l:.3}"))
                .collect::<Vec<_>>(),
            s.standing_stops,
            s.straight_shortest,
            s.straight_most
        );
        assert_eq!(s.standing_stops, 0, "{model} standing");
        assert_eq!(s.straight_most, 0, "{model} straight at 60");
        assert!(s.straight_shortest > s.travel[0] + 0.03, "{model}");
        assert!(lean > 0.3, "{model}: leaned {lean}");
    }
}

/// Into a wall at 30 km/h: each crumples (its bumper crushed past 0.2 m) and keeps nearly all its
/// pieces.
#[test]
fn the_sports_cars_into_a_wall() {
    for model in ["saloon", "rally"] {
        let w = into_a_wall(
            &repo_root().join(vehicle::model_path(model)),
            30.0,
            0.0,
            0.0,
        );
        let bumper = w
            .crushed
            .iter()
            .find(|(id, _)| id == "front_bumper")
            .map_or(0.0, |c| c.1);
        println!(
            "WALL {model} at 30 km/h: {:.1} g, lost {:?}, the bumper crushed {bumper:.2} m",
            w.g, w.lost
        );
        assert!(bumper > 0.2 && w.lost.len() <= 3, "{model}");
    }
}

/// E by the look (D-115): the saloon (in the dealership's showroom since D-131, its home) and the
/// rally car at the trailhead, each got into by looking at its driver's door from beside it; E at
/// the rally car's painted square brings a fresh one into its place (the saloon has no square
/// since D-131: a fresh one comes home a minute after it is taken, `tests::corner`).
#[test]
fn the_sports_cars_by_the_look() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, _rx) = mpsc::channel();
    std::mem::forget(_rx);
    g.join(tx);
    g.step();
    let lot = g.city.lot.clone().expect("the car lot");
    for model in ["saloon", "rally"] {
        let bay = lot.bays.iter().position(|b| b.model == model);
        let slot = match bay {
            Some(i) => match g.lot[i] {
                Some(lot::LotCar::Veh(s)) => s,
                _ => panic!("no {model} in its bay"),
            },
            None => {
                let h = g
                    .city
                    .homes
                    .iter()
                    .position(|h| h.model == model)
                    .expect("a bay or a home");
                g.home_cars[h].expect("its car")
            }
        };
        assert_eq!(g.vehs[slot].model, model);
        // beside its driver's door, outside, looking at it
        let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        let (_, hi) = g.vehs[slot].bounds;
        let beside = p + r * Vec3::new(hi.x + 0.9, 0.0, 0.3);
        crate::seats::tests::put(&mut g, 0, beside);
        for _ in 0..10 {
            g.step();
        }
        let door = g.door_at(crate::seats::Car::Jolt(slot), None);
        g.look_at(0, door);
        // (its door opened by E, E again in, D-172)
        crate::seats::tests::in_by_e(&mut g, 0);
        let driving = matches!(g.players[0].mode, Mode::Drive { veh } if veh == slot);
        println!("LOOK {model}: E looking at its driver's door, driving it: {driving}");
        assert!(driving, "{model}: in by its door");
        g.out_by_door(0);
        for _ in 0..30 {
            g.step();
        }
        assert!(matches!(g.players[0].mode, Mode::Walk), "{model}: out");
        // a fresh one in its place, a bay's
        let Some(i) = bay else {
            continue;
        };
        let name = g.fresh_bay(i).expect("a fresh one");
        for _ in 0..30 {
            g.step();
        }
        let Some(lot::LotCar::Veh(fresh)) = g.lot[i] else {
            panic!("no fresh {model}");
        };
        let off = (pose(&g.world, g.vehs[fresh].built.chassis).unwrap().0
            - Vec3::from(lot.bays[i].at))
        .with_y(0.0)
        .length();
        println!("LOOK {model}: a fresh {name}, {off:.2} m from its place");
        assert!(g.vehs[fresh].model == model && off < 0.6);
    }
}

/// The dealership's terminal (the auto shop's until D-128) builds both (D-113's rule for the lot's cars).
#[test]
fn the_shop_builds_the_sports_cars() {
    for model in ["saloon", "rally"] {
        assert!(shop::SHOP_MODELS.iter().any(|m| m.0 == model), "{model}");
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        std::mem::forget(_rx);
        g.join(tx);
        let id = g.players[0].id;
        let dealer = g.city.dealer.clone().expect("a dealership");
        let cid = g.players[0].character.unwrap();
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(v3(Vec3::new(dealer.kiosk[0], 0.2, dealer.kiosk[2] - 1.0)))
            .unwrap();
        g.step();
        let n0 = g.vehs.len();
        g.order(
            id,
            shop::Order {
                order: "build".into(),
                model: Some(model.into()),
                paint: None,
            },
        );
        for _ in 0..90 {
            g.step();
        }
        let slot = (n0..g.vehs.len())
            .find(|&s| g.vehs[s].model == model)
            .unwrap_or_else(|| panic!("no {model} built"));
        let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).expect("its chassis");
        let off = (p - Vec3::from(dealer.pad)).with_y(0.0).length();
        println!(
            "SHOP {model}: {off:.2} m from the pad, upright {:.3}",
            (r * Vec3::Y).y
        );
        assert!(off < 1.0 && (r * Vec3::Y).y > 0.98, "{model} on the pad");
    }
}
