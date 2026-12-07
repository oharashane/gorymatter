//! Running zombies over, and vehicles over loose bodies (D-93; the owner, 2026-11-04:
//! "driving over/through a zombie should kill/gib it. cars should still hit some debris/gibs,
//! but i think it should have a slightly less effect, especially bodies, it seems weird that
//! running over a leg, will send a dually truck rolling").
//!
//! Every car on the fishtail pad (`fishtail::Rig`), driven through player 0's keys, held at a
//! speed: over a zombie standing, lying or crawling (`over`), and over a cut leg, a corpse or a
//! crate (`bump`).

use super::fishtail::Rig;
use super::*;
use glam::EulerRot;

/// The cars measured, as the owner drives them.
pub(super) const CARS: [&str; 4] = ["jeep4", "sedan", "dually", "motorbike"];

/// Holds `kmh` with W and, over it, a little S.
fn cruise(kmh_now: f32, kmh: f32) -> f32 {
    ((kmh - kmh_now) * 0.15).clamp(-0.3, 1.0)
}

/// The car's way ahead and its left along the ground, from its heading.
fn axes(heading: f32) -> (Vec3, Vec3) {
    (
        Vec3::new(heading.sin(), 0.0, heading.cos()),
        Vec3::new(heading.cos(), 0.0, -heading.sin()),
    )
}

/// How far its front left wheel stands left of its middle (m): where its left wheels run.
fn left_track(r: &Rig) -> f32 {
    let (at, heading, _) = r.pose();
    let (fwd, left) = axes(heading);
    let wheels: Vec<Vec3> = match r.beam {
        Some(c) => {
            let b = &r.g.beams[c].body;
            (0..b.wheels.len()).map(|i| b.wheel_pose(i).0).collect()
        }
        None => {
            let v = &r.g.vehs[r.slot];
            let states = match v.built.vehicle {
                Ride::Car(id) => r.g.world.vehicle(id).map_or(vec![], |c| c.wheels()),
                Ride::Bike(id) => r.g.world.vehicle(id).map_or(vec![], |c| c.wheels()),
                Ride::Tracked(id) => r.g.world.vehicle(id).map_or(vec![], |c| c.wheels()),
            };
            states
                .iter()
                .filter_map(|w| w.contact.map(|c| Vec3::from(c.position)))
                .collect()
        }
    };
    wheels
        .iter()
        .filter(|w| (**w - at).dot(fwd) > 0.0)
        .map(|w| (*w - at).dot(left))
        .fold(0.0f32, f32::max)
}

/// The zombie set down on the pad (the only one past x = 3000), if it is still a zombie.
fn ours(g: &Game) -> Option<usize> {
    g.zombies
        .iter()
        .position(|z| pose(&g.world, z.body.parts[h::PELVIS]).is_some_and(|(p, _)| p.x > 3000.0))
}

/// A zombie on the road: standing (walking at the car), lying (on its back across the road,
/// its motors let go, alive), or crawling (both legs off, D-55).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Target {
    Standing,
    Lying,
    Crawler,
}

/// What a car did to a zombie it drove over.
#[derive(Debug, Default, Clone)]
pub(super) struct Over {
    /// Its speed as it met the zombie (km/h).
    pub met: f32,
    /// Dead, and how; taken apart; the limbs off.
    pub dead: bool,
    pub gibbed: bool,
    pub off: Vec<&'static str>,
    /// The most weight a vehicle put on its trunk or head in a tick (N), and on which part.
    pub load: f32,
    pub part: &'static str,
    /// The ticks its trunk or head bore more than 1 kN.
    pub ticks: u32,
    /// How the car rode it (D-168's additions' measure): the most it rolled and pitched
    /// (degrees), its middle's most rise (m), and the longest any of its wheels was off the
    /// road (s, a Jolt car's).
    pub roll: f32,
    pub pitch: f32,
    pub rise: f32,
    pub wheel_off: f32,
}

