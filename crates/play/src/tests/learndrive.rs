//! Learned driving, phase 1 (D-201): the road driver as it ships (`autodrive.rs`, D-143, D-148)
//! measured on the lab's random road pieces (`lab::roadgen`), the baseline a learned driver is to
//! beat. Each piece is laid far from the town (its ground a height field, its kerbs 15 cm boxes,
//! its parked cars real sedans with their hand brakes on, what blocks the road static boxes or
//! cars), its graph given to the driver as its `Roads`, and a fresh vehicle driven through it by
//! the driver its kind has in the game: the whole-town driver of the cybercabs (and the roadster)
//! for the sedan, the bus and the cab; the trash trucks' own for the trash truck.
//!
//! What a run says: whether it finished (over the finish line; stopped short of the closed road;
//! stopped at its kerb stop), how long it took, its average and top speed, how far its middle
//! strayed from its own lane line (the line it steers for: `Roads::lane` at its `keep`), how
//! often and how long it rode a kerb (its footprint over a kerb's line), and whether it hit a
//! parked car or what blocked the road, rolled, or got nowhere in the time.

use super::*;
use crate::autodrive::{Driver, Goal, Roads};
use glam::Vec2;
use lab::roadgen::{self, Block, Kind, Piece};
use std::time::Instant;

/// The pieces are laid from here, each in a cell of its own `CELL_APART` m wide, six to a row (Jolt
/// takes positions within 5 km of the middle).
const PAD: Vec3 = Vec3::new(1800.0, 0.0, -4000.0);
const CELL_APART: f32 = 450.0;
/// The vehicles measured, as the brief asks: a car, the bus, the cybercab, a heavy truck.
pub(super) const VEHICLES: [&str; 4] = ["sedan", "bus", "cab", "trash"];

/// A piece as laid: its offset, the static bodies made for it, the cars set down on it.
struct Laid {
    at: Vec3,
    bodies: Vec<BodyId>,
    cars: Vec<usize>,
    /// The solid blocks' footprints (middle, heading in degrees, half extents across and along).
    solids: Vec<(Vec3, f32, Vec2)>,
}

fn file(g: &Game, model: &str) -> VehicleFile {
    let mut f = vehicle::load(&g.root.join(vehicle::model_path(model))).expect(model);
    tune(&mut f);
    f
}

fn model_name(m: &str) -> &'static str {
    match m {
        "sedan" => "sedan",
        "bus" => "bus",
        "cab" => "cab",
        "trash" => "trash",
        "tow" => "tow",
        other => panic!("no model {other}"),
    }
}

/// Piece `p` laid at `at` (lifted so its lowest ground is at `at`'s height).
fn lay(g: &mut Game, p: &Piece, at: Vec3) -> Laid {
    let (lo, _) = p.ground.range();
    let at = at - Vec3::Y * lo.min(0.0);
    let mut bodies = Vec::new();
    let o = p.ground.origin;
    let hf = Shape::new_height_field(
        p.ground.n as u32,
        &p.ground.heights,
        &oxijolt::HeightFieldSettings::default()
            .offset(oxijolt::Vec3::new(o.x, 0.0, o.y))
            .scale(oxijolt::Vec3::new(roadgen::CELL, 1.0, roadgen::CELL))
            .bits_per_sample(12),
    )
    .expect("the ground");
    bodies.push(
        g.world
            .create_body(
                &hf,
                &BodySettings::new_static()
                    .position(RVec3::new(at.x, at.y, at.z))
                    .friction(0.9),
            )
            .expect("the ground's body"),
    );
    // the kerbs: a box a stretch (2 m at most) along each line, astride it, sunk 3 cm
    let mut shapes = Vec::new();
    let mut poses = Vec::new();
    for k in &p.kerbs {
        for w in k.windows(2) {
            let d = w[1] - w[0];
            let len = d.length();
            if len < 0.05 {
                continue;
            }
            let half = Vec3::new(
                roadgen::KERB_WIDE / 2.0,
                roadgen::KERB_HIGH / 2.0 + 0.03,
                len / 2.0 + 0.05,
            );
            shapes.push(Shape::new_box(half.into()).expect("a kerb"));
            let rot = Quat::from_rotation_arc(Vec3::Z, d / len);
            poses.push((
                (w[0] + w[1]) / 2.0 + Vec3::Y * (roadgen::KERB_HIGH / 2.0),
                rot,
            ));
        }
    }
    if !shapes.is_empty() {
        let children: Vec<oxijolt::CompoundChild> = shapes
            .iter()
            .zip(&poses)
            .map(|(s, (pos, rot))| oxijolt::CompoundChild {
                shape: s,
                position: (*pos).into(),
                rotation: (*rot).into(),
                user_data: 0,
            })
            .collect();
        bodies.push(
            g.world
                .create_body(
                    &Shape::new_compound(&children).expect("the kerbs"),
                    &BodySettings::new_static()
                        .position(RVec3::new(at.x, at.y, at.z))
                        .friction(0.9),
                )
                .expect("the kerbs' body"),
        );
    }
    let mut cars = Vec::new();
    let mut solids = Vec::new();
    for c in p.parked.iter().chain(&p.blocks) {
        match c.what {
            Block::Car => {
                let f = file(g, "sedan");
                let slot = g.vehs.len();
                let s = g
                    .spawn_vehicle(
                        "sedan",
                        f,
                        slot as u32 + 1,
                        c.at + at,
                        c.heading,
                        false,
                        None,
                    )
                    .expect("a parked car");
                cars.push(s);
            }
            Block::Solid(h) => {
                let rot = Quat::from_rotation_y(c.heading.to_radians());
                let mid = c.at + at + Vec3::Y * h.y;
                bodies.push(
                    g.world
                        .create_body(
                            &Shape::new_box(h.into()).expect("a block"),
                            &BodySettings::new_static()
                                .position(RVec3::new(mid.x, mid.y, mid.z))
                                .rotation(rot.into())
                                .friction(0.9),
                        )
                        .expect("a block's body"),
                );
                solids.push((mid, c.heading, Vec2::new(h.x, h.z)));
            }
        }
    }
    // (the road driver told the piece's ground, as it knows the town's: D-148's 2026-11-21
    // addition reads the road's height from what it was built from)
    g.laid_grounds.push(crate::autodrive::LaidGround {
        origin: Vec2::new(o.x + at.x, o.y + at.z),
        cell: roadgen::CELL,
        n: p.ground.n,
        heights: p.ground.heights.clone(),
        y: at.y,
    });
    Laid {
        at,
        bodies,
        cars,
        solids,
    }
}

