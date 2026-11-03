//! The v4 jeep against the v3, case by case: each case runs both through the same code and
//! prints a line for each (`cargo test --release -p gmat jeep4 -- --nocapture
//! --test-threads=1`); the asserts are on the v4.

use super::super::*;
use super::jeep4;
use crate::vehicle::new_world;
use oxijolt::BodySettings;
use std::time::Instant;

const DT: f32 = 1.0 / 60.0;

type Build = fn(Vec3, f32) -> BeamBody;
const BOTH: [(&str, Build); 2] = [("JEEP3", jeep3), ("JEEP4", jeep4)];

fn world() -> (PhysicsWorld, BodyId) {
    let mut w = new_world(2).expect("a world");
    let ground = Shape::new_box(oxijolt::Vec3::new(300.0, 1.0, 300.0)).expect("a box");
    let id = w
        .create_body(
            &ground,
            &BodySettings::new_static()
                .position(RVec3::new(0.0, -1.0, 0.0))
                .friction(0.9),
        )
        .expect("the ground");
    (w, id)
}

fn wall(w: &mut PhysicsWorld, z: f32) {
    let s = Shape::new_box(oxijolt::Vec3::new(3.0, 1.5, 0.5)).expect("a box");
    w.create_body(
        &s,
        &BodySettings::new_static().position(RVec3::new(0.0, 1.5, (z + 0.5).into())),
    )
    .expect("a wall");
}

/// A wall 40 m long, its face at `z`, so a slanted run meets it.
fn long_wall(w: &mut PhysicsWorld, z: f32) {
    let s = Shape::new_box(oxijolt::Vec3::new(20.0, 1.5, 0.5)).expect("a box");
    w.create_body(
        &s,
        &BodySettings::new_static().position(RVec3::new(0.0, 1.5, (z + 0.5).into())),
    )
    .expect("a wall");
}

fn pole(w: &mut PhysicsWorld, x: f32, z: f32, r: f32) {
    let s = Shape::new_cylinder(2.0, r).expect("a cylinder");
    w.create_body(
        &s,
        &BodySettings::new_static().position(RVec3::new(x.into(), 2.0, z.into())),
    )
    .expect("a pole");
}

/// The town's kerb (`city::KERB_HEIGHT` 0.15 m up over `KERB_SLOPE` 0.4 m) across the road,
/// its foot at `z`, the sidewalk 30 m deep behind it; or a square step as high.
fn kerb(w: &mut PhysicsWorld, z: f32, sloped: bool) {
    let (h, slope, deep) = (0.15f32, if sloped { 0.4f32 } else { 0.0 }, 30.0f32);
    let mut pts = Vec::new();
    for x in [-20.0f32, 20.0] {
        pts.push(oxijolt::Vec3::new(x, 0.0, 0.0));
        pts.push(oxijolt::Vec3::new(x, h, slope));
        pts.push(oxijolt::Vec3::new(x, h, deep));
        pts.push(oxijolt::Vec3::new(x, 0.0, deep));
    }
    let s = Shape::new_convex_hull(&pts).expect("a kerb");
    w.create_body(
        &s,
        &BodySettings::new_static()
            .position(RVec3::new(0.0, 0.0, z.into()))
            .friction(0.9),
    )
    .expect("a kerb");
}

/// A point of it in its frame now, against where it was built.
fn moved(j: &BeamBody, name: &str) -> Vec3 {
    let i = j.names[name] as usize;
    j.local_points()[i] - j.shape[i]
}

fn local(j: &BeamBody, name: &str) -> Vec3 {
    j.local_points()[j.names[name] as usize]
}

/// Stood a second with its brakes on, then let off.
fn settled(build: Build, w: &mut PhysicsWorld, at: Vec3, heading: f32) -> BeamBody {
    let mut j = build(at, heading);
    j.set_controls(Controls {
        brake: 1.0,
        hand: 1.0,
        ..Default::default()
    });
    for _ in 0..60 {
        j.step(w, DT);
        let _ = w.step(DT).expect("a step");
    }
    j.set_controls(Controls::default());
    j
}

/// Sent at `kmh` along its forward.
fn send(j: &mut BeamBody, kmh: f32) {
    let (_, r) = j.frame();
    let v = (r * Vec3::Z).with_y(0.0).normalize() * kmh / 3.6;
    for n in &mut j.nodes {
        n.v += v;
    }
    for wh in &mut j.wheels {
        wh.spin = kmh / 3.6 / wh.radius;
    }
    // (being sent is not a stop: the hardest stop counts from here)
    j.last_vel = j.velocity();
    j.peak_g = 0.0;
}

fn run(j: &mut BeamBody, w: &mut PhysicsWorld, ticks: u32) {
    for _ in 0..ticks {
        j.step(w, DT);
        let _ = w.step(DT).expect("a step");
    }
}

/// The nose's crush: how much shorter its bumper's middle stands from where it was built.
fn nose(j: &BeamBody) -> f32 {
    let i = |n: &str| j.names[n] as usize;
    let built = (j.shape[i("bf1lo")] + j.shape[i("bf2lo")]) * 0.5;
    built.z - ((local(j, "bf1lo") + local(j, "bf2lo")) * 0.5).z
}

/// What its points touch now, by name: the ground's and anything else's (a wall, a pole, a
/// kerb), each kept to the points pressed on it (within 1 cm).
fn touching(j: &BeamBody, ground: BodyId) -> (Vec<String>, Vec<String>) {
    let name: HashMap<u32, &str> = j.names.iter().map(|(k, &v)| (v, k.as_str())).collect();
    let (mut on_ground, mut on_other) = (Vec::new(), Vec::new());
    for t in &j.touches {
        let (xa, xb) = (j.nodes[t.a as usize].x, j.nodes[t.b as usize].x);
        let x = xa * (1.0 - t.t) + xb * t.t;
        if (x - t.at.p).dot(t.at.n) - t.r > 0.01 {
            continue;
        }
        let what = if t.a == t.b {
            name.get(&t.a).unwrap_or(&"?").to_string()
        } else {
            format!(
                "{}-{}",
                name.get(&t.a).unwrap_or(&"?"),
                name.get(&t.b).unwrap_or(&"?")
            )
        };
        let list = if t.at.body == ground {
            &mut on_ground
        } else {
            &mut on_other
        };
        if !list.contains(&what) {
            list.push(what);
        }
    }
    (on_ground, on_other)
}