/// `model` held at `kmh` over a zombie `what`, its middle (or for one lying or crawling, its
/// chest) on the car's left wheels' line (the bike's own), set down ahead as the car holds its
/// speed, far enough that it is down before the car is there.
pub(super) fn over(model: &'static str, kmh: f32, what: Target) -> Over {
    let mut r = Rig::new(model);
    let pi = std::f32::consts::PI;
    // one lying or crawling is made beside the road first and left to go down
    if what != Target::Standing {
        let (at0, heading, _) = r.pose();
        let (fwd, left) = axes(heading);
        let aside = at0.with_y(0.0) + left * 40.0 + fwd * 20.0;
        r.g.spawn_zombie(aside, heading - pi / 2.0)
            .expect("a zombie");
        let z = r.g.zombies.len() - 1;
        if what == Target::Lying {
            // (its motors let go and pushed over backwards: it lies on its back, alive)
            r.g.stun_zombie(z, 100_000);
            let chest = r.g.zombies[z].body.parts[h::CHEST];
            if let Ok(mut b) = r.g.world.body_mut(chest) {
                let _ = b.add_impulse((left * 60.0).into());
            }
        } else {
            r.g.cut_zombie(z, h::THIGH_L).expect("a leg off");
            r.g.cut_zombie(z, h::THIGH_R).expect("the other");
        }
        for _ in 0..180 {
            r.step(0.0, 0.0);
        }
    }
    r.up_to(kmh, 60.0);
    for _ in 0..60 {
        let k = r.forward() * 3.6;
        r.step(cruise(k, kmh), 0.0);
    }
    let (at, heading, _) = r.pose();
    let (fwd, left) = axes(heading);
    let side = if what == Target::Standing {
        0.0
    } else {
        left_track(&r)
    };
    let ahead = kmh / 3.6 + 7.0;
    let spot = at.with_y(0.0) + fwd * ahead + left * side;
    match what {
        // (facing the car: it walks at it)
        Target::Standing => r.g.spawn_zombie(spot, heading + pi).expect("a zombie"),
        // (its chest on the spot: lying across the road, its head to the left; crawling at the
        // car along its left wheels' line)
        _ => {
            let z = ours(&r.g).expect("ours");
            let parts = r.g.zombies[z].body.parts.clone();
            let at = |i: usize| pose(&r.g.world, parts[i]).map_or(Vec3::ZERO, |p| p.0);
            let (chest, length) = (at(h::CHEST), (at(h::HEAD) - at(h::PELVIS)).with_y(0.0));
            let want = if what == Target::Lying { left } else { -fwd };
            let turn = Quat::from_rotation_arc(length.normalize_or(Vec3::X), want);
            let turn = Quat::from_rotation_y(turn.to_euler(EulerRot::YXZ).0);
            carry(&mut r.g, &parts, chest, spot.with_y(chest.y) - chest, turn);
        }
    }
    let mut o = Over::default();
    let mut met = false;
    let y0 = r.pose().0.y;
    let mut off_ticks = 0u32;
    for _ in 0..(14.0 / DT) as u32 {
        let k = r.forward() * 3.6;
        r.step(cruise(k, kmh), 0.0);
        let (roll, pitch, _) = attitude(&r);
        o.roll = o.roll.max(roll.abs());
        o.pitch = o.pitch.max(pitch.abs());
        o.rise = o.rise.max(r.pose().0.y - y0);
        let off = match r.g.vehs.get(r.slot).map(|v| v.built.vehicle) {
            Some(Ride::Car(id)) if r.beam.is_none() => r.g.world.vehicle(id).is_ok_and(|c| {
                (0..c.wheel_count()).any(|i| c.wheel(i).is_some_and(|w| w.contact.is_none()))
            }),
            _ => false,
        };
        off_ticks = if off { off_ticks + 1 } else { 0 };
        o.wheel_off = o.wheel_off.max(off_ticks as f32 * DT);
        let Some(z) = ours(&r.g) else {
            break;
        };
        outcome(&r.g, z, what, &mut o);
        let zb = &r.g.zombies[z];
        let trunk = [h::PELVIS, h::ABDOMEN, h::CHEST, h::HEAD];
        for (b, n, _) in r.g.vehicle_loads() {
            if let Some(&p) = trunk.iter().find(|&&p| zb.body.parts[p] == b) {
                if n > o.load {
                    o.load = n;
                    o.part = h::PARTS[p].name;
                }
                if n > 1000.0 {
                    o.ticks += 1;
                }
            }
        }
        // (met: the car's middle within 4 m of its pelvis)
        let pelvis = pose(&r.g.world, zb.body.parts[h::PELVIS]).map_or(spot, |p| p.0);
        let (car, _, _) = r.pose();
        if std::env::var("ROADKILL_TRACE").is_ok() && r.g.tick % 3 == 0 {
            let rel = |p: Vec3| {
                let d = p - spot;
                format!("{:+.2},{:+.2},{:.2}", d.dot(fwd), d.dot(left), p.y)
            };
            let part =
                |i: usize| pose(&r.g.world, zb.body.parts[i]).map_or("-".to_string(), |p| rel(p.0));
            let loads: Vec<String> =
                r.g.vehicle_loads()
                    .iter()
                    .filter_map(|(b, n, _)| {
                        zb.body
                            .parts
                            .iter()
                            .position(|p| p == b)
                            .map(|i| format!("{} {:.0}", h::PARTS[i].name, n))
                    })
                    .collect();
            eprintln!(
                "TRACE t {:.2} z{z} brain {} car {} {:.1} km/h | pelvis {} chest {} head {} | {}",
                r.t,
                zb.brain.is_some(),
                rel(car),
                k,
                part(h::PELVIS),
                part(h::CHEST),
                part(h::HEAD),
                loads.join(" ")
            );
        }
        if !met && car.with_y(0.0).distance(pelvis.with_y(0.0)) < 4.0 {
            met = true;
            o.met = k;
        }
        // (done: 12 m past it, or stopped against it for 3 s)
        if (car - spot).dot(fwd) > 12.0 {
            break;
        }
    }
    o
}

