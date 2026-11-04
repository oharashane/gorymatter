//! The beam cars against what they hit and what hits them (D-71; the owner, 2026-11-03:
//! "jeep4 can't seem to kill zombies, i think its too light", and "the jeep4 crumpled and turned
//! nearly inside out, and vertexes came outside of the car stretching across everywhere").

use super::fishtail::Rig;
use super::*;

/// What one car did to one thing in its path: its speed meeting it and 0.5 s after (km/h),
/// whether a zombie came apart (or the spider died), the thing's fastest (m/s, any part), a
/// zombie's pelvis lowest (m), the spider's legs lost, and a beam car's pushes Jolt refused at
/// their point and what of them was lost (N·s).
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Hit {
    pub met: f32,
    pub after: f32,
    pub apart: bool,
    pub fastest: f32,
    pub lowest: f32,
    pub legs: u32,
    pub refused: u32,
    pub lost: f32,
}

/// Holds `kmh` with the gas (a measurement's cruise).
fn gas(kmh_now: f32, kmh: f32) -> f32 {
    ((kmh - kmh_now) / 3.6 * 0.5).clamp(0.0, 1.0)
}

/// `model` driven at `kmh` into a `what` ("zombie", "crate", "spider") standing in its path.
pub(super) fn hit(model: &'static str, kmh: f32, what: &str) -> Hit {
    let mut r = Rig::new(model);
    r.up_to(kmh, 60.0);
    let (at, heading, _) = r.pose();
    let fwd = Vec3::new(heading.sin(), 0.0, heading.cos());
    let ahead = (kmh / 3.6 * 1.2).max(12.0);
    let spot = at.with_y(0.0) + fwd * ahead;
    let mut parts: Vec<BodyId> = Vec::new();
    match what {
        "zombie" => {
            r.g.spawn_zombie(spot, heading + std::f32::consts::PI)
                .expect("a zombie");
            parts = r.g.zombies.last().expect("it").body.parts.clone();
        }
        "crate" => {
            let b =
                r.g.world
                    .create_body(
                        &Shape::new_box(oxijolt::Vec3::new(0.5, 0.5, 0.5)).unwrap(),
                        &BodySettings::new_dynamic()
                            .position(v3(spot + Vec3::Y * 0.5))
                            .mass(30.0)
                            .friction(0.8)
                            .motion_quality(MotionQuality::LinearCast),
                    )
                    .unwrap();
            parts.push(b);
        }
        _ => {
            r.g.spawn_spider(spot, heading + std::f32::consts::FRAC_PI_2)
                .expect("a spider");
            let s = &r.g.spiders.last().expect("it").spider;
            parts.push(s.torso);
            parts.extend(s.segments.iter().copied());
        }
    }
    let speed_of = |g: &Game, b: BodyId| {
        g.world
            .body(b)
            .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length())
    };
    let mut h = Hit {
        lowest: f32::MAX,
        ..Default::default()
    };
    let mut met_at = None;
    r.g.events.clear();
    for i in 0..(8.0 / DT) as u32 {
        let k = r.forward() * 3.6;
        // (a zombie walks at you; met is what the car sets moving faster than that)
        let fastest = parts
            .iter()
            .map(|&b| speed_of(&r.g, b))
            .fold(0.0f32, f32::max);
        if met_at.is_none() && fastest > 3.0 {
            met_at = Some(i);
        }
        if met_at.is_none() {
            h.met = k;
        }
        if met_at.is_some_and(|m| i == m + 30) {
            h.after = k;
        }
        h.fastest = h.fastest.max(fastest);
        if what == "zombie" {
            if let Some(z) = r.g.zombies.iter().find(|z| z.body.parts == parts) {
                h.apart |= z.gibbed;
                if let Some((p, _)) = pose(&r.g.world, z.body.parts[h::PELVIS]) {
                    h.lowest = h.lowest.min(p.y);
                }
            } else {
                h.apart = true;
            }
        }
        if met_at.is_some_and(|m| i > m + 150) {
            break;
        }
        r.step(gas(k, kmh), 0.0);
    }
    h.apart |= r.g.events.iter().any(|e| e["k"] == "gib");
    if what == "spider" {
        let s = r.g.spiders.last().expect("it");
        h.apart = s.dead.is_some();
        h.legs = s.legs_lost;
    }
    if let Some(c) = r.beam {
        h.refused = r.g.beams[c].body.refused;
        h.lost = r.g.beams[c].body.lost;
    }
    h
}