fn unlay(g: &mut Game, l: Laid) {
    for s in l.cars.into_iter().rev() {
        g.despawn_vehicle(s);
    }
    for b in l.bodies {
        let _ = g.world.remove_body(b);
    }
    g.laid_grounds.clear();
}

/// The piece's roads for the driver, moved by `at`.
fn roads_of(p: &Piece, at: Vec3) -> Roads {
    let mut r = Roads::default();
    for &n in &p.nodes {
        r.node(n + at);
    }
    for (e, h) in p.edges.iter().zip(&p.half) {
        r.join(e[0], e[1], *h);
    }
    r.patrolled = r.nodes.len();
    r
}

/// Whether a driver's roads are hilly, as the game gives them: the whole town's always
/// (`Roads::whole`, the cabs', the tow trucks', the police's, the roadster's), the trash trucks'
/// never (`Roads::town`); `LEARNDRIVE_LEVEL_ROADS=1` never, a comparison.
fn hilly_for(model: &str) -> bool {
    model != "trash" && std::env::var("LEARNDRIVE_LEVEL_ROADS").map_or(true, |v| v != "1")
}

/// The driver the game gives `model`, for `goal`.
fn driver_for(g: &Game, model: &str, slot: usize, goal: Goal, seed: u32) -> Driver {
    if model == "trash" {
        Driver::new(goal, crate::trash::CRUISE, crate::trash::KEEP_RIGHT, seed)
    } else {
        let mut d = Driver::whole(
            goal,
            crate::cab::CRUISE,
            crate::cab::TOP,
            crate::cab::KEEP_RIGHT,
            crate::cab::CORNER,
            seed,
        );
        // (its rear axle follows the line: it ends that far short of a stop, as the cab's 1.1)
        let w = &g.vehs[slot].file.wheels;
        let rear = (w.wheelbase.max(0.5) / 2.0 - w.offset).abs();
        d.stop_short = (rear - 0.3).max(0.0);
        d.kerb_in = 1.3;
        d
    }
}

/// A rectangle along the ground: its middle, its forward and right ways, half sizes.
#[derive(Clone, Copy)]
struct Rect {
    c: Vec2,
    f: Vec2,
    r: Vec2,
    h: Vec2,
}

impl Rect {
    fn corners(&self) -> [Vec2; 4] {
        let (f, r) = (self.f * self.h.y, self.r * self.h.x);
        [
            self.c + f + r,
            self.c + f - r,
            self.c - f - r,
            self.c - f + r,
        ]
    }

    /// Whether two rectangles overlap (separating axes).
    fn meets(&self, o: &Rect) -> bool {
        let (a, b) = (self.corners(), o.corners());
        for ax in [self.f, self.r, o.f, o.r] {
            let pa = a.iter().map(|p| p.dot(ax));
            let pb = b.iter().map(|p| p.dot(ax));
            let (a0, a1) = pa.fold((f32::INFINITY, f32::NEG_INFINITY), |(l, h), v| {
                (l.min(v), h.max(v))
            });
            let (b0, b1) = pb.fold((f32::INFINITY, f32::NEG_INFINITY), |(l, h), v| {
                (l.min(v), h.max(v))
            });
            if a1 < b0 || b1 < a0 {
                return false;
            }
        }
        true
    }