/// After a crash: backed 3 s in reverse at full throttle, then 3 s forward on full lock (the
/// manual gears, as the game drives it). How far each took it and how fast at most; the
/// wheels' loads over the backing's last half second (least and mean, N) and what its points
/// pressed on then.
struct Off {
    back: f32,
    back_kmh: f32,
    fwd: f32,
    fwd_kmh: f32,
    least: Vec<f32>,
    mean: Vec<f32>,
    on_ground: Vec<String>,
    on_other: Vec<String>,
}

fn drive_off(j: &mut BeamBody, w: &mut PhysicsWorld, ground: BodyId) -> Off {
    j.manual = true;
    let mut go = |j: &mut BeamBody, gear: i32, steer: f32, loads: &mut Vec<Vec<f32>>| {
        j.set_gear(gear);
        let from = j.frame().0;
        let mut most = 0.0f32;
        for t in 0..180 {
            j.set_controls(Controls {
                throttle: 1.0,
                steer,
                reverse: gear < 0,
                ..Default::default()
            });
            j.step(w, DT);
            let _ = w.step(DT).expect("a step");
            most = most.max(j.forward_speed().abs());
            if t >= 150 {
                loads.push(j.wheels.iter().map(|w| w.load).collect());
            }
        }
        (j.frame().0.distance(from), most * 3.6)
    };
    let mut loads = Vec::new();
    let (back, back_kmh) = go(j, -1, 0.0, &mut loads);
    let (on_ground, on_other) = touching(j, ground);
    let n = j.wheels.len();
    let least = (0..n)
        .map(|i| loads.iter().map(|l| l[i]).fold(f32::MAX, f32::min).round())
        .collect();
    let mean = (0..n)
        .map(|i| (loads.iter().map(|l| l[i]).sum::<f32>() / loads.len() as f32).round())
        .collect();
    let (fwd, fwd_kmh) = go(j, 1, 1.0, &mut Vec::new());
    Off {
        back,
        back_kmh,
        fwd,
        fwd_kmh,
        least,
        mean,
        on_ground,
        on_other,
    }
}

impl Off {
    fn line(&self) -> String {
        let lifted: Vec<usize> = (0..self.least.len())
            .filter(|&i| self.least[i] <= 0.0)
            .collect();
        format!(
            "backed 3 s {:.1} m ({:.0} km/h at most), wheels' loads least {:?} mean {:?} N, lifted {:?}; pressed on the ground: {:?}, on something else: {:?}; then 3 s on full lock {:.1} m ({:.0} km/h)",
            self.back,
            self.back_kmh,
            self.least,
            self.mean,
            lifted,
            self.on_ground,
            self.on_other,
            self.fwd,
            self.fwd_kmh
        )
    }
}

#[test]
fn jeep4_stands() {
    for (tag, build) in BOTH {
        let (mut w, _) = world();
        let mut j = build(Vec3::ZERO, 0.0);
        j.set_controls(Controls {
            brake: 1.0,
            hand: 1.0,
            ..Default::default()
        });
        let built = j.frame().0.y;
        let t0 = Instant::now();
        run(&mut j, &mut w, 600);
        let ms = t0.elapsed().as_secs_f32() * 1000.0 / 600.0;
        let fastest = j.nodes.iter().map(|n| n.v.length()).fold(0.0, f32::max);
        let (o, r) = j.frame();
        // the lowest point of it that meets the ground, and the lowest of its frame (sprung)
        let name: HashMap<u32, &str> = j.names.iter().map(|(k, &v)| (v, k.as_str())).collect();
        let low = |pick: &dyn Fn(&str) -> bool| {
            (0..j.nodes.len())
                .filter(|&i| j.nodes[i].r > 0.0 && pick(name.get(&(i as u32)).unwrap_or(&"")))
                .map(|i| (j.nodes[i].x.y - j.nodes[i].r, name[&(i as u32)]))
                .fold((f32::MAX, ""), |a, b| if b.0 < a.0 { b } else { a })
        };
        let (lowest, at) = low(&|n| !n.starts_with("ho"));
        let (sprung, sat) = low(&|n| !n.starts_with("ho") && !n.starts_with("da"));
        println!(
            "{tag} {} points, {} beams, {} faces, {} edges, {:.0} kg, stiffest ωh {:.2}; stood 10 s: frame at {:.3} m (built {built:.3}), tilted {:.2}°, fastest point {:.4} m/s, bent {:.4} m, {} broken, wheels' loads {:?} N; lowest point {lowest:.3} m up ({at}), lowest sprung {sprung:.3} m ({sat}); {ms:.3} ms a tick",
            j.nodes.len(),
            j.beams.len(),
            j.faces.len(),
            j.edges.len(),
            j.mass(),
            j.stiffest(DT),
            o.y,
            (r * Vec3::Y).angle_between(Vec3::Y).to_degrees(),
            fastest,
            j.bent(),
            j.broken,
            j.wheels.iter().map(|w| w.load.round()).collect::<Vec<_>>(),
        );
        if tag == "JEEP4" {
            assert!(j.stiffest(DT) < 1.5);
            assert!(fastest < 0.05, "it creeps");
            assert!(j.bent() < 0.01, "it bends standing");
        }
    }
}