/// The table: each car into a standing zombie at 30, 50 and 70 km/h, and into a crate and the
/// spider at 50 (`cargo test -p play --release beam_hits -- --ignored --nocapture`;
/// `GMAT_OLD_BEAMS=1` for the beam cars as before D-71).
#[test]
#[ignore]
fn beam_hits() {
    let mut out = String::new();
    for model in ["sedan", "police", "jeep4", "jeep3"] {
        for (what, speeds) in [
            ("zombie", vec![30.0, 50.0, 70.0]),
            ("crate", vec![50.0]),
            ("spider", vec![50.0, 70.0]),
        ] {
            for kmh in speeds {
                let h = hit(model, kmh, what);
                out += &format!(
                    "HIT {model} into a {what} at {kmh}: met at {:.1} km/h, {:.1} 0.5 s on; {} its fastest {:.1} m/s{}{}{}\n",
                    h.met,
                    h.after,
                    if h.apart {
                        if what == "spider" {
                            "killed;"
                        } else {
                            "apart;"
                        }
                    } else {
                        "whole;"
                    },
                    h.fastest,
                    if what == "zombie" {
                        format!(", its pelvis down to {:.2} m", h.lowest)
                    } else {
                        String::new()
                    },
                    if what == "spider" {
                        format!(", {} legs off", h.legs)
                    } else {
                        String::new()
                    },
                    if model.starts_with("jeep") {
                        format!("; {} pushes refused, {:.0} N·s lost", h.refused, h.lost)
                    } else {
                        String::new()
                    }
                );
            }
        }
    }
    print!("{out}");
}

/// The worst of a beam car over a run (`BeamBody::worst`, D-71): its fastest point against its
/// middle (m/s), the most a whole beam is stretched past its length as made (a share), the
/// farthest a point stands from where it was built in its frame (m), points not finite, beams
/// torn.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Worst {
    pub fastest: f32,
    pub stretch: f32,
    pub farthest: f32,
    pub bad: usize,
    pub torn: u32,
    /// As the page draws it (its `STRETCH_HIDE`): the most triangles left out at once, and
    /// the longest edge of one drawn against its length as built (m over m).
    pub hidden: usize,
    pub drawn: f32,
    /// The longest edge of any of its triangles against its length as built (all drawn, as the
    /// page drew them before D-71).
    pub all: f32,
}

impl Worst {
    fn take(&mut self, b: &gmat::beam::BeamBody) {
        let (a, s, f, n) = b.worst();
        self.fastest = self.fastest.max(a);
        self.stretch = self.stretch.max(s);
        self.farthest = self.farthest.max(f);
        self.bad = self.bad.max(n);
        self.torn = b.broken;
        let now = b.local_points();
        let mut hidden = 0;
        for f in &b.faces {
            let edge =
                |p: &[Vec3], i: usize, j: usize| p[f.n[i] as usize].distance(p[f.n[j] as usize]);
            let over = |i: usize, j: usize| edge(&now, i, j) > 2.5 * edge(&b.shape, i, j) + 0.05;
            for (i, j) in [(0, 1), (1, 2), (2, 0)] {
                let was = edge(&b.shape, i, j);
                if was > 0.01 {
                    self.all = self.all.max(edge(&now, i, j) / was);
                }
            }
            if over(0, 1) || over(1, 2) || over(2, 0) {
                hidden += 1;
                continue;
            }
            for (i, j) in [(0, 1), (1, 2), (2, 0)] {
                let was = edge(&b.shape, i, j);
                if was > 0.01 {
                    self.drawn = self.drawn.max(edge(&now, i, j) / was);
                }
            }
        }
        self.hidden = self.hidden.max(hidden);
    }

    pub fn line(&self) -> String {
        format!(
            "fastest point {:.1} m/s against its middle, a whole beam stretched {:.0}% at most, a point {:.2} m from where it was built, {} not finite, {} torn; an edge {:.1} times its length at most; drawn now: {} of its triangles left out at most, the longest edge drawn {:.1} times its length",
            self.fastest,
            self.stretch * 100.0,
            self.farthest,
            self.bad,
            self.torn,
            self.all,
            self.hidden,
            self.drawn
        )
    }
}

/// A Jolt car of `model` parked at `at`, facing `heading` (degrees), its brake on.
fn park(g: &mut Game, model: &'static str, at: Vec3, heading: f32) -> usize {
    let slot = g
        .vehs
        .iter()
        .position(|v| v.model == model && v.driver.is_none())
        .expect("one");
    let group = g.vehs[slot].group;
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
    tune(&mut file);
    g.despawn_vehicle(slot);
    g.spawn_vehicle(model, file, group, at, heading, false, None)
        .unwrap()
}

/// Runs `secs` of `r`'s beam car, W held or not, taking the worst.
fn watch(r: &mut Rig, secs: f32, gas: f32, w: &mut Worst) {
    let c = r.beam.expect("a beam car");
    for _ in 0..(secs / DT) as u32 {
        r.step(gas, 0.0);
        w.take(&r.g.beams[c].body);
    }
}