    /// How far apart two rectangles are (m), 0 when they meet: the nearest corner of either to
    /// the other's sides.
    fn gap(&self, o: &Rect) -> f32 {
        if self.meets(o) {
            return 0.0;
        }
        let (a, b) = (self.corners(), o.corners());
        let to_seg = |p: Vec2, s: Vec2, e: Vec2| {
            let se = e - s;
            let t = ((p - s).dot(se) / se.length_squared().max(1e-9)).clamp(0.0, 1.0);
            (s + se * t).distance(p)
        };
        let mut m = f32::INFINITY;
        for k in 0..4 {
            for p in a {
                m = m.min(to_seg(p, b[k], b[(k + 1) % 4]));
            }
            for p in b {
                m = m.min(to_seg(p, a[k], a[(k + 1) % 4]));
            }
        }
        m
    }
}

fn xz(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}

/// Vehicle `slot`'s footprint now, `grow` m larger all round.
fn footprint(g: &Game, slot: usize, grow: f32) -> Option<Rect> {
    let (pos, rot) = pose(&g.world, g.vehs[slot].built.chassis)?;
    let (lo, hi) = g.vehs[slot].bounds;
    let f3 = (rot * Vec3::Z).with_y(0.0).normalize_or_zero();
    let f = xz(f3);
    let r = xz(roadgen::right_of(f3));
    let mid = pos + rot * Vec3::new((lo.x + hi.x) / 2.0, 0.0, (lo.z + hi.z) / 2.0);
    Some(Rect {
        c: xz(mid),
        f,
        r,
        h: Vec2::new((hi.x - lo.x) / 2.0 + grow, (hi.z - lo.z) / 2.0 + grow),
    })
}

fn seg_cross(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
    let o = |p: Vec2, q: Vec2, r: Vec2| (q - p).perp_dot(r - p);
    let (d1, d2, d3, d4) = (o(c, d, a), o(c, d, b), o(a, b, c), o(a, b, d));
    (d1 > 0.0) != (d2 > 0.0) && (d3 > 0.0) != (d4 > 0.0)
}

/// What one run measured.
#[derive(Clone, Debug, Default)]
pub(super) struct Run {
    pub(super) piece: String,
    pub(super) kind: &'static str,
    pub(super) vehicle: String,
    pub(super) outcome: &'static str,
    pub(super) secs: f32,
    pub(super) mph: f32,
    pub(super) top_mph: f32,
    pub(super) lane_rms: f32,
    pub(super) lane_max: f32,
    pub(super) kerb_hits: u32,
    pub(super) kerb_secs: f32,
    pub(super) hit: bool,
    /// A stop's gap to the block (m), a kerb stop's miss along and across (m).
    pub(super) gap: f32,
    pub(super) miss: Vec2,
    /// The nearest it came to a parked car (m, its footprint to theirs), when the piece has any.
    pub(super) car_gap: Option<f32>,
    pub(super) half: Vec2,
    pub(super) frames: Vec<[f32; 5]>,
}

impl Run {
    pub(super) fn json(&self) -> serde_json::Value {
        let r = |v: f32| (v * 100.0).round() / 100.0;
        json!({
            "piece": self.piece, "vehicle": self.vehicle, "half": [r(self.half.x), r(self.half.y)],
            "result": {"outcome": self.outcome, "secs": r(self.secs), "mph": r(self.mph),
                       "top_mph": r(self.top_mph), "lane_rms": r(self.lane_rms),
                       "lane_max": r(self.lane_max), "kerb_hits": self.kerb_hits,
                       "kerb_secs": r(self.kerb_secs), "hit": self.hit, "gap": r(self.gap),
                       "miss": [r(self.miss.x), r(self.miss.y)],
                       "car_gap": self.car_gap.map(r)},
            "frames": self.frames.iter().map(|f| f.map(r)).collect::<Vec<_>>(),
        })
    }
}