#[test]
fn jeep4_drives() {
    for (tag, build) in BOTH {
        let (mut w, _) = world();
        let mut j = build(Vec3::ZERO, 0.0);
        run(&mut j, &mut w, 60);
        j.set_controls(Controls {
            throttle: 1.0,
            ..Default::default()
        });
        let mut at = Vec::new();
        for t in 0..600 {
            j.step(&mut w, DT);
            let _ = w.step(DT).expect("a step");
            if t % 60 == 59 {
                at.push((j.forward_speed() * 3.6).round());
            }
        }
        let (o, _) = j.frame();
        let line = format!(
            "{tag} full throttle 10 s: km/h each second {at:?}, gear {}, {:.0} rpm, {:.2} m off its line, bent {:.4} m",
            j.gear,
            j.rpm,
            o.x,
            j.bent()
        );
        // slowed to 30 km/h, then full left
        j.set_controls(Controls {
            brake: 0.6,
            ..Default::default()
        });
        for _ in 0..600 {
            j.step(&mut w, DT);
            let _ = w.step(DT).expect("a step");
            if j.forward_speed() < 30.0 / 3.6 {
                break;
            }
        }
        j.set_controls(Controls {
            steer: 1.0,
            throttle: 0.15,
            ..Default::default()
        });
        let (_, r0) = j.frame();
        let mut roll = 0.0f32;
        let mut lifted = 0;
        for _ in 0..180 {
            j.step(&mut w, DT);
            let _ = w.step(DT).expect("a step");
            let (_, r) = j.frame();
            roll = roll.max((r * Vec3::X).y.asin().abs().to_degrees());
            if j.wheels.iter().any(|w| w.load <= 0.0) {
                lifted += 1;
            }
        }
        let (_, r1) = j.frame();
        let turned = (r0 * Vec3::Z)
            .with_y(0.0)
            .angle_between((r1 * Vec3::Z).with_y(0.0))
            .to_degrees();
        println!(
            "{line}; steered full left from 30 km/h 3 s: turned {turned:.0}°, at {:.0} km/h, rolled {roll:.1}° at most, a wheel off the ground {lifted} ticks of 180",
            j.forward_speed() * 3.6
        );
        if tag == "JEEP4" {
            assert!(at.last().copied().unwrap_or(0.0) > 40.0);
            assert!(turned > 30.0);
        }
    }
}

/// Into a wall square at 30, 50 and 70 km/h (and 90, past what the v4 is built for), then
/// driven off.
#[test]
fn jeep4_into_a_wall_then_drives_off() {
    for kmh in [30.0f32, 50.0, 70.0, 90.0] {
        for (tag, build) in BOTH {
            let (mut w, ground) = world();
            let mut j = settled(build, &mut w, Vec3::ZERO, 0.0);
            wall(&mut w, 4.5);
            let wb =
                |j: &BeamBody, s: &str| j.at(&format!("hof{s}")).distance(j.at(&format!("hor{s}")));
            let (wbl, wbr) = (wb(&j, "l"), wb(&j, "r"));
            send(&mut j, kmh);
            let mut stopped = None;
            let (mut deepest, mut rebound) = (0.0f32, 0.0f32);
            let gap = 4.5 - j.nodes.iter().map(|n| n.x.z + n.r).fold(f32::MIN, f32::max);
            for t in 0..180 {
                j.step(&mut w, DT);
                let _ = w.step(DT).expect("a step");
                if stopped.is_none() && j.forward_speed() < 0.5 {
                    stopped = Some((t + 1) as f32 * DT - gap / (kmh / 3.6));
                }
                deepest = deepest.max(nose(&j));
                rebound = rebound.max(-j.forward_speed());
            }
            let stop = stopped.unwrap_or(f32::NAN);
            let crash = format!(
                "{tag} WALL {kmh} km/h: the nose {:.2} m shorter ({deepest:.2} at most), the engine {:.3} m back on its frame (block crushed {:.3}), runs {:.0}%, wheelbase left {:+.3} right {:+.3} m, stopped {stop:.3} s after touching (mean {:.0} g), hardest {:.0} g a tick, back off the wall at {:.1} km/h at most, bent {:.2} m, {} torn",
                nose(&j),
                j.engine_shoved(),
                j.engine_crushed(),
                j.engine() * 100.0,
                wb(&j, "l") - wbl,
                wb(&j, "r") - wbr,
                kmh / 3.6 / stop / 9.81,
                j.peak_g,
                rebound * 3.6,
                j.bent(),
                j.broken
            );
            let zs: Vec<String> = [
                "bf1lo", "bf1lb", "rtl0", "rbl0", "rtl1", "rtl2", "rtl3", "e001", "e000", "hofl",
            ]
            .iter()
            .map(|n| format!("{n} {:+.2}", moved(&j, n).z))
            .collect();
            println!(
                "{tag} WALL {kmh} km/h, back in its frame: {}",
                zs.join(", ")
            );
            let off = drive_off(&mut j, &mut w, ground);
            println!("{crash}; {}", off.line());
            assert!(j.nodes.iter().all(|n| n.x.is_finite()));
            if tag == "JEEP4" && kmh <= 50.0 {
                assert!(off.back > 10.0, "it did not drive off after {kmh}");
            }
        }
    }
}