/// What has become of zombie `z` (the dead are taken away as remains 10 s after, so it is
/// read every tick).
fn outcome(g: &Game, z: usize, what: Target, o: &mut Over) {
    let zb = &g.zombies[z];
    o.dead |= !g.zombie_alive(z);
    o.gibbed |= zb.gibbed;
    o.off = (0..h::PART_COUNT)
        .filter(|&i| zb.body.spec.parts[i].cut)
        .filter(|&i| {
            h::PARTS[i]
                .parent
                .is_none_or(|p| !zb.body.spec.parts[p as usize].cut)
        })
        .filter(|&i| what != Target::Crawler || !matches!(i, h::THIGH_L | h::THIGH_R))
        .map(|i| h::PARTS[i].name)
        .collect();
}

/// Each of `model`'s tyres' share of its weight (N), as `tyres_on_flesh` caps a tyre's press.
fn share(model: &'static str) -> f32 {
    let r = Rig::new(model);
    match r.beam {
        Some(c) => {
            let b = &r.g.beams[c].body;
            b.mass() * 9.81 / b.wheels.len() as f32
        }
        None => {
            let v = &r.g.vehs[r.slot];
            let n = match v.built.vehicle {
                Ride::Car(id) => r.g.world.vehicle(id).map_or(1, |c| c.wheel_count()),
                Ride::Bike(id) => r.g.world.vehicle(id).map_or(1, |c| c.wheel_count()),
                Ride::Tracked(id) => r.g.world.vehicle(id).map_or(1, |c| c.wheel_count()),
            };
            r.g.struck_mass(v.built.chassis) * 9.81 / n as f32
        }
    }
}

/// One cell of the table: "dead" / "apart" / "alive", the limbs off, the most weight on its
/// trunk or head.
fn cell(o: &Over) -> String {
    let how = if o.gibbed {
        "apart"
    } else if o.dead {
        "dead"
    } else {
        "alive"
    };
    let off = if o.off.is_empty() || o.gibbed {
        String::new()
    } else {
        format!(" -{}", o.off.join(","))
    };
    format!(
        "{how}{off} (met {:.0}, {:.0} N on its {}, {} t>1kN)",
        o.met,
        o.load,
        if o.part.is_empty() { "-" } else { o.part },
        o.ticks
    )
}