/// The ways a hard knock might blow a beam car up (D-71: the owner's v4 "turned nearly inside
/// out, and vertexes came outside of the car stretching across everywhere"): into a parked
/// dually and cyber truck square on, dropped from height flat and nose first, rolled sliding
/// sideways, yanked by the wand's hold at its full force, flung, its beams cut and driven,
/// plowed by the dually (`cargo test -p play --release beam_blowups -- --ignored --nocapture`).
#[test]
#[ignore]
fn beam_blowups() {
    let model: &'static str = match std::env::var("FISHTAIL_MODEL").as_deref() {
        Ok("jeep3") => "jeep3",
        _ => "jeep4",
    };
    let mut out = String::new();
    // into a parked truck, square on
    for (truck, kmh) in [
        ("dually", 60.0),
        ("dually", 90.0),
        ("dually", 120.0),
        ("cyber", 60.0),
        ("cyber", 90.0),
        ("cyber", 120.0),
    ] {
        let mut r = Rig::new(model);
        r.up_to(kmh, 60.0);
        let (at, heading, _) = r.pose();
        let fwd = Vec3::new(heading.sin(), 0.0, heading.cos());
        park(
            &mut r.g,
            truck,
            at.with_y(0.0) + fwd * (kmh / 3.6 * 1.0).max(14.0),
            heading.to_degrees(),
        );
        let mut w = Worst::default();
        watch(&mut r, 4.0, 1.0, &mut w);
        out += &format!(
            "BLOW {model} into a parked {truck}'s tail at {kmh} km/h: {}\n",
            w.line()
        );
    }
    // dropped: flat from 10 and 20 m, nose first and on its roof from 10 m
    for (how, height) in [
        ("flat", 10.0f32),
        ("flat", 20.0),
        ("nose first", 10.0),
        ("on its roof", 10.0),
    ] {
        let mut r = Rig::new(model);
        let c = r.beam.unwrap();
        let b = &mut r.g.beams[c].body;
        let mid = b.centre();
        let turn = match how {
            "nose first" => Quat::from_rotation_x(60f32.to_radians()),
            "on its roof" => Quat::from_rotation_z(std::f32::consts::PI),
            _ => Quat::IDENTITY,
        };
        for n in &mut b.nodes {
            n.x = mid + Vec3::Y * height + turn * (n.x - mid);
            n.v = Vec3::ZERO;
        }
        let mut w = Worst::default();
        watch(&mut r, 5.0, 0.0, &mut w);
        out += &format!("BLOW {model} dropped {how} from {height} m: {}\n", w.line());
    }
    // rolled: sent sideways at speed on flat ground
    for kmh in [60.0f32, 90.0, 120.0] {
        let mut r = Rig::new(model);
        let c = r.beam.unwrap();
        let b = &mut r.g.beams[c].body;
        let (_, rot) = b.frame();
        let side = rot * Vec3::X;
        for n in &mut b.nodes {
            n.v = side * kmh / 3.6;
        }
        let mut w = Worst::default();
        watch(&mut r, 6.0, 0.0, &mut w);
        out += &format!("BLOW {model} sent sideways at {kmh} km/h: {}\n", w.line());
    }
    // the wand's hold at its full force, by its nose, its roof bar, a rear wheel, pulled up
    // and away for 3 s; then a full fling
    for (part, dir) in [
        ("bf1lo", Vec3::new(0.0, 1.0, 1.0)),
        ("ttl3", Vec3::new(1.0, 1.0, 0.0)),
        ("horl", Vec3::new(0.0, 1.0, -1.0)),
    ] {
        let mut r = Rig::new(model);
        let c = r.beam.unwrap();
        let Some(&i) = r.g.beams[c].body.names.get(part) else {
            out += &format!("BLOW {model}: no point {part}\n");
            continue;
        };
        let at = r.g.beams[c].body.nodes[i as usize].x;
        let grip = r.g.beams[c].body.grip(at, GRIP_REACH).expect("a grip");
        let mut w = Worst::default();
        for _ in 0..(3.0 / DT) as u32 {
            r.g.beams[c].body.pull(&grip, dir.normalize() * BEAM_FORCE);
            r.step(0.0, 0.0);
            w.take(&r.g.beams[c].body);
        }
        r.g.beams[c]
            .body
            .push_all(dir.normalize() * FLING_MOST * 2.0);
        watch(&mut r, 4.0, 0.0, &mut w);
        out += &format!(
            "BLOW {model} held by {part} at the wand's full force 3 s, then flung: {}\n",
            w.line()
        );
    }
    // its beams cut (the sword's, every fifth of them), then driven hard and turned
    {
        let mut r = Rig::new(model);
        let c = r.beam.unwrap();
        for (k, b) in r.g.beams[c].body.beams.iter_mut().enumerate() {
            if k % 5 == 0 && matches!(b.give, gmat::beam::Give::Metal) {
                b.broken = true;
            }
        }
        let mut w = Worst::default();
        for i in 0..(6.0 / DT) as u32 {
            let s = if (i / 60) % 2 == 0 { 1.0 } else { -1.0 };
            r.step(1.0, s);
            w.take(&r.g.beams[c].body);
        }
        out += &format!(
            "BLOW {model} a fifth of its beams cut, driven 6 s weaving: {}\n",
            w.line()
        );
    }
    // plowed: the dually at 40 and 60 into it parked broadside
    for kmh in [40.0f32, 60.0] {
        let mut r = Rig::new("dually");
        r.up_to(kmh, 60.0);
        let (at, heading, _) = r.pose();
        let fwd = Vec3::new(heading.sin(), 0.0, heading.cos());
        let c =
            r.g.beams
                .iter()
                .position(|b| b.model == model)
                .expect("one");
        let spot = at.with_y(0.0) + fwd * (kmh / 3.6 * 1.0).max(14.0);
        r.g.reset_beam(c, spot, heading + std::f32::consts::FRAC_PI_2);
        let mut w = Worst::default();
        for _ in 0..(5.0 / DT) as u32 {
            r.step(1.0, 0.0);
            w.take(&r.g.beams[c].body);
        }
        out += &format!(
            "BLOW {model} plowed broadside by the dually at {kmh} km/h: {}\n",
            w.line()
        );
    }
    print!("{out}");
}