/// Into a lamppost 0.12 m across its radius, dead in the middle of its nose (between the
/// v4's rails), at 30, 50 and 70.
#[test]
fn jeep4_into_a_pole() {
    for kmh in [30.0f32, 50.0, 70.0] {
        for (tag, build) in BOTH {
            let (mut w, ground) = world();
            let mut j = settled(build, &mut w, Vec3::ZERO, 0.0);
            pole(&mut w, 0.0, 4.5, 0.12);
            let i = |n: &str| j.names[n] as usize;
            let bumper0 = (j.shape[i("bf1lo")] + j.shape[i("bf2lo")]) * 0.5;
            let engine0 = bumper0.z - j.shape[i("e001")].z;
            send(&mut j, kmh);
            let mut deepest = f32::MIN;
            for _ in 0..180 {
                j.step(&mut w, DT);
                let _ = w.step(DT).expect("a step");
                let (o, r) = j.frame();
                let pole_in = r.inverse() * (Vec3::new(0.0, 0.5, 4.5) - o);
                deepest = deepest.max(bumper0.z - pole_in.z + 0.12);
            }
            let crash = format!(
                "{tag} POLE {kmh} km/h: the pole's face {deepest:.2} m into it at most (the engine's front {engine0:.2} m in), the engine {:.3} m back (block crushed {:.3}), runs {:.0}%, bent {:.2} m, {} torn",
                j.engine_shoved(),
                j.engine_crushed(),
                j.engine() * 100.0,
                j.bent(),
                j.broken
            );
            let off = drive_off(&mut j, &mut w, ground);
            println!("{crash}; {}", off.line());
            assert!(j.nodes.iter().all(|n| n.x.is_finite()));
            if tag == "JEEP4" && kmh <= 50.0 {
                assert!(deepest < 1.0, "it went through the pole");
            }
        }
    }
}

/// Into a wall that meets only its left 40% at 50 km/h.
#[test]
fn jeep4_offset_into_a_wall_at_50() {
    for (tag, build) in BOTH {
        let (mut w, ground) = world();
        let mut j = settled(build, &mut w, Vec3::ZERO, 0.0);
        let s = Shape::new_box(oxijolt::Vec3::new(1.5, 1.5, 0.5)).expect("a box");
        w.create_body(
            &s,
            &BodySettings::new_static().position(RVec3::new(0.18 + 1.5, 1.5, 5.0)),
        )
        .expect("a wall");
        let (_, r0) = j.frame();
        send(&mut j, 50.0);
        run(&mut j, &mut w, 180);
        let (_, r) = j.frame();
        let yaw = (r0 * Vec3::Z)
            .with_y(0.0)
            .angle_between((r * Vec3::Z).with_y(0.0))
            .to_degrees();
        let wb = |s: &str| j.at(&format!("hof{s}")).distance(j.at(&format!("hor{s}")));
        let toe = (r.inverse() * (j.at("hofl") - j.at("hofr")))
            .with_y(0.0)
            .angle_between(Vec3::X)
            .to_degrees();
        let crash = format!(
            "{tag} OFFSET 40% at 50 km/h: left nose {:.2} m back, right {:.2} m, the left front wheel {:.2} m back, turned {yaw:.0}°, wheelbase left {:.3} right {:.3} m, front axle turned {toe:.1}°, the engine {:.3} m back (crushed {:.3}), runs {:.0}%, bent {:.2} m, {} torn",
            -moved(&j, "bf0lo").z,
            -moved(&j, "bf3lo").z,
            -moved(&j, "hofl").z,
            wb("l"),
            wb("r"),
            j.engine_shoved(),
            j.engine_crushed(),
            j.engine() * 100.0,
            j.bent(),
            j.broken
        );
        let off = drive_off(&mut j, &mut w, ground);
        println!("{crash}; {}", off.line());
        assert!(j.nodes.iter().all(|n| n.x.is_finite()));
    }
}

/// Two of a kind head on, each at 30 and at 50; and a v3 against a v4 at 50.
#[test]
fn jeep4_head_on() {
    let pairs: [(&str, Build, Build, f32); 5] = [
        ("JEEP3 x2", jeep3, jeep3, 30.0),
        ("JEEP4 x2", jeep4, jeep4, 30.0),
        ("JEEP3 x2", jeep3, jeep3, 50.0),
        ("JEEP4 x2", jeep4, jeep4, 50.0),
        ("JEEP3 v JEEP4", jeep3, jeep4, 50.0),
    ];
    for (tag, ba, bb, kmh) in pairs {
        let (mut w, _) = world();
        let mut a = settled(ba, &mut w, Vec3::ZERO, 0.0);
        let mut b = settled(bb, &mut w, Vec3::new(0.0, 0.0, 8.0), std::f32::consts::PI);
        send(&mut a, kmh);
        send(&mut b, kmh);
        let t0 = Instant::now();
        let mut deepest = 0.0f32;
        for _ in 0..240 {
            step_all(&mut [&mut a, &mut b], &mut w, DT);
            let _ = w.step(DT).expect("a step");
            let fa = a.nodes.iter().map(|n| n.x.z).fold(f32::MIN, f32::max);
            let fb = b.nodes.iter().map(|n| n.x.z).fold(f32::MAX, f32::min);
            deepest = deepest.max(fa - fb);
        }
        let ms = t0.elapsed().as_secs_f32() * 1000.0 / 240.0;
        println!(
            "{tag} HEAD ON each at {kmh} km/h: noses {:.2} and {:.2} m shorter, engines {:.3} {:.3} m back, run {:.0}% {:.0}%, fronts overlapped {deepest:.2} m at most, peak {:.0} {:.0} g, bent {:.2} {:.2} m, {} {} torn, {ms:.3} ms a tick for both",
            nose(&a),
            nose(&b),
            a.engine_shoved(),
            b.engine_shoved(),
            a.engine() * 100.0,
            b.engine() * 100.0,
            a.peak_g,
            b.peak_g,
            a.bent(),
            b.bent(),
            a.broken,
            b.broken
        );
        assert!(a.nodes.iter().chain(&b.nodes).all(|n| n.x.is_finite()));
        assert!(deepest < 1.0, "{tag}: one went through the other");
    }
}