/// The table: each car at 5 to 40 km/h over a zombie standing, lying and crawling
/// (`ROADKILL_CARS=sedan,dually` for some of them).
#[test]
#[ignore = "a measure: cargo test -p play --release run_over_table -- --ignored --nocapture"]
fn run_over_table() {
    let cars: Vec<String> = std::env::var("ROADKILL_CARS")
        .map(|s| s.split(',').map(str::to_string).collect())
        .unwrap_or_else(|_| CARS.iter().map(|s| s.to_string()).collect());
    for model in CARS.iter().filter(|m| cars.iter().any(|c| c == *m)) {
        eprintln!(
            "ROADKILL {model}: each tyre's share of its weight {:.0} N",
            share(model)
        );
        for what in [Target::Standing, Target::Lying, Target::Crawler] {
            // (`ROADKILL_TARGETS=Crawler`: some of them)
            if std::env::var("ROADKILL_TARGETS").is_ok_and(|t| !t.contains(&format!("{what:?}"))) {
                continue;
            }
            let mut row = Vec::new();
            for kmh in [5.0f32, 10.0, 15.0, 20.0, 30.0, 40.0] {
                let o = over(model, kmh, what);
                row.push(format!("{kmh:.0}: {}", cell(&o)));
                eprintln!(
                    "RIDE {model} {what:?} {kmh:.0}: rolled {:.1}°, pitched {:.1}°, rose {:.3} m, a wheel off {:.2} s",
                    o.roll, o.pitch, o.rise, o.wheel_off
                );
            }
            eprintln!("ROADKILL {model} {what:?} | {}", row.join(" | "));
        }
    }
}

/// One run, traced: `ROADKILL_ONE=sedan,10,Lying ROADKILL_TRACE=1`.
#[test]
#[ignore = "a trace: ROADKILL_ONE=model,kmh,Standing|Lying|Crawler ROADKILL_TRACE=1"]
fn run_over_one() {
    let spec = std::env::var("ROADKILL_ONE").unwrap_or_else(|_| "sedan,10,Lying".into());
    let v: Vec<&str> = spec.split(',').collect();
    let model = CARS
        .iter()
        .chain(["jeep", "jeep2", "jeep3", "police", "cyber"].iter())
        .find(|m| **m == v[0])
        .copied()
        .expect("a car");
    let kmh: f32 = v[1].parse().unwrap();
    let what = match v[2] {
        "Standing" => Target::Standing,
        "Crawler" => Target::Crawler,
        _ => Target::Lying,
    };
    let o = over(model, kmh, what);
    eprintln!("ONE {model} {kmh} {what:?}: {}", cell(&o));
}

/// What a car runs over on the road.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Debris {
    Leg,
    Corpse,
    Crate,
}

/// Where on the road: under the left wheels lying across, under them lying along, or across
/// the middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Place {
    LeftAcross,
    LeftAlong,
    MiddleAcross,
}

/// How a car rode over a thing: its most roll and pitch from level (degrees) from meeting it
/// to 3 s after, whether it went down (rolled past 52°, the bike's fallen lean, or past 90°
/// pitched), and whether its driver was still driving.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Bump {
    pub roll: f32,
    pub pitch: f32,
    pub over: bool,
    pub driving: bool,
    pub met: f32,
}

/// The car's roll (left wheels up positive) and pitch (nose up positive), degrees, and how
/// upright it is (its up's height, 1 level).
fn attitude(r: &Rig) -> (f32, f32, f32) {
    let rot = match r.beam {
        Some(c) => r.g.beams[c].body.frame().1,
        None => pose(&r.g.world, r.g.vehs[r.slot].built.chassis).map_or(Quat::IDENTITY, |p| p.1),
    };
    let (side, nose, up) = (rot * Vec3::X, rot * Vec3::Z, rot * Vec3::Y);
    (
        -side.y.clamp(-1.0, 1.0).asin().to_degrees(),
        nose.y.clamp(-1.0, 1.0).asin().to_degrees(),
        up.y,
    )
}

/// Every part of `body` moved by `by` and turned by `turn` about `about`, still.
pub(super) fn carry(g: &mut Game, parts: &[BodyId], about: Vec3, by: Vec3, turn: Quat) {
    for &p in parts {
        let Some((at, rot)) = pose(&g.world, p) else {
            continue;
        };
        let to = about + by + turn * (at - about);
        if let Ok(mut b) = g.world.body_mut(p) {
            let _ = b.set_position_and_rotation(
                v3(to),
                (turn * rot).into(),
                oxijolt::Activation::Activate,
            );
            let _ = b.set_linear_velocity(oxijolt::Vec3::new(0.0, 0.0, 0.0));
            let _ = b.set_angular_velocity(oxijolt::Vec3::new(0.0, 0.0, 0.0));
        }
    }
}