/// A trace of the plow broadside into a beam car (`FISHTAIL_MODEL`, `BLOW_KMH`, 60): each tick
/// its fastest point against its middle, which, and the beams torn.
#[test]
#[ignore]
fn beam_plow_trace() {
    let model: &'static str = match std::env::var("FISHTAIL_MODEL").as_deref() {
        Ok("jeep3") => "jeep3",
        _ => "jeep4",
    };
    let kmh: f32 = std::env::var("BLOW_KMH")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(60.0);
    let mut r = Rig::new("dually");
    r.up_to(kmh, 60.0);
    let (at, heading, _) = r.pose();
    let fwd = Vec3::new(heading.sin(), 0.0, heading.cos());
    let c =
        r.g.beams
            .iter()
            .position(|b| b.model == model)
            .expect("one");
    let spot = at.with_y(0.0) + fwd * (kmh / 3.6 * 1.0).max(14.0);
    r.g.reset_beam(c, spot, heading + std::f32::consts::FRAC_PI_2);
    let mut torn = 0;
    for t in 0..(5.0 / DT) as u32 {
        r.step(1.0, 0.0);
        let b = &r.g.beams[c].body;
        let m = b.mass();
        let v = b.nodes.iter().map(|n| n.v * n.m).sum::<Vec3>() / m;
        let (i, s) = b
            .nodes
            .iter()
            .enumerate()
            .map(|(i, n)| (i, (n.v - v).length()))
            .fold((0, 0.0f32), |a, x| if x.1 > a.1 { x } else { a });
        let name = b
            .names
            .iter()
            .find(|(_, k)| **k as usize == i)
            .map_or("?".to_string(), |(n, _)| n.clone());
        if s > 15.0 || b.broken != torn {
            let local = b.local_points()[i] - b.shape[i];
            println!(
                "PLOWTRACE t {:.2} fastest {name} {s:.1} m/s (y {:.2}, moved {:+.2} {:+.2} {:+.2} in its frame), torn {}, its middle {:.1} km/h, clamped {} rescued {}",
                t as f32 * DT,
                b.nodes[i].x.y,
                local.x,
                local.y,
                local.z,
                b.broken,
                v.length() * 3.6,
                b.clamped,
                b.rescued
            );
            torn = b.broken;
        }
    }
}

/// D-71: the v4 jeep at 50 km/h takes a zombie apart as the sedan does (it never had: none of a
/// beam car's runs was asked, and Jolt refused most of its pushes on a leg and they were
/// dropped), sends a crate off at about its own speed (it threw one at 77.3 m/s), and nothing
/// it pushed is lost.
#[test]
fn the_v4_jeep_takes_a_zombie_apart() {
    let z = hit("jeep4", 50.0, "zombie");
    let c = hit("jeep4", 50.0, "crate");
    println!("V4 at 50: zombie {z:?}; crate {c:?}");
    assert!(z.apart, "the zombie stood it");
    assert!(c.fastest < 25.0, "the crate went off at {} m/s", c.fastest);
    assert_eq!(z.lost + c.lost, 0.0);
}