/// One at 40 km/h into the other's side, standing broadside: each of a kind, and across.
/// How far the struck side's points went in (its sill, the v4's only; its floor's edge; its
/// top), and the most any point of that side did.
#[test]
fn jeep4_t_bone() {
    let pairs: [(&str, Build, Build); 4] = [
        ("JEEP3 into JEEP3", jeep3, jeep3),
        ("JEEP4 into JEEP4", jeep4, jeep4),
        ("JEEP3 into JEEP4", jeep3, jeep4),
        ("JEEP4 into JEEP3", jeep4, jeep3),
    ];
    for (tag, ba, bb) in pairs {
        let (mut w, _) = world();
        let mut a = settled(ba, &mut w, Vec3::ZERO, 0.0);
        // b's middle 5 m ahead, facing +x: its left (+x in its frame) toward a
        let mut b = settled(
            bb,
            &mut w,
            Vec3::new(0.0, 0.0, 5.0),
            std::f32::consts::FRAC_PI_2,
        );
        let side: Vec<String> = ["ts", "tf", "tt"]
            .iter()
            .flat_map(|p| (0..4).map(move |i| format!("{p}l{i}")))
            .filter(|n| b.names.contains_key(n))
            .collect();
        let x0: Vec<f32> = side.iter().map(|n| local(&b, n).x).collect();
        let (y0, y1) = (a.at("bf1lo").y, a.at("bf1hi").y);
        let low_edge = side.iter().map(|n| b.at(n).y).fold(f32::MAX, f32::min);
        send(&mut a, 40.0);
        let mut through = false;
        let mut shoved = 0.0f32;
        for _ in 0..240 {
            step_all(&mut [&mut a, &mut b], &mut w, DT);
            let _ = w.step(DT).expect("a step");
            let (ob, rb) = b.frame();
            through |= a.nodes.iter().any(|n| (rb.inverse() * (n.x - ob)).x < -0.9);
            shoved = shoved.max(b.velocity().length());
        }
        let ins: Vec<f32> = side
            .iter()
            .zip(&x0)
            .map(|(n, x)| x - local(&b, n).x)
            .collect();
        let at = |p: &str| -> String {
            side.iter()
                .zip(&ins)
                .filter(|(n, _)| n.starts_with(p))
                .map(|(n, d)| format!("{n} {d:.2}"))
                .collect::<Vec<_>>()
                .join(" ")
        };
        let most = ins.iter().copied().fold(0.0f32, f32::max);
        println!(
            "{tag} T-BONE at 40 km/h (the striker's bumper {y0:.2}-{y1:.2} m up, the struck side's lowest point {low_edge:.2}): the struck side in by sill [{}] floor [{}] top [{}] m, {most:.2} at most; the striker's nose {:.2} m shorter; the struck one shoved to {:.1} km/h; through {through}; bent {:.2} / {:.2} m",
            at("ts"),
            at("tf"),
            at("tt"),
            nose(&a),
            shoved * 3.6,
            a.bent(),
            b.bent()
        );
        assert!(!through, "{tag}: through");
        if tag == "JEEP4 into JEEP4" {
            assert!(
                most > 0.03,
                "the side hit at bumper height does not dent the tub"
            );
        }
    }
}

/// Small knocks (the owner, 2026-11-02: "jeep3 stuck after a small crash"): at 15 to 25 km/h
/// into a wall at 20 to 40 degrees, glancing one at 60, a pole 0.5 m off its middle, up the
/// town's kerb square and slanted and a square step as high; each then driven off. What its
/// points press on after, its wheels' loads and any wheel off the ground.
#[test]
fn jeep4_small_knocks_then_drives_off() {
    enum Hit {
        Wall,
        Pole(f32),
        Kerb(bool),
    }
    let cases = [
        ("wall at 30 degrees", 20.0f32, 30.0f32, Hit::Wall),
        ("wall at 20 degrees", 15.0, 20.0, Hit::Wall),
        ("wall at 40 degrees", 25.0, 40.0, Hit::Wall),
        ("wall glanced at 60 degrees", 20.0, 60.0, Hit::Wall),
        ("pole 0.5 m off its middle", 20.0, 0.0, Hit::Pole(0.5)),
        ("pole 0.7 m off its middle", 25.0, 0.0, Hit::Pole(0.7)),
        ("the kerb square", 20.0, 0.0, Hit::Kerb(true)),
        ("the kerb at 30 degrees", 20.0, 30.0, Hit::Kerb(true)),
        ("a square 0.15 m step", 15.0, 0.0, Hit::Kerb(false)),
    ];
    for (what, kmh, heading, hit) in cases {
        for (tag, build) in BOTH {
            let (mut w, ground) = world();
            let mut j = settled(
                build,
                &mut w,
                Vec3::new(0.0, 0.0, -1.0),
                heading.to_radians(),
            );
            match hit {
                Hit::Wall => long_wall(&mut w, 5.0),
                Hit::Pole(x) => pole(&mut w, x, 4.0, 0.12),
                Hit::Kerb(sloped) => kerb(&mut w, 4.0, sloped),
            }
            send(&mut j, kmh);
            run(&mut j, &mut w, 120);
            let crash = format!(
                "{tag} KNOCK {what} at {kmh} km/h: bent {:.2} m, {} torn, the nose {:.2} m shorter, engine {:.0}%",
                j.bent(),
                j.broken,
                nose(&j),
                j.engine() * 100.0
            );
            let off = drive_off(&mut j, &mut w, ground);
            println!("{crash}; {}", off.line());
            assert!(j.nodes.iter().all(|n| n.x.is_finite()));
            if tag == "JEEP4" {
                assert!(off.back > 3.0, "{what}: it backed only {:.2} m", off.back);
            }
        }
    }
}