/// `model` held at `kmh` over a `what` lying at `place` ahead of it.
pub(super) fn bump(model: &'static str, kmh: f32, what: Debris, place: Place) -> Bump {
    let mut r = Rig::new(model);
    let (at0, heading, _) = r.pose();
    let (fwd, left) = axes(heading);
    // a leg or a corpse made beside the road and left to lie
    let aside = at0.with_y(0.0) + left * 40.0 + fwd * 20.0;
    let mut parts: Vec<BodyId> = Vec::new();
    if what != Debris::Crate {
        r.g.spawn_zombie(aside, heading).expect("a zombie");
        for _ in 0..60 {
            r.step(0.0, 0.0);
        }
        let z = r.g.zombies.len() - 1;
        if what == Debris::Leg {
            r.g.cut_zombie(z, h::THIGH_L).expect("a leg off");
            parts = r.g.pieces.last().expect("the leg").parts.clone();
            let z = r.g.zombies.len() - 1;
            r.g.cut_zombie(z, h::HEAD).expect("its head");
            // (the rest of it away from the road)
            let rest = r.g.zombies[z].body.parts.clone();
            carry(&mut r.g, &rest, aside, left * 30.0, Quat::IDENTITY);
        } else {
            r.g.cut_zombie(z, h::HEAD).expect("its head");
            parts = r.g.zombies[z].body.parts.clone();
        }
        // (only the parts it still has: a cut part is a sensor)
        for _ in 0..180 {
            r.step(0.0, 0.0);
        }
    }
    r.up_to(kmh, 60.0);
    for _ in 0..60 {
        let k = r.forward() * 3.6;
        r.step(cruise(k, kmh), 0.0);
    }
    let (at, heading, _) = r.pose();
    let (fwd, left) = axes(heading);
    let side = match place {
        Place::MiddleAcross => 0.0,
        _ => left_track(&r),
    };
    let ahead = kmh / 3.6 * 1.0 + 10.0;
    let spot = at.with_y(0.0) + fwd * ahead + left * side;
    if what == Debris::Crate {
        let turn = if place == Place::LeftAlong { 0.0 } else { 0.4 };
        let b =
            r.g.world
                .create_body(
                    &Shape::new_box(oxijolt::Vec3::new(0.5, 0.5, 0.5)).unwrap(),
                    &BodySettings::new_dynamic()
                        .position(v3(spot + Vec3::Y * 0.5))
                        .rotation(Quat::from_rotation_y(heading + turn).into())
                        .mass(30.0)
                        .friction(0.8)
                        .motion_quality(MotionQuality::LinearCast),
                )
                .unwrap();
        parts.push(b);
    } else {
        // (a severed piece lying still is made one solid body, D-168's additions: followed to it,
        // each part it kept where it lies in it)
        parts = parts.iter().map(|&p| r.g.follow(p)).collect();
        parts.dedup();
        let solid =
            r.g.pieces
                .iter()
                .find(|b| crate::solid::is_solid(b) && parts.contains(&b.parts[0]));
        // laid with its length across the road (or along it), its middle on the spot
        let pts: Vec<Vec3> = match solid {
            Some(body) => (0..body.parts.len())
                .filter(|&i| !body.spec.parts[i].cut)
                .filter_map(|i| r.g.part_pose(body, i).map(|q| q.0))
                .collect(),
            None => parts
                .iter()
                .copied()
                .filter(|&p| r.g.world.body(p).is_ok_and(|b| !b.is_sensor()))
                .filter_map(|p| pose(&r.g.world, p).map(|q| q.0))
                .collect(),
        };
        let mid = pts.iter().copied().sum::<Vec3>() / pts.len().max(1) as f32;
        let (a, b) = pts.iter().fold((mid, mid), |(a, b), p| {
            if p.distance(mid) > a.distance(mid) {
                (*p, b)
            } else {
                (a, b)
            }
        });
        let _ = b;
        let length = (a - mid).with_y(0.0).normalize_or(Vec3::X);
        let want = if place == Place::LeftAlong { fwd } else { left };
        let turn = Quat::from_rotation_arc(length, want);
        let turn = Quat::from_rotation_y(turn.to_euler(EulerRot::YXZ).0);
        carry(&mut r.g, &parts, mid, spot.with_y(mid.y) - mid, turn);
    }
    let mut b = Bump::default();
    let mut met = false;
    for _ in 0..(10.0 / DT) as u32 {
        let k = r.forward() * 3.6;
        r.step(cruise(k, kmh), 0.0);
        let (car, _, _) = r.pose();
        let along = (car - spot).dot(fwd);
        if !met && along > -4.0 {
            met = true;
            b.met = k;
        }
        if met {
            let (roll, pitch, up) = attitude(&r);
            b.roll = b.roll.max(roll.abs());
            b.pitch = b.pitch.max(pitch.abs());
            b.over |= up < 0.0 || roll.abs() > FALLEN_LEAN.to_degrees();
            if std::env::var("ROADKILL_TRACE").is_ok() && along < 8.0 {
                trace_wheels(&r, &parts, along, roll, pitch);
            }
        }
        if along > kmh / 3.6 * 3.0 + 4.0 {
            break;
        }
    }
    b.driving = matches!(r.g.players[0].mode, Mode::Drive { .. } | Mode::Beam { .. });
    b
}