/// `model` driven through piece `p` (laid at cell `cell`) by its game driver.
pub(super) fn drive_piece(g: &mut Game, p: &Piece, cell: usize, model: &str) -> Run {
    let at0 = PAD + Vec3::new((cell % 6) as f32, 0.0, (cell / 6) as f32) * CELL_APART;
    let laid = lay(g, p, at0);
    let at = laid.at;
    let mut roads = roads_of(p, at);
    roads.hilly = hilly_for(model);
    // the vehicle at the start, its nose turned off the road's way for a slide
    let f = file(g, model);
    let slot = g.vehs.len();
    let heading = p.heading + p.start_yaw;
    let slot = g
        .spawn_vehicle(
            model_name(model),
            f,
            slot as u32 + 1,
            p.start + at,
            heading,
            false,
            None,
        )
        .expect("the vehicle");
    {
        let v = &mut g.vehs[slot];
        v.ign.run = ignition::Run::On;
        v.ign.parked = false;
    }
    g.set_gear(slot, 1);
    for _ in 0..30 {
        g.step();
    }
    if p.start_speed > 0.0 {
        let u = roadgen::way_of(p.heading.to_radians());
        super::crash::launch(g, slot, u * p.start_speed);
    }
    let lane_end = *p.lane(p.keep).last().unwrap() + at;
    // (`LEARNDRIVE_PLANNED=1`: the road driver with the planner, D-201's phase 3: a dead end turned
    // round in, a kerb stop backed into between the cars)
    let planned = std::env::var("LEARNDRIVE_PLANNED").is_ok_and(|v| v == "1");
    // (`LEARNDRIVE_PLANS=1`: the road driver as the game now drives the cabs, D-201's phase 3:
    // planning on, a kerb stop a `Goal::Park`, everything else the goal the baseline gives)
    let plans = std::env::var("LEARNDRIVE_PLANS").is_ok_and(|v| v == "1");
    let goal = match p.kerb_stop {
        Some(k) => {
            let (lo, hi) = g.vehs[slot].bounds;
            let half_w = lo.x.abs().max(hi.x.abs());
            let spot = k.mid + roadgen::right_of(k.way) * (k.half - half_w - 0.35) + at;
            if planned || plans {
                Goal::Park {
                    at: spot,
                    way: k.way,
                }
            } else {
                Goal::Stop {
                    at: spot,
                    way: k.way,
                }
            }
        }
        None if planned && p.kind == Kind::UTurn => Goal::Round {
            then: Box::new(Goal::To(lane_end)),
        },
        None => Goal::To(lane_end),
    };
    let spot = match &goal {
        Goal::Stop { at, .. } | Goal::Park { at, .. } => Some(*at),
        _ => None,
    };
    let mut d = driver_for(g, model, slot, goal, 5 + cell as u32);
    d.plans = plans && model != "trash";
    // its own lane line, and the finish along it
    let lane: Vec<Vec3> = p.lane(d.keep).into_iter().map(|q| q + at).collect();
    let lane = roadgen::densify(&lane, 1.0);
    let total = roadgen::length(&lane);
    let finish_at = roadgen::nearest_on(&lane, p.finish + at).1;
    let kerbs: Vec<(Vec2, Vec2)> = p
        .kerbs
        .iter()
        .flat_map(|k| k.windows(2).map(|w| (xz(w[0] + at), xz(w[1] + at))))
        .collect();
    let cars = laid.cars.clone();
    let car_start: Vec<Vec3> = cars
        .iter()
        .map(|&s| pose(&g.world, g.vehs[s].built.chassis).unwrap().0)
        .collect();
    let solids: Vec<Rect> = laid
        .solids
        .iter()
        .map(|(c, h, half)| {
            let f3 = roadgen::way_of(h.to_radians());
            Rect {
                c: xz(*c),
                f: xz(f3),
                r: xz(roadgen::right_of(f3)),
                h: *half,
            }
        })
        .collect();
    let (lo, hi) = g.vehs[slot].bounds;
    let mut run = Run {
        piece: p.name(),
        kind: p.kind.name(),
        vehicle: model.to_string(),
        half: Vec2::new((hi.x - lo.x) / 2.0, (hi.z - lo.z) / 2.0),
        ..Run::default()
    };
    let limit = total / 2.5 + 25.0;
    let (mut t, mut s_prog, mut dist) = (0.0f32, 0.0f32, 0.0f32);
    let (mut sq, mut n_err) = (0.0f32, 0u32);
    let mut on_kerb = false;
    let mut still = 0.0f32;
    let mut turned = 0.0f32;
    let mut last = pose(&g.world, g.vehs[slot].built.chassis).unwrap().0;
    let mut outcome = "stuck";
    while t < limit {
        let c = g.auto_drive(slot, &mut d, &roads);
        g.auto_command(slot, c);
        g.step();
        t += DT;
        let Some((pos, rot)) = pose(&g.world, g.vehs[slot].built.chassis) else {
            outcome = "gone";
            break;
        };
        let vel = g
            .world
            .body(g.vehs[slot].built.chassis)
            .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
        let speed = vel.with_y(0.0).length();
        dist += (pos - last).with_y(0.0).length();
        last = pos;
        run.top_mph = run.top_mph.max(speed * 2.23694);
        // progress along its lane, looked for near where it was (out and back lie side by side)
        let mut best = (f32::INFINITY, s_prog);
        let mut run_len = 0.0;
        for w in lane.windows(2) {
            let l = (w[1] - w[0]).with_y(0.0).length();
            if run_len + l >= s_prog - 8.0 && run_len <= s_prog + 15.0 {
                let ab = xz(w[1] - w[0]);
                let tt =
                    ((xz(pos) - xz(w[0])).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
                let dd = (xz(w[0]) + ab * tt).distance(xz(pos));
                if dd < best.0 {
                    best = (dd, run_len + tt * l);
                }
            }
            run_len += l;
        }
        s_prog = best.1;
        sq += best.0 * best.0;
        n_err += 1;
        run.lane_max = run.lane_max.max(best.0);
        let tick = g.tick;
        if tick % 6 == 0 {
            run.frames
                .push([t, pos.x - at.x, pos.z - at.z, heading_deg(rot), speed]);
        }
        // kerbs, parked cars, blocks, rolled
        if tick % 3 == 0
            && let Some(fp) = footprint(g, slot, 0.0)
        {
            let cs = fp.corners();
            let touching = kerbs.iter().any(|(a, b)| {
                (a.distance(fp.c) < 20.0 || b.distance(fp.c) < 20.0)
                    && (0..4).any(|k| seg_cross(cs[k], cs[(k + 1) % 4], *a, *b))
            });
            if touching && !on_kerb {
                run.kerb_hits += 1;
            }
            if touching {
                run.kerb_secs += 3.0 * DT;
            }
            on_kerb = touching;
            let grown = footprint(g, slot, 0.03).unwrap();
            if solids.iter().any(|s| s.meets(&grown)) {
                run.hit = true;
            }
            for (k, &s) in cars.iter().enumerate() {
                let moved = pose(&g.world, g.vehs[s].built.chassis)
                    .is_none_or(|q| q.0.distance(car_start[k]) > 0.05);
                if moved || footprint(g, s, 0.0).is_some_and(|o| o.meets(&grown)) {
                    run.hit = true;
                }
                if let (Some(o), Some(me)) = (footprint(g, s, 0.0), footprint(g, slot, 0.0)) {
                    let gap = o.gap(&me);
                    run.car_gap = Some(run.car_gap.map_or(gap, |m: f32| m.min(gap)));
                }
            }
        }
        if (rot * Vec3::Y).y < 0.5 {
            outcome = "rolled";
            break;
        }
        if run.hit {
            outcome = "hit";
            break;
        }
        still = if speed < 0.3 { still + DT } else { 0.0 };
        match p.kind {
            Kind::Stop => {
                if still > 3.0 {
                    let b = solids[0];
                    let fp = footprint(g, slot, 0.0).unwrap();
                    run.gap = fp
                        .corners()
                        .iter()
                        .map(|q| ((q - b.c).dot(b.f).abs() - b.h.y).max(0.0))
                        .fold(f32::INFINITY, f32::min);
                    outcome = "stopped";
                    break;
                }
            }
            Kind::Kerb => {
                let parked_goal = matches!(d.goal, Goal::Park { .. });
                if (d.arrived || (d.left < 0.6 && !parked_goal)) && still > 1.0 {
                    let k = p.kerb_stop.unwrap();
                    let off = xz(pos - spot.unwrap());
                    run.miss = Vec2::new(off.dot(xz(k.way)), off.dot(xz(roadgen::right_of(k.way))));
                    if std::env::var_os("LEARNDRIVE_TRACE").is_some() {
                        println!(
                            "kerb stop: at {pos:?} spot {:?} way {:?} arrived {} left {:.2}",
                            spot.unwrap(),
                            k.way,
                            d.arrived,
                            d.left
                        );
                    }
                    outcome = if run.miss.x.abs() < 1.5 && run.miss.y.abs() < 0.6 {
                        "parked"
                    } else {
                        "parked off"
                    };
                    break;
                }
            }
            Kind::UTurn => {
                // (facing back within 20 degrees in the lane back, within 1.5 m of it, going on
                // along it at 1.5 m/s or more for a second, as the gym judges a turn round)
                let back: Vec<Vec3> = {
                    let full: Vec<Vec3> = p.lane(d.keep).into_iter().map(|q| q + at).collect();
                    full[full.len().saturating_sub(3)..].to_vec()
                };
                let (dist, s_back, _) = roadgen::nearest_on(&back, pos);
                let (_, u) = roadgen::along(&back, s_back);
                let f = (rot * Vec3::Z).with_y(0.0).normalize_or_zero();
                if f.dot(u) > 0.94 && dist < 1.5 && vel.dot(u) > 1.5 {
                    turned += DT;
                } else {
                    turned = 0.0;
                }
                if turned >= 1.0 {
                    outcome = "done";
                    break;
                }
            }
            _ => {
                if s_prog >= finish_at && best.0 < 3.0 {
                    outcome = "done";
                    break;
                }
            }
        }
    }
    // (turning round counts only clean, D-201's third run: a kerb touched, the turn is not one)
    if p.kind == Kind::UTurn && outcome == "done" && run.kerb_hits > 0 {
        outcome = "kerbed";
    }
    run.outcome = outcome;
    run.secs = t;
    run.mph = dist / t.max(1e-3) * 2.23694;
    run.lane_rms = (sq / n_err.max(1) as f32).sqrt();
    g.despawn_vehicle(slot);
    unlay(g, laid);
    run
}

fn heading_deg(rot: Quat) -> f32 {
    let f = rot * Vec3::Z;
    f.x.atan2(f.z).to_degrees()
}

/// The far floor's game: one player at the town's start (far away), the horde, the spiders and
/// every self-driving vehicle the town makes away; stepped once.
pub(super) fn far() -> Game {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    crate::tests::smart::clear(&mut g);
    g.step();
    g
}

/// The pieces the baseline measures (`LEARNDRIVE_PER`, 5 of each kind unless said; seeds from 1).
pub(super) fn pieces() -> Vec<Piece> {
    let per = std::env::var("LEARNDRIVE_PER")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(5);
    let kinds: Vec<Kind> = match std::env::var("LEARNDRIVE_KINDS") {
        Ok(k) => k.split(',').filter_map(Kind::parse).collect(),
        Err(_) => Kind::ALL.to_vec(),
    };
    roadgen::set(&kinds, per, 1)
}

fn baseline_for(model: &str) {
    let pieces = pieces();
    let mut runs = Vec::new();
    let (mut ticks, mut wall) = (0u64, 0.0f32);
    // (`LEARNDRIVE_PIECES=a,b`: only those, each in its own cell as in the whole set)
    let only = std::env::var("LEARNDRIVE_PIECES").unwrap_or_default();
    for (i, p) in pieces.iter().enumerate() {
        if !only.is_empty() && !only.split(',').any(|n| n == p.name()) {
            continue;
        }
        // (a fresh game a piece: a vehicle despawned leaves its slot behind, its bodies' ids free
        // for whatever is made next, and the next piece's driver met them)
        let mut g = far();
        let (t0, tick0) = (Instant::now(), g.tick);
        let r = drive_piece(&mut g, p, i, model);
        ticks += g.tick - tick0;
        wall += t0.elapsed().as_secs_f32();
        println!(
            "LEARNDRIVE {model} {}: {} in {:.1} s, {:.1} mph (top {:.1}), lane {:.2} m rms {:.2} max, kerb {} ({:.1} s), gap {:.2}, miss {:.2},{:.2}, cars {}",
            r.piece,
            r.outcome,
            r.secs,
            r.mph,
            r.top_mph,
            r.lane_rms,
            r.lane_max,
            r.kerb_hits,
            r.kerb_secs,
            r.gap,
            r.miss.x,
            r.miss.y,
            r.car_gap
                .map_or("-".to_string(), |g| format!("{g:.2} m away"))
        );
        runs.push(r);
    }
    println!(
        "LEARNDRIVE {model} steps: {ticks} in {wall:.1} s, {:.2} ms a step in the town's game",
        wall * 1000.0 / ticks.max(1) as f32
    );
    let out = std::env::var("LEARNDRIVE_OUT").unwrap_or_else(|_| {
        repo_root()
            .join("train/runs/learndrive")
            .to_string_lossy()
            .into_owned()
    });
    let _ = std::fs::create_dir_all(&out);
    let data = json!({
        "pieces": pieces.iter().map(|p| p.to_json(Vec3::ZERO)).collect::<Vec<_>>(),
        "runs": runs.iter().map(|r| r.json()).collect::<Vec<_>>(),
        "ms_a_step": wall * 1000.0 / ticks.max(1) as f32,
    });
    std::fs::write(format!("{out}/baseline-{model}.json"), data.to_string()).unwrap();
}

/// The learned driver (D-201, phase 2) on the baseline's pieces: `LEARNDRIVE_POLICY` (a GMPL file
/// from `ppo.py --task drive`) driving `model` through each from rest in a bare game (the gym's own
/// episode, its mean action, no noise), measured as the baseline measures, written as
/// `learned-{model}.json` beside it for `summary.py` and `sheet.py`. Its lane error is from the
/// lane's own middle (the piece's keep), where the baseline's was from the road driver's line.
fn learned_for(model: &'static str) {
    let path = std::env::var("LEARNDRIVE_POLICY").expect("LEARNDRIVE_POLICY=file.gmpl");
    // (`pursuit`: no policy, the few lines a residual policy corrects, `gym::base_action`, alone)
    let policy = if path == "pursuit" {
        lab::policy::Policy {
            obs_len: crate::gym::OBS_LEN,
            act_len: crate::gym::ACT_LEN,
            repeat: 6,
            mode: lab::policy::Mode::Residual,
            layers: vec![lab::policy::Layer {
                rows: crate::gym::ACT_LEN,
                cols: crate::gym::OBS_LEN,
                w: vec![0.0; crate::gym::ACT_LEN * crate::gym::OBS_LEN],
                b: vec![0.0; crate::gym::ACT_LEN],
            }],
            ..Default::default()
        }
    } else {
        lab::policy::Policy::load(std::path::Path::new(&path)).expect("the policy")
    };
    let files = crate::gym::Files::read();
    let pieces = pieces();
    let only = std::env::var("LEARNDRIVE_PIECES").unwrap_or_default();
    let mut runs = Vec::new();
    for p in &pieces {
        if !only.is_empty() && !only.split(',').any(|n| n == p.name()) {
            continue;
        }
        let e = crate::gym::evaluate(p.clone(), model, &files, &policy);
        let t = &e.tally;
        let end = e.end.unwrap_or(crate::gym::End::Time);
        let (lo, hi) = e.g.vehs[e.slot].bounds;
        let r = Run {
            piece: p.name(),
            kind: p.kind.name(),
            vehicle: model.to_string(),
            outcome: end.name(p.kind),
            secs: t.secs,
            mph: t.dist / t.secs.max(1e-3) * 2.23694,
            top_mph: t.top * 2.23694,
            lane_rms: (t.sq / t.n.max(1) as f32).sqrt(),
            lane_max: t.lane_max,
            kerb_hits: t.kerb_hits,
            kerb_secs: t.kerb_secs,
            hit: end == crate::gym::End::Hit,
            gap: t.gap,
            miss: t.miss,
            car_gap: None,
            half: Vec2::new((hi.x - lo.x) / 2.0, (hi.z - lo.z) / 2.0),
            frames: t.frames.clone(),
        };
        println!(
            "LEARNED {model} {}: {} in {:.1} s, {:.1} mph (top {:.1}), lane {:.2} m rms {:.2} max, kerb {} ({:.1} s), gap {:.2}, miss {:.2},{:.2}",
            r.piece,
            r.outcome,
            r.secs,
            r.mph,
            r.top_mph,
            r.lane_rms,
            r.lane_max,
            r.kerb_hits,
            r.kerb_secs,
            r.gap,
            r.miss.x,
            r.miss.y
        );
        runs.push(r);
    }
    let out = std::env::var("LEARNDRIVE_OUT").unwrap_or_else(|_| {
        repo_root()
            .join("train/runs/learndrive")
            .to_string_lossy()
            .into_owned()
    });
    let _ = std::fs::create_dir_all(&out);
    let data = json!({
        "pieces": pieces.iter().map(|p| p.to_json(Vec3::ZERO)).collect::<Vec<_>>(),
        "runs": runs.iter().map(|r| r.json()).collect::<Vec<_>>(),
        "policy": path,
    });
    std::fs::write(format!("{out}/learned-{model}.json"), data.to_string()).unwrap();
}

#[test]
#[ignore = "a measure: LEARNDRIVE_POLICY=file cargo test -p play --release learndrive_learned -- --ignored --nocapture"]
fn learndrive_learned_sedan() {
    learned_for("sedan");
}

#[test]
#[ignore = "a measure: LEARNDRIVE_POLICY=file cargo test -p play --release learndrive_learned -- --ignored --nocapture"]
fn learndrive_learned_cab() {
    learned_for("cab");
}

#[test]
#[ignore = "a measure: cargo test -p play --release learndrive_baseline -- --ignored --nocapture"]
fn learndrive_baseline_sedan() {
    baseline_for("sedan");
}

#[test]
#[ignore = "a measure: cargo test -p play --release learndrive_baseline -- --ignored --nocapture"]
fn learndrive_baseline_bus() {
    baseline_for("bus");
}

#[test]
#[ignore = "a measure: cargo test -p play --release learndrive_baseline -- --ignored --nocapture"]
fn learndrive_baseline_cab() {
    baseline_for("cab");
}

#[test]
#[ignore = "a measure: cargo test -p play --release learndrive_baseline -- --ignored --nocapture"]
fn learndrive_baseline_trash() {
    baseline_for("trash");
}

/// What a training environment's step would cost without the town: a world of its own (Jolt's
/// vehicle world, one worker), a piece's ground, one vehicle on fixed controls, 60 s; for the
/// sedan, the bus and the trash truck (ms a step, single-threaded).
#[test]
#[ignore = "a measure: cargo test -p play --release learndrive_light_bench -- --ignored --nocapture"]
fn learndrive_light_bench() {
    let p = Piece::random(Kind::Lane, 3);
    for model in ["sedan", "bus", "trash"] {
        let mut world = vehicle::new_world(1).unwrap();
        let o = p.ground.origin;
        let hf = Shape::new_height_field(
            p.ground.n as u32,
            &p.ground.heights,
            &oxijolt::HeightFieldSettings::default()
                .offset(oxijolt::Vec3::new(o.x, 0.0, o.y))
                .scale(oxijolt::Vec3::new(roadgen::CELL, 1.0, roadgen::CELL)),
        )
        .unwrap();
        world
            .create_body(&hf, &BodySettings::new_static().friction(0.9))
            .unwrap();
        let mut f = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
        tune(&mut f);
        let mut rec = lab::replay::Recorder::new(DT, 0.002);
        let mut v = vehicle::spawn(
            &mut world,
            &mut rec,
            &f,
            1,
            p.start + Vec3::Y * 0.3,
            p.heading,
            false,
        )
        .unwrap();
        let input = oxijolt::DriverInput {
            forward: 0.4,
            right: 0.15,
            brake: 0.0,
            hand_brake: 0.0,
        };
        v.set_input(&mut world, input);
        let n = 3600;
        let t0 = Instant::now();
        for _ in 0..n {
            v.ride(&mut world);
            v.tend_motors(&mut world);
            world.step(DT).unwrap();
        }
        let ms = t0.elapsed().as_secs_f32() * 1000.0 / n as f32;
        println!(
            "LEARNDRIVE light {model}: {ms:.3} ms a step, {:.0} steps a second on one core",
            1000.0 / ms
        );
    }
}

/// The sedan through a bend and a turn of 76 degrees on the pieces, as a check that the measure
/// runs: both finished. (Not turn 2, of 113 degrees: there the sedan rides up the inside kerb and
/// stays on it in some cells and not in others, D-201.)
#[test]
fn the_road_driver_takes_a_random_bend_and_turn() {
    for (i, p) in [Piece::random(Kind::Lane, 2), Piece::random(Kind::Turn, 4)]
        .iter()
        .enumerate()
    {
        let mut g = far();
        let r = drive_piece(&mut g, p, i, "sedan");
        println!(
            "LEARNDRIVE check {}: {} in {:.1} s, lane {:.2} m rms {:.2} max, kerb {}",
            r.piece, r.outcome, r.secs, r.lane_rms, r.lane_max, r.kerb_hits
        );
        assert_eq!(r.outcome, "done", "{}", r.piece);
    }
}

/// A cab's shape as the planner sees it (its wheelbase, lock and box from the rear axle), for the
/// planner's own tests without a game.
fn cab_shape() -> crate::manoeuvre::Shape {
    let (base, lock) = (2.7f32, 35f32.to_radians());
    crate::manoeuvre::Shape {
        base,
        lock,
        most_curv: (lock * 0.88).tan() / base,
        lo: Vec2::new(-0.95, -0.9),
        hi: Vec2::new(0.95, 3.8),
    }
}

/// Its footprint at pose `q` as a `Rect`.
fn shape_rect(shape: &crate::manoeuvre::Shape, q: crate::manoeuvre::Pose) -> Rect {
    let c = shape.corners(q);
    let (f, r) = (c[0] - c[3], c[1] - c[0]);
    Rect {
        c: (c[0] + c[1] + c[2] + c[3]) / 4.0,
        f: f.normalize(),
        r: r.normalize(),
        h: Vec2::new(r.length() / 2.0, f.length() / 2.0),
    }
}

#[test]
fn a_turn_round_keeps_off_a_car_standing_in_its_sweep() {
    // (a 10 m street along +Z, the cab in its right lane; a car parked at the far kerb where
    // the first sweep on full left lock would take its nose)
    use crate::manoeuvre::{Pose, Road, advance, turn_round};
    let shape = cab_shape();
    let road = Road {
        mid: Vec2::ZERO,
        u: Vec2::new(0.0, 1.0),
        half: 5.0,
    };
    let q = Pose {
        p: Vec2::new(-2.5, 0.0),
        h: 0.0,
    };
    let back = std::f32::consts::PI;
    let free = turn_round(&shape, &road, q, back, &[]);
    assert!(!free.is_empty());
    // where the first sweep's nose ends: the car stands just beyond it
    let end = advance(q, free[0].curv, free[0].len);
    let nose = shape.corners(end)[0];
    let car = Rect {
        c: nose + Vec2::new(0.6, 0.0),
        f: Vec2::new(0.0, 1.0),
        r: Vec2::new(-1.0, 0.0),
        h: Vec2::new(0.9, 2.2),
    };
    let block = {
        let (f, r) = (car.f * car.h.y, car.r * car.h.x);
        [car.c + f - r, car.c + f + r, car.c - f + r, car.c - f - r]
    };
    let segs = turn_round(&shape, &road, q, back, &[block]);
    assert!(!segs.is_empty(), "it still moves");
    assert!(
        segs[0].len < free[0].len - 0.3,
        "the car cuts its first sweep short: {:.2} m against {:.2} m free",
        segs[0].len,
        free[0].len
    );
    // every pose along the plan clear of the car
    let mut p = q;
    for s in &segs {
        let n = (s.len / 0.05).ceil() as usize;
        for _ in 0..n {
            p = advance(p, s.curv, if s.back { -0.05 } else { 0.05 });
            assert!(
                !shape_rect(&shape, p).meets(&car),
                "it met the car at {p:?}"
            );
        }
    }
}

#[test]
fn a_turn_round_over_goes_on_to_its_goal() {
    // (the cab gives its goal again every tick: that keeps a turn round going; its end goes on)
    let to = Goal::To(Vec3::new(10.0, 0.0, 40.0));
    let mut d = Driver::new(
        Goal::Round {
            then: Box::new(to.clone()),
        },
        crate::cab::CRUISE,
        crate::cab::KEEP_RIGHT,
        1,
    );
    d.rounds = 1;
    d.set(to.clone());
    assert!(matches!(d.goal, Goal::Round { .. }), "set keeps it turning");
    d.end_round();
    assert_eq!(d.goal, to, "over, on to its goal");
    assert_eq!(d.rounds, 1, "its turns round counted on");
}