/// A tick's cost, each the least of three tries (other work on the machine only slows a
/// try): standing, driving, and two head on at 50 km/h.
#[test]
fn jeep4_step_cost() {
    let mut best = [[f32::MAX; 3]; 2];
    for _ in 0..3 {
        for (k, (_, build)) in BOTH.iter().enumerate() {
            let (mut w, _) = world();
            let mut j = settled(*build, &mut w, Vec3::ZERO, 0.0);
            j.set_controls(Controls {
                brake: 1.0,
                hand: 1.0,
                ..Default::default()
            });
            let t0 = Instant::now();
            run(&mut j, &mut w, 300);
            best[k][0] = best[k][0].min(t0.elapsed().as_secs_f32() * 1000.0 / 300.0);
            j.set_controls(Controls {
                throttle: 1.0,
                steer: 0.3,
                ..Default::default()
            });
            let t0 = Instant::now();
            run(&mut j, &mut w, 300);
            best[k][1] = best[k][1].min(t0.elapsed().as_secs_f32() * 1000.0 / 300.0);
            let (mut w, _) = world();
            let mut a = settled(*build, &mut w, Vec3::ZERO, 0.0);
            let mut b = settled(
                *build,
                &mut w,
                Vec3::new(0.0, 0.0, 8.0),
                std::f32::consts::PI,
            );
            send(&mut a, 50.0);
            send(&mut b, 50.0);
            let t0 = Instant::now();
            for _ in 0..240 {
                step_all(&mut [&mut a, &mut b], &mut w, DT);
                let _ = w.step(DT).expect("a step");
            }
            best[k][2] = best[k][2].min(t0.elapsed().as_secs_f32() * 1000.0 / 240.0);
        }
    }
    let ratio: Vec<f32> = (0..3).map(|i| best[1][i] / best[0][i]).collect();
    println!(
        "STEP COST ms a tick, the least of 3: standing JEEP3 {:.3} JEEP4 {:.3}; driving {:.3} {:.3}; two head on at 50 (both) {:.3} {:.3}; JEEP4 / JEEP3 {:.2} {:.2} {:.2}",
        best[0][0],
        best[1][0],
        best[0][1],
        best[1][1],
        best[0][2],
        best[1][2],
        ratio[0],
        ratio[1],
        ratio[2]
    );
}

/// What it sits on standing: each spring's length against its stops and its length at rest,
/// and its frame's points' heights against built.
#[test]
#[ignore]
fn jeep4_look_standing() {
    for (tag, build) in BOTH {
        let (mut w, _) = world();
        let mut j = build(Vec3::ZERO, 0.0);
        j.set_controls(Controls {
            brake: 1.0,
            hand: 1.0,
            ..Default::default()
        });
        run(&mut j, &mut w, 600);
        let name: HashMap<u32, &str> = j.names.iter().map(|(k, &v)| (v, k.as_str())).collect();
        for b in &j.beams {
            if let Give::Spring { lo, hi } = b.give {
                let len = j.nodes[b.a as usize].x.distance(j.nodes[b.b as usize].x);
                let built = j.shape[b.a as usize].distance(j.shape[b.b as usize]);
                println!(
                    "{tag} spring {}-{} len {len:.3} built {built:.3} lo {lo:.3} hi {hi:.3} rest {:.3} k {:.0}",
                    name[&b.a], name[&b.b], b.rest, b.k
                );
            }
        }
        let (o, r) = j.frame();
        for n in [
            "rtl0", "rtl2", "rtl4", "rtl6", "rtl8", "hofl", "horl", "e000", "tfl1",
        ] {
            if let Some(&i) = j.names.get(n) {
                let built = j.shape[i as usize];
                let now = j.nodes[i as usize].x;
                println!(
                    "{tag} {n} y {:.3} (built {:.3} above its frame's built middle)",
                    now.y, built.y
                );
            }
        }
        println!("{tag} frame middle {o:?} up {:?}", r * Vec3::Y);
    }
}