/// One tick of a trace: the car's place past the thing, roll and pitch, each wheel's load
/// (kN) and what it stands on (`.` the ground, `#` a part of the thing), and the thing's
/// fastest part.
fn trace_wheels(r: &Rig, parts: &[BodyId], along: f32, roll: f32, pitch: f32) {
    let mut wheels = Vec::new();
    match r.beam {
        Some(c) => {
            let b = &r.g.beams[c].body;
            for w in &b.wheels {
                wheels.push(format!("{:.1}", w.load / 1000.0));
            }
            for (body, imp) in b.wheels_pressed() {
                if parts.contains(&body) {
                    wheels.push(format!("#{:.1}", imp.length() / DT / 1000.0));
                }
            }
            for (body, imp) in b.pushed() {
                if parts.contains(&body) {
                    wheels.push(format!("p{:.1}", imp.length() / DT / 1000.0));
                }
            }
        }
        None => {
            let v = &r.g.vehs[r.slot];
            let states = match v.built.vehicle {
                Ride::Car(id) => r.g.world.vehicle(id).map_or(vec![], |c| c.wheels()),
                Ride::Bike(id) => r.g.world.vehicle(id).map_or(vec![], |c| c.wheels()),
                Ride::Tracked(id) => r.g.world.vehicle(id).map_or(vec![], |c| c.wheels()),
            };
            for w in states {
                let on = match w.contact {
                    Some(c) if parts.contains(&c.body) => "#",
                    Some(_) => ".",
                    None => " ",
                };
                wheels.push(format!(
                    "{on}{:.1}/{:.2}{}",
                    w.suspension_lambda / DT / 1000.0,
                    w.suspension_length,
                    if w.hit_hard_point { "!" } else { "" }
                ));
            }
        }
    }
    let fastest = parts
        .iter()
        .filter_map(|&p| r.g.world.body(p).ok())
        .map(|b| Vec3::from(b.linear_velocity()).length())
        .fold(0.0f32, f32::max);
    let live: Vec<Vec3> = parts
        .iter()
        .filter_map(|&p| pose(&r.g.world, p).map(|q| q.0))
        .collect();
    let (car, heading, _) = r.pose();
    let (fwd, left) = axes(heading);
    let near = live
        .iter()
        .map(|p| *p - car)
        .min_by(|a, b| a.length().total_cmp(&b.length()))
        .map_or("-".to_string(), |d| {
            format!("{:+.2},{:+.2},{:.2}", d.dot(fwd), d.dot(left), d.y + car.y)
        });
    eprintln!(
        "TRACE {along:+.2} roll {roll:+.2} pitch {pitch:+.2} | {} | thing {fastest:.1} m/s, {} parts, nearest {near}",
        wheels.join(" "),
        live.len()
    );
}

/// One bump, traced: `ROADKILL_BUMP=dually,30,Leg,LeftAlong ROADKILL_TRACE=1`.
#[test]
#[ignore = "a trace: ROADKILL_BUMP=model,kmh,Leg|Corpse|Crate,LeftAcross|LeftAlong|MiddleAcross"]
fn bump_one() {
    let spec = std::env::var("ROADKILL_BUMP").unwrap_or_else(|_| "dually,30,Leg,LeftAlong".into());
    let v: Vec<&str> = spec.split(',').collect();
    let model = CARS
        .iter()
        .chain(["jeep", "jeep2", "jeep3", "police", "cyber"].iter())
        .find(|m| **m == v[0])
        .copied()
        .expect("a car");
    let kmh: f32 = v[1].parse().unwrap();
    let what = match v[2] {
        "Corpse" => Debris::Corpse,
        "Crate" => Debris::Crate,
        _ => Debris::Leg,
    };
    let place = match v[3] {
        "LeftAcross" => Place::LeftAcross,
        "MiddleAcross" => Place::MiddleAcross,
        _ => Place::LeftAlong,
    };
    let b = bump(model, kmh, what, place);
    eprintln!("ONE {spec}: {b:?}");
}

/// The table: each car at 30 and 50 km/h over a cut leg, a corpse and a crate, three ways
/// (`ROADKILL_CARS=dually` for some of them).
#[test]
#[ignore = "a measure: cargo test -p play --release bump_table -- --ignored --nocapture"]
fn bump_table() {
    let cars: Vec<String> = std::env::var("ROADKILL_CARS")
        .map(|s| s.split(',').map(str::to_string).collect())
        .unwrap_or_else(|_| CARS.iter().map(|s| s.to_string()).collect());
    for model in CARS.iter().filter(|m| cars.iter().any(|c| c == *m)) {
        for kmh in [30.0f32, 50.0] {
            for what in [Debris::Leg, Debris::Corpse, Debris::Crate] {
                let mut cells = Vec::new();
                let (mut roll, mut pitch, mut overs) = (0.0f32, 0.0f32, 0);
                for place in [Place::LeftAcross, Place::LeftAlong, Place::MiddleAcross] {
                    let b = bump(model, kmh, what, place);
                    roll = roll.max(b.roll);
                    pitch = pitch.max(b.pitch);
                    overs += b.over as u32;
                    cells.push(format!(
                        "{place:?} roll {:.1} pitch {:.1}{}{}",
                        b.roll,
                        b.pitch,
                        if b.over { " OVER" } else { "" },
                        if b.driving { "" } else { " thrown" }
                    ));
                }
                eprintln!(
                    "BUMP {model} {kmh:.0} {what:?}: worst roll {roll:.1} pitch {pitch:.1}, over {overs} of 3 | {}",
                    cells.join(" | ")
                );
            }
        }
    }
}

/// D-93: a tyre's weight on a lying zombie's trunk or head kills it at a crawl, the sedan's
/// and the motorbike's alike; it is not taken apart under the gib speed.
#[test]
fn a_tyre_on_its_trunk_kills_a_zombie() {
    // (and the e-bike's narrow tyre, D-119)
    for model in ["sedan", "motorbike", "ebike"] {
        let o = over(model, 10.0, Target::Lying);
        eprintln!("CRUSH {model} at 10 km/h over one lying: {}", cell(&o));
        assert!(o.dead && !o.gibbed, "{model}: {}", cell(&o));
        assert!(
            o.load > crate::roadkill::CRUSH * 1.5,
            "{model}: a tyre bore down {:.0} N",
            o.load
        );
    }
}

/// D-93: a cut leg under its left wheels does not roll the dually (it rolled 8.5° over one at
/// 30 km/h before, up on its left wheels for a second).
#[test]
fn a_leg_does_not_roll_the_dually() {
    let b = bump("dually", 30.0, Debris::Leg, Place::LeftAlong);
    eprintln!("LEG the dually at 30 km/h over a leg: {b:?}");
    assert!(b.roll < 2.0 && b.pitch < 2.0 && !b.over, "{b:?}");
}

/// D-93: the dually's plow, 4.6 m ahead of its middle, takes a zombie apart at 40 km/h, as
/// any car's front does (before, the plow shoved it aside whole).
#[test]
fn the_plow_takes_a_zombie_apart_at_forty() {
    let o = over("dually", 40.0, Target::Standing);
    eprintln!("PLOW the dually at 40 km/h into one standing: {}", cell(&o));
    assert!(o.gibbed, "{}", cell(&o));
}