/// Into a wall at 50 km/h: at its deepest, where the energy stored in its beams lies, by the
/// parts they join (the letters of their points' names), and its speed then and after.
#[test]
#[ignore]
fn jeep4_look_wall_energy() {
    for (tag, build) in BOTH {
        let (mut w, _) = world();
        let mut j = settled(build, &mut w, Vec3::ZERO, 0.0);
        wall(&mut w, 4.5);
        send(&mut j, 50.0);
        let name: HashMap<u32, String> = j
            .names
            .iter()
            .map(|(k, &v)| (v, k.chars().filter(|c| c.is_alphabetic()).collect()))
            .collect();
        let mut best = (0.0f32, Vec::new(), 0usize);
        for t in 0..60 {
            j.step(&mut w, DT);
            let _ = w.step(DT).expect("a step");
            let mut by: HashMap<String, f32> = HashMap::new();
            let mut total = 0.0;
            for b in &j.beams {
                if b.broken {
                    continue;
                }
                let len = j.nodes[b.a as usize].x.distance(j.nodes[b.b as usize].x);
                let e = 0.5 * b.k * (len - b.rest).powi(2);
                total += e;
                let (mut p, mut q) = (name[&b.a].clone(), name[&b.b].clone());
                if p > q {
                    std::mem::swap(&mut p, &mut q);
                }
                *by.entry(format!("{p}-{q}")).or_default() += e;
            }
            if total > best.0 {
                let mut v: Vec<(String, f32)> = by.into_iter().collect();
                v.sort_by(|a, b| b.1.total_cmp(&a.1));
                v.truncate(12);
                best = (total, v, t);
            }
        }
        let ke = 0.5 * j.mass() * (50.0f32 / 3.6).powi(2);
        println!(
            "{tag} at 50 km/h ({:.0} kJ moving): most stored {:.1} kJ at tick {}: {}",
            ke / 1000.0,
            best.0 / 1000.0,
            best.2,
            best.1
                .iter()
                .map(|(k, e)| format!("{k} {:.1}", e / 1000.0))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
}

/// How stiff its beams stand as built, by the parts they join: the solver softens a beam
/// too stiff for its points' masses (`govern`).
#[test]
#[ignore]
fn jeep4_look_stiffness() {
    let j = jeep4(Vec3::ZERO, 0.0);
    let name: HashMap<u32, String> = j
        .names
        .iter()
        .map(|(k, &v)| (v, k.chars().filter(|c| c.is_alphabetic()).collect()))
        .collect();
    let mut by: HashMap<String, (f32, f32, f32, usize)> = HashMap::new();
    for b in &j.beams {
        let (mut p, mut q) = (name[&b.a].clone(), name[&b.b].clone());
        if p > q {
            std::mem::swap(&mut p, &mut q);
        }
        let e = by
            .entry(format!("{p}-{q}"))
            .or_insert((f32::MAX, 0.0, 0.0, 0));
        e.0 = e.0.min(b.k);
        e.1 = e.1.max(b.k);
        e.2 += b.deform / b.k;
        e.3 += 1;
    }
    let mut v: Vec<_> = by.into_iter().collect();
    v.sort_by(|a, b| a.0.cmp(&b.0));
    for (k, (lo, hi, give, n)) in v {
        println!(
            "STIFF {k}: {n} beams, k {:.2e}..{:.2e}, stretched {:.3} m at its bend",
            lo,
            hi,
            give / n as f32
        );
    }
}

/// Where a standing tick goes: finding what it touches (Jolt's queries), the points near its
/// own faces, the substeps.
#[test]
#[ignore]
fn jeep4_look_tick() {
    for _ in 0..2 {
        for (tag, build) in BOTH {
            let (mut w, _) = world();
            let mut j = settled(build, &mut w, Vec3::ZERO, 0.0);
            let (mut find, mut near, mut sub, mut rest) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            let mut found = 0;
            for _ in 0..300 {
                let t0 = Instant::now();
                let axes = j.begin(&w, DT);
                found += j.touches.len();
                let t1 = Instant::now();
                let engine = j.engine();
                let ps = {
                    let bodies = [&mut j];
                    pinches(&bodies, DT)
                };
                let t2 = Instant::now();
                let h = DT / SUBSTEPS as f32;
                for s in 0..SUBSTEPS {
                    j.substep(h, (s + 1) as f32 * h, &axes, engine);
                    for p in &ps {
                        pinch(&mut [&mut j], p);
                    }
                }
                let t3 = Instant::now();
                j.end(&mut w, DT);
                let _ = w.step(DT).expect("a step");
                let t4 = Instant::now();
                find += (t1 - t0).as_secs_f32();
                near += (t2 - t1).as_secs_f32();
                sub += (t3 - t2).as_secs_f32();
                rest += (t4 - t3).as_secs_f32();
            }
            let ms = |x: f32| x * 1000.0 / 300.0;
            println!(
                "TICK {tag}: find {:.3} ms ({} touches a tick), near its faces {:.3}, substeps {:.3}, end and Jolt {:.3}",
                ms(find),
                found / 300,
                ms(near),
                ms(sub),
                ms(rest)
            );
        }
    }
}

/// After a 70 km/h wall: which beams tore (by their points' names), each spring's length
/// against its stops, the rear axle's hubs against where they were built.
#[test]
#[ignore]
fn jeep4_look_after_70() {
    for (tag, build) in BOTH {
        let (mut w, _) = world();
        let mut j = settled(build, &mut w, Vec3::ZERO, 0.0);
        wall(&mut w, 4.5);
        send(&mut j, 70.0);
        run(&mut j, &mut w, 180);
        let name: HashMap<u32, &str> = j.names.iter().map(|(k, &v)| (v, k.as_str())).collect();
        let torn: Vec<String> = j
            .beams
            .iter()
            .filter(|b| b.broken)
            .map(|b| format!("{}-{}", name[&b.a], name[&b.b]))
            .collect();
        println!("{tag} after 70: torn {torn:?}");
        for b in &j.beams {
            if let Give::Spring { lo, hi } = b.give {
                let len = j.nodes[b.a as usize].x.distance(j.nodes[b.b as usize].x);
                println!(
                    "{tag} spring {}-{} {len:.3} (stops {lo:.3} {hi:.3})",
                    name[&b.a], name[&b.b]
                );
            }
        }
        for n in [
            "horl", "horr", "hirl", "lprl", "perchrl", "rtl6", "rtl7", "tfl3", "rtl8", "rbl8",
            "bb1lo", "bb1hi", "bb0lo",
        ] {
            if j.names.contains_key(n) {
                let m = moved(&j, n);
                println!(
                    "{tag} {n} moved {:+.2} {:+.2} {:+.2}, y {:.2}",
                    m.x,
                    m.y,
                    m.z,
                    j.at(n).y
                );
            }
        }
    }
}

/// Its points (in its frame), faces and rods standing and after a wall at 50 and 70, for a
/// picture (`train/runs/jeep-mesh.json`, read by a script that draws them).
#[test]
#[ignore]
fn jeep4_look_dump() {
    let mut out = Vec::new();
    for (tag, build) in BOTH {
        for kmh in [0.0f32, 50.0, 70.0] {
            let (mut w, _) = world();
            let mut j = settled(build, &mut w, Vec3::ZERO, 0.0);
            if kmh > 0.0 {
                wall(&mut w, 4.5);
                send(&mut j, kmh);
                run(&mut j, &mut w, 180);
            }
            let (o, r) = j.frame();
            let inv = r.inverse();
            let pts: Vec<[f32; 3]> = j
                .nodes
                .iter()
                .map(|n| (inv * (n.x - o) + Vec3::Y * o.y).to_array())
                .collect();
            let faces: Vec<(u32, u32, u32, &str)> = j
                .faces
                .iter()
                .map(|f| {
                    (
                        f.n[0],
                        f.n[1],
                        f.n[2],
                        j.colours[f.colour as usize].as_str(),
                    )
                })
                .collect();
            let rods: Vec<(u32, u32)> = j.rods.iter().map(|r| (r.a, r.b)).collect();
            let wheels: Vec<([f32; 3], f32)> = (0..j.wheels.len())
                .map(|i| {
                    let (c, _, _) = j.wheel_axes(i);
                    (
                        (inv * (c - o) + Vec3::Y * o.y).to_array(),
                        j.wheels[i].radius,
                    )
                })
                .collect();
            out.push(
                serde_json::json!({"tag": tag, "kmh": kmh, "pts": pts, "faces": faces,
                "rods": rods, "wheels": wheels}),
            );
        }
    }
    let root = lab::motion::repo_root();
    std::fs::write(
        root.join("train/runs/jeep-mesh.json"),
        serde_json::to_string(&out).expect("json"),
    )
    .expect("written");
}

/// Each wheel's toe, degrees: its rolling direction against the frame's nose on the ground,
/// positive toward the car's left (front left, front right, rear left, rear right).
fn toe(j: &BeamBody) -> Vec<f32> {
    let (_, r) = j.frame();
    let nose = (r * Vec3::Z).with_y(0.0);
    (0..j.wheels.len())
        .map(|i| {
            let (_, _, fwd) = j.wheel_axes(i);
            let a = fwd.with_y(0.0);
            nose.cross(a).y.atan2(nose.dot(a)).to_degrees()
        })
        .collect()
}

/// D-60: the hubs braced off their axles' lines. Hung on the line alone, a hub's outer point
/// rose and swung along the car under its tyre's load, and both jeeps stood with their front
/// wheels toed in about 5° and their rear out about 4.5°, scrubbing on a straight line and
/// turning themselves at speed. Standing, and after 8 s of full throttle in a straight line,
/// every wheel within a degree of straight.
#[test]
fn jeep4_wheels_stand_straight() {
    for (tag, build) in BOTH {
        let (mut w, _) = world();
        let mut j = settled(build, &mut w, Vec3::new(0.0, 0.0, -250.0), 0.0);
        let standing = toe(&j);
        let mut kmh = 0.0f32;
        for _ in 0..480 {
            j.set_controls(Controls {
                throttle: 1.0,
                ..Default::default()
            });
            run(&mut j, &mut w, 1);
            kmh = j.forward_speed() * 3.6;
        }
        let driving = toe(&j);
        println!(
            "{tag} toe standing {standing:.2?}, after 8 s of full throttle ({kmh:.0} km/h) {driving:.2?}"
        );
        for t in standing.iter().chain(&driving) {
            assert!(t.abs() < 1.0, "{tag}: a wheel toed {t:.2}°");
        }
    }
}

/// Hard crashes, looking for a blow-up (D-71): each jeep into a wall and into a pole 0.3 m
/// across at 60 to 120 km/h, 3 s: the worst of [`BeamBody::worst`] over the run, beams torn.
#[test]
#[ignore]
fn jeep4_look_hard_crashes() {
    for (what, kmh) in [60.0f32, 80.0, 100.0, 120.0]
        .iter()
        .flat_map(|&k| [("wall", k), ("pole", k)])
    {
        for (tag, build) in BOTH {
            let (mut w, _) = world();
            let mut j = settled(build, &mut w, Vec3::ZERO, 0.0);
            if what == "wall" {
                wall(&mut w, 4.5);
            } else {
                pole(&mut w, 0.0, 4.5, 0.15);
            }
            send(&mut j, kmh);
            let (mut fast, mut stretch, mut far, mut bad) = (0.0f32, 0.0f32, 0.0f32, 0usize);
            for _ in 0..180 {
                j.step(&mut w, DT);
                let _ = w.step(DT).expect("a step");
                let (a, b, c, d) = j.worst();
                fast = fast.max(a);
                stretch = stretch.max(b);
                far = far.max(c);
                bad = bad.max(d);
            }
            println!(
                "HARD {tag} {what} {kmh} km/h: fastest point {fast:.1} m/s against its middle, a whole beam stretched {:.0}% at most, a point {far:.2} m from where it was built, {bad} not finite, {} torn",
                stretch * 100.0,
                j.broken
            );
        }
    }
}

/// D-71's fail-safes: a point thrown 3 m out of the v4 tears every beam to it (none stretches
/// past twice its length as made) and lies as debris (it meets the world); a point that is not
/// finite is put back at the car's middle and its beams torn; no point is left faster than
/// `FASTEST_POINT` against the middle.
#[test]
fn jeep4_fails_safe() {
    let (mut w, _) = world();
    let mut j = settled(jeep4, &mut w, Vec3::new(0.0, 0.0, 100.0), 0.0);
    let thrown = j.names["bf1lo"] as usize;
    let lost = j.names["hifl"] as usize;
    j.nodes[thrown].x += Vec3::new(0.0, 1.0, 3.0);
    j.nodes[thrown].v = Vec3::new(0.0, 0.0, 400.0);
    j.nodes[lost].x = Vec3::NAN;
    run(&mut j, &mut w, 30);
    let whole_to = |i: usize| {
        j.beams
            .iter()
            .filter(|b| !b.broken && (b.a as usize == i || b.b as usize == i))
            .count()
    };
    let (fastest, stretch, _, bad) = j.worst();
    println!(
        "SAFE: the thrown point's whole beams {}, its radius {:.2}; the lost point's {}, put back {} time(s); fastest point {fastest:.1} m/s, a whole beam stretched {:.0}% at most, {bad} not finite, {} torn, {} held to the fastest",
        whole_to(thrown),
        j.nodes[thrown].r,
        whole_to(lost),
        j.rescued,
        stretch * 100.0,
        j.broken,
        j.clamped
    );
    assert_eq!(bad, 0);
    assert!(j.rescued >= 1 && whole_to(lost) == 0);
    assert!(stretch <= 1.0 + 1e-3);
    assert!(fastest <= 100.0 + 1e-3);
    assert!(j.nodes[thrown].r > 0.0);
}