/// D-93: what the tyres' press and the contact listener's sides cost the step, in the town
/// as it starts (its horde, its parked cars): each asked 600 times after 300 steps.
#[test]
#[ignore = "a measure: cargo test -p play --release roadkill_cost -- --ignored --nocapture"]
fn roadkill_cost() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    drop(rx);
    g.join(tx);
    for _ in 0..300 {
        g.step();
    }
    let t = std::time::Instant::now();
    for _ in 0..600 {
        g.tyres_on_flesh();
    }
    let tyres = t.elapsed().as_secs_f64() / 600.0 * 1e6;
    let t = std::time::Instant::now();
    for _ in 0..600 {
        g.flesh_sides();
    }
    let sides = t.elapsed().as_secs_f64() / 600.0 * 1e6;
    let t = std::time::Instant::now();
    for _ in 0..600 {
        g.step();
    }
    let step = t.elapsed().as_secs_f64() / 600.0 * 1e3;
    eprintln!(
        "COST {} vehicles, {} beam cars, {} zombies: the tyres {tyres:.1} µs, the sides {sides:.1} µs, a whole step {step:.2} ms",
        g.vehs.len(),
        g.beams.len(),
        g.zombies.len()
    );
}

/// `model` held at `kmh` past a zombie set down standing `side` m left of its line, far enough
/// ahead that it has turned to the car: whether it came apart, and whether the old distance rule
/// would have had it (a part's speed changed by more than `GIB_DV` in a tick within `GIB_NEAR` of
/// the car's middle).
fn past(model: &'static str, kmh: f32, side: f32) -> (bool, bool) {
    let mut r = Rig::new(model);
    r.up_to(kmh, 60.0);
    for _ in 0..60 {
        let k = r.forward() * 3.6;
        r.step(cruise(k, kmh), 0.0);
    }
    let (at, heading, _) = r.pose();
    let (fwd, left) = axes(heading);
    let spot = at.with_y(0.0) + fwd * (kmh / 3.6 + 7.0) + left * side;
    r.g.spawn_zombie(spot, heading + std::f32::consts::PI)
        .expect("a zombie");
    let z = r.g.zombies.len() - 1;
    let speeds = |g: &Game| -> Vec<(Vec3, Vec3)> {
        g.zombies[z]
            .body
            .parts
            .iter()
            .filter_map(|&p| {
                let b = g.world.body(p).ok()?;
                Some((Vec3::from(b.position()), Vec3::from(b.linear_velocity())))
            })
            .collect()
    };
    let mut was = speeds(&r.g);
    let mut old_rule = false;
    for _ in 0..(6.0 / DT) as u32 {
        let k = r.forward() * 3.6;
        r.step(cruise(k, kmh), 0.0);
        let now = speeds(&r.g);
        let (car, _, _) = r.pose();
        old_rule |= now.len() == was.len()
            && now
                .iter()
                .zip(&was)
                .any(|(n, w)| (n.1 - w.1).length() > GIB_DV && n.0.distance(car) < GIB_NEAR);
        was = now;
        if r.g.zombies[z].gibbed || (car - spot).dot(fwd) > 8.0 {
            break;
        }
    }
    (r.g.zombies[z].gibbed, old_rule)
}

/// rpmgib (the owner, watching the demo: "collisions with zombies seem to miss but still gib"): a
/// car gibs only a zombie it touches. A sedan at 50 km/h past a zombie 2.2 m off its line never
/// met it (no contact between them), yet its foot, swinging round after the car, changed speed by
/// 5.09 m/s in a tick 3.26 m from the car's middle, and the distance rule took it apart; one in
/// its way still comes apart.
#[test]
fn a_car_gibs_only_a_zombie_it_touches() {
    let (gibbed, _) = past("sedan", 50.0, 0.0);
    assert!(gibbed, "a zombie in the sedan's way comes apart");
    let (gibbed, old_rule) = past("sedan", 50.0, 2.2);
    assert!(
        old_rule,
        "the old distance rule would have taken the one passed apart"
    );
    assert!(
        !gibbed,
        "the zombie the sedan passed, never touching it, is whole"
    );
}
