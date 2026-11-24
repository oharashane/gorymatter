//! The driving gym (D-201, phase 2): short manoeuvres learned on the real vehicles over the lab's
//! random road pieces (`lab::roadgen`), for the sedan and the cybercab. Each episode is a fresh
//! bare game (no town: an empty city, Jolt on one thread) with one piece laid at its middle, its
//! parked cars real sedans, its blocks static boxes, and the vehicle driven through the game's own
//! controls (`auto_command`, as the road driver drives: `drive_with` on its pedals and wheel) by the
//! policy's three numbers: the wheel, one pedal (gas or brake), and forward or reverse asked at a
//! standstill. Gears up and down go by the revs as the road driver's do.
//!
//! What it sees is local, never a map: its own motion; its target line (the lane through the piece,
//! or for a turn round the lane back the other way) at 12 distances; the kerbs either side at the
//! first 8; the four nearest cars and blocks; a speed for the bend ahead; the manoeuvre; where it
//! is to finish. `play --drive-env` serves N of them to `train/ppo.py --task drive` over the env
//! server's protocol (`crates/lab/src/bin/env.rs`), its replies on fd 3 so the game's own printing
//! on stdout cannot reach the pipe; `play --drive-bench` prints the rate.

use super::*;
use glam::Vec2;
use lab::roadgen::{self, Block, Kind, Piece};
use std::io::{Read, Write};
use std::sync::mpsc::{Receiver, Sender, channel};

/// The observation's width and the action's.
pub(crate) const OBS_LEN: usize = 107;
pub(crate) const ACT_LEN: usize = 3;
/// The env server's task code for driving (`ppo.py`'s `TASKS`).
pub(crate) const TASK: u32 = 10;
/// Where along its target line it looks (m from where it is).
const AHEAD: [f32; 12] = [
    -3.0, 2.0, 5.0, 9.0, 14.0, 20.0, 27.0, 35.0, 45.0, 57.0, 70.0, 85.0,
];
/// The kerbs are found either side of the first this many points, out to this far (m).
const KERB_POINTS: usize = 8;
const KERB_REACH: f32 = 12.0;
const OBSTACLES: usize = 4;
/// Its speed on a straight (m/s, about 25 mph, the cabs' 40 km/h), and the pull across a bend
/// it takes (m/s²): a bend's speed is `sqrt(BEND_PULL * radius)`, never under `SLOWEST`.
pub(crate) const CRUISE: f32 = 11.0;
const BEND_PULL: f32 = 2.5;
const SLOWEST: f32 = 4.0;
/// A turn round's speed (m/s).
const TURN_ROUND: f32 = 4.0;
/// A stop's aim: this far short of the block (m), the gap judged good from `GAP_MIN` to `GAP_MAX`.
const STOP_GAP: f32 = 4.0;
const GAP_MIN: f32 = 0.5;
const GAP_MAX: f32 = 8.0;
/// Standing still nearer than this (m) to the block is a stop; further, it is only standing.
const STOP_NEAR: f32 = 15.0;
/// An environment's game is made afresh every this many episodes.
const FRESH_EVERY: u64 = 20;
/// The models it learns on.
pub(crate) const MODELS: [&str; 2] = ["sedan", "cab"];

/// A rectangle along the ground: its middle, its forward and right ways, half sizes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rect {
    pub(crate) c: Vec2,
    pub(crate) f: Vec2,
    pub(crate) r: Vec2,
    pub(crate) h: Vec2,
}

impl Rect {
    pub(crate) fn corners(&self) -> [Vec2; 4] {
        let (f, r) = (self.f * self.h.y, self.r * self.h.x);
        [
            self.c + f + r,
            self.c + f - r,
            self.c - f - r,
            self.c - f + r,
        ]
    }

    /// Whether two rectangles overlap (separating axes).
    pub(crate) fn meets(&self, o: &Rect) -> bool {
        let (a, b) = (self.corners(), o.corners());
        for ax in [self.f, self.r, o.f, o.r] {
            let span = |pts: &[Vec2; 4]| {
                pts.iter()
                    .fold((f32::INFINITY, f32::NEG_INFINITY), |(l, h), p| {
                        let v = p.dot(ax);
                        (l.min(v), h.max(v))
                    })
            };
            let ((a0, a1), (b0, b1)) = (span(&a), span(&b));
            if a1 < b0 || b1 < a0 {
                return false;
            }
        }
        true
    }
}

pub(crate) fn xz(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}

pub(crate) fn seg_cross(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
    let o = |p: Vec2, q: Vec2, r: Vec2| (q - p).perp_dot(r - p);
    let (d1, d2, d3, d4) = (o(c, d, a), o(c, d, b), o(a, b, c), o(a, b, d));
    (d1 > 0.0) != (d2 > 0.0) && (d3 > 0.0) != (d4 > 0.0)
}

/// Vehicle `slot`'s footprint now, `grow` m larger all round.
pub(crate) fn footprint(g: &Game, slot: usize, grow: f32) -> Option<Rect> {
    let (pos, rot) = pose(&g.world, g.vehs[slot].built.chassis)?;
    let (lo, hi) = g.vehs[slot].bounds;
    let f3 = (rot * Vec3::Z).with_y(0.0).normalize_or_zero();
    let mid = pos + rot * Vec3::new((lo.x + hi.x) / 2.0, 0.0, (lo.z + hi.z) / 2.0);
    Some(Rect {
        c: xz(mid),
        f: xz(f3),
        r: xz(roadgen::right_of(f3)),
        h: Vec2::new((hi.x - lo.x) / 2.0 + grow, (hi.z - lo.z) / 2.0 + grow),
    })
}

/// A piece as laid: its offset, the static bodies made for it, the cars set down on it, its
/// blocks' footprints.
pub(crate) struct Laid {
    pub(crate) at: Vec3,
    pub(crate) bodies: Vec<BodyId>,
    pub(crate) cars: Vec<usize>,
    pub(crate) solids: Vec<Rect>,
}

pub(crate) fn model_name(m: &str) -> &'static str {
    match m {
        "sedan" => "sedan",
        "bus" => "bus",
        "cab" => "cab",
        "trash" => "trash",
        "tow" => "tow",
        other => panic!("no model {other}"),
    }
}

/// Piece `p` laid at `at` (lifted so its lowest ground is at `at`'s height): its ground a height
/// field, its kerbs 15 cm boxes astride their lines, its cars real sedans, its
/// blocks static boxes; its ground handed to the road driver (`laid_grounds`).
/// The vehicle slots an environment's game reuses episode after episode (a despawned vehicle
/// leaves its slot behind, its bodies' ids free for what is made next; every slot is filled again
/// each episode, the cars a piece does not need on the car park, `CAR_PARK`).
#[derive(Default)]
pub(crate) struct Slots {
    pub(crate) vehicle: Option<usize>,
    pub(crate) cars: Vec<usize>,
}

/// Where cars a piece does not need stand (a static pad of their own, far from the piece).
const CAR_PARK: Vec3 = Vec3::new(0.0, 0.0, -700.0);

impl Slots {
    /// The slot to spawn into: `old`'s vehicle taken away first, else a new one.
    fn take(g: &mut Game, old: Option<usize>) -> usize {
        match old {
            Some(s) => {
                g.despawn_vehicle(s);
                s
            }
            None => g.vehs.len(),
        }
    }
}

pub(crate) fn lay(g: &mut Game, p: &Piece, at: Vec3, files: &Files) -> Laid {
    lay_in(g, p, at, files, &mut Slots::default(), true)
}

/// `lay`, its cars spawned into `slots`' (the rest moved to the car park); its ground and kerbs
/// only `with_ground` (the film's game has them as its city's parts, `demo_city`).
pub(crate) fn lay_in(
    g: &mut Game,
    p: &Piece,
    at: Vec3,
    files: &Files,
    slots: &mut Slots,
    with_ground: bool,
) -> Laid {
    let (lo, _) = p.ground.range();
    let at = at - Vec3::Y * lo.min(0.0);
    let mut bodies = Vec::new();
    let o = p.ground.origin;
    if with_ground {
        lay_ground(g, p, at, &mut bodies);
    }
    let mut cars = Vec::new();
    let mut solids = Vec::new();
    for c in p.parked.iter().chain(&p.blocks) {
        match c.what {
            Block::Car => {
                let k = cars.len();
                let slot = Slots::take(g, slots.cars.get(k).copied());
                let s = g
                    .spawn_vehicle(
                        "sedan",
                        files.of("sedan"),
                        slot as u32 + 1,
                        c.at + at,
                        c.heading,
                        false,
                        None,
                    )
                    .expect("a parked car");
                if k >= slots.cars.len() {
                    slots.cars.push(s);
                }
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
                let f3 = roadgen::way_of(c.heading.to_radians());
                solids.push(Rect {
                    c: xz(mid),
                    f: xz(f3),
                    r: xz(roadgen::right_of(f3)),
                    h: Vec2::new(h.x, h.z),
                });
            }
        }
    }
    // (the slots this piece does not need: their cars to the car park, a car's length apart)
    for j in cars.len()..slots.cars.len() {
        let slot = Slots::take(g, Some(slots.cars[j]));
        let spot = CAR_PARK + Vec3::new(-60.0 + 6.0 * j as f32, 0.0, 0.0);
        let _ = g.spawn_vehicle(
            "sedan",
            files.of("sedan"),
            slot as u32 + 1,
            spot,
            0.0,
            false,
            None,
        );
    }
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

pub(crate) fn unlay(g: &mut Game, l: Laid) {
    for s in l.cars.into_iter().rev() {
        g.despawn_vehicle(s);
    }
    for b in l.bodies {
        let _ = g.world.remove_body(b);
    }
    g.laid_grounds.clear();
}

/// A piece's ground (a height field) and kerbs (15 cm boxes astride their lines), static, at `at`.
fn lay_ground(g: &mut Game, p: &Piece, at: Vec3, bodies: &mut Vec<BodyId>) {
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
}

/// Every body of vehicle `slot` set going at `v`.
pub(crate) fn launch(g: &mut Game, slot: usize, v: Vec3) {
    let veh = &g.vehs[slot];
    let bodies: Vec<BodyId> = std::iter::once(veh.built.chassis)
        .chain(veh.built.panels.iter().map(|p| p.body))
        .collect();
    for b in bodies {
        if let Ok(mut b) = g.world.body_mut(b) {
            b.activate();
            let _ = b.set_linear_velocity(v.into());
        }
    }
}

impl Game {
    /// A game with no town: an empty city, nobody in it, Jolt stepping on `workers` threads, stepped
    /// once (the driving gym's, D-201).
    pub(crate) fn bare(seed: u32, workers: u32) -> Game {
        // (the grid's street lines, which the game reads for where things start, and no parts)
        let c = city::City {
            streets: vec![-123.0, -41.0, 41.0, 123.0],
            ..Default::default()
        };
        let mut g = Game::with_city_on(seed, &repo_root(), c, workers).expect("a bare game");
        g.trash.on = false;
        g.cabs.on = false;
        for z in std::mem::take(&mut g.zombies) {
            for &part in &z.body.parts {
                if let Some(o) = g.objs.iter().position(|o| o.alive && o.body == Some(part)) {
                    g.objs[o].alive = false;
                    g.removed.push(o);
                }
            }
            let _ = g.world.remove_ragdoll(z.body.id);
        }
        g.horde = 0;
        for s in &mut g.spiders {
            s.told = Some((Vec3::Z, 0.0));
        }
        let _ = g.world.create_body(
            &Shape::new_box(oxijolt::Vec3::new(80.0, 1.0, 10.0)).expect("the car park"),
            &BodySettings::new_static()
                .position(RVec3::new(CAR_PARK.x, -1.0, CAR_PARK.z))
                .friction(0.9),
        );
        g.step();
        g
    }
}

/// How an episode ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum End {
    /// Finished its piece: over the finish, stopped short, parked, turned round.
    Done,
    Hit,
    Rolled,
    Off,
    /// Turning round, it touched a kerb: the turn is over (D-201's third run: only a clean turn
    /// counts).
    Kerbed,
    Stuck,
    Time,
}

impl End {
    pub(crate) fn name(self, kind: Kind) -> &'static str {
        match (self, kind) {
            (End::Done, Kind::Stop) => "stopped",
            (End::Done, Kind::Kerb) => "parked",
            (End::Done, Kind::UTurn) => "turned",
            (End::Done, _) => "done",
            (End::Hit, _) => "hit",
            (End::Rolled, _) => "rolled",
            (End::Off, _) => "off",
            (End::Kerbed, _) => "kerbed",
            (End::Stuck, _) | (End::Time, _) => "stuck",
        }
    }
}

/// What an episode measured, as the baseline measures (`tests::learndrive`).
#[derive(Clone, Debug, Default)]
pub(crate) struct Tally {
    pub(crate) secs: f32,
    pub(crate) dist: f32,
    pub(crate) top: f32,
    pub(crate) sq: f32,
    pub(crate) n: u32,
    pub(crate) lane_max: f32,
    pub(crate) kerb_hits: u32,
    pub(crate) kerb_secs: f32,
    pub(crate) gap: f32,
    pub(crate) miss: Vec2,
    pub(crate) frames: Vec<[f32; 5]>,
}

/// One episode: its piece laid in its game, its vehicle, its target line and what it has done.
pub(crate) struct Episode {
    pub(crate) g: Game,
    pub(crate) piece: Piece,
    pub(crate) model: &'static str,
    pub(crate) slot: usize,
    pub(crate) laid: Laid,
    /// The target line, a point a metre (world), and the distance along it at each.
    line: Vec<Vec3>,
    cum: Vec<f32>,
    pub(crate) s: f32,
    finish_s: f32,
    kerbs: Vec<(Vec2, Vec2)>,
    car_start: Vec<Vec3>,
    /// A kerb stop's spot and way; a stop's block's distance along the line.
    pub(crate) spot: Option<(Vec3, Vec3)>,
    block_s: Option<f32>,
    pub(crate) t: f32,
    limit: f32,
    still: f32,
    turned: f32,
    last_steer: f32,
    last_align: f32,
    spot_d: f32,
    on_kerb: bool,
    pub(crate) end: Option<End>,
    pub(crate) tally: Tally,
    /// A planned target (`GYM_PLANNED=1`, D-201's phase 3: a turn round's or a kerb stop's plan
    /// from `manoeuvre.rs`): its stretches, each the chassis's middle every 0.25 m and backing or
    /// not, and which one is under way (the line is that stretch's).
    plan: Vec<(bool, Vec<Vec3>)>,
    si: usize,
    /// The road driver with the planner (`GYM_PLANNED=1`, a turn round's or a kerb stop's piece),
    /// and the line the episode falls back to (the lane back, or the lane).
    drv: Option<(crate::autodrive::Driver, crate::autodrive::Roads)>,
    lane_back: Vec<Vec3>,
    last_pos: Vec3,
    pub(crate) repeat: u32,
}

/// Where the models' files are (each spawn reads its file again: a vehicle file is not `Clone`).
pub(crate) struct Files {
    root: std::path::PathBuf,
}

impl Files {
    pub(crate) fn read() -> Files {
        Files { root: repo_root() }
    }

    pub(crate) fn of(&self, model: &str) -> VehicleFile {
        let mut f = vehicle::load(&self.root.join(vehicle::model_path(model))).expect(model);
        tune(&mut f);
        f
    }
}

fn dense(line: &[Vec3]) -> (Vec<Vec3>, Vec<f32>) {
    let pts = roadgen::densify(line, 1.0);
    let mut cum = Vec::with_capacity(pts.len());
    let mut run = 0.0;
    for (k, p) in pts.iter().enumerate() {
        if k > 0 {
            run += (*p - pts[k - 1]).with_y(0.0).length();
        }
        cum.push(run);
    }
    (pts, cum)
}

impl Episode {
    /// `model` at the start of piece `p` in a fresh bare game, at `speed` along its road (m/s; a
    /// slide's own, whatever is asked).
    pub(crate) fn new(
        p: Piece,
        model: &'static str,
        files: &Files,
        speed: f32,
        repeat: u32,
    ) -> Episode {
        let g = Game::bare(p.seed as u32, 1);
        Self::in_game(
            g,
            &mut Slots::default(),
            p,
            model,
            files,
            speed,
            repeat,
            true,
        )
    }

    /// `new`, in game `g` (an episode's before, its piece taken away) reusing `slots`.
    pub(crate) fn in_game(
        mut g: Game,
        slots: &mut Slots,
        p: Piece,
        model: &'static str,
        files: &Files,
        speed: f32,
        repeat: u32,
        with_ground: bool,
    ) -> Episode {
        let laid = lay_in(&mut g, &p, Vec3::ZERO, files, slots, with_ground);
        let at = laid.at;
        let slot = Slots::take(&mut g, slots.vehicle);
        slots.vehicle = Some(slot);
        let heading = p.heading + p.start_yaw;
        let slot = g
            .spawn_vehicle(
                model_name(model),
                files.of(model),
                slot as u32 + 1,
                p.start + at,
                heading,
                false,
                None,
            )
            .expect("the vehicle");
        g.vehs[slot].ign.run = ignition::Run::On;
        g.vehs[slot].ign.parked = false;
        g.set_gear(slot, 1);
        for _ in 0..30 {
            g.step();
        }
        let v0 = if p.start_speed > 0.0 {
            p.start_speed
        } else {
            speed
        };
        if v0 > 0.0 {
            launch(&mut g, slot, roadgen::way_of(p.heading.to_radians()) * v0);
        }
        // the target line: the lane through the piece at its own keep, or for a turn round the
        // lane back (the route's last stretch out of the dead end)
        let full: Vec<Vec3> = p.lane(p.keep).into_iter().map(|q| q + at).collect();
        let target = if p.kind == Kind::UTurn {
            full[full.len().saturating_sub(3)..].to_vec()
        } else {
            full
        };
        // (planned: the first stretch of the plan is the line; `plan_for`)
        let plan: Vec<(bool, Vec<Vec3>)> = Vec::new();
        let (line, cum) = dense(&target);
        let lane_back = line.clone();
        let finish_s = roadgen::nearest_on(&line, p.finish + at).1;
        let kerbs: Vec<(Vec2, Vec2)> = p
            .kerbs
            .iter()
            .flat_map(|k| k.windows(2).map(|w| (xz(w[0] + at), xz(w[1] + at))))
            .collect();
        let car_start = laid
            .cars
            .iter()
            .map(|&s| pose(&g.world, g.vehs[s].built.chassis).map_or(Vec3::ZERO, |q| q.0))
            .collect();
        let spot = p.kerb_stop.map(|k| {
            let (lo, hi) = g.vehs[slot].bounds;
            let half_w = lo.x.abs().max(hi.x.abs());
            (
                k.mid + roadgen::right_of(k.way) * (k.half - half_w - 0.35) + at,
                k.way,
            )
        });
        let block_s = (p.kind == Kind::Stop)
            .then(|| laid.solids.first())
            .flatten()
            .map(|b| roadgen::nearest_on(&line, Vec3::new(b.c.x, 0.0, b.c.y)).1);
        let total = *cum.last().unwrap_or(&1.0);
        let limit = if !plan.is_empty() {
            // (a plan's every stretch at a crawl, and time to change way at each)
            let len: f32 = plan.iter().map(|(_, pts)| roadgen::length(pts)).sum();
            len / 1.2 + 6.0 * plan.len() as f32 + 20.0
        } else if p.kind == Kind::UTurn {
            60.0
        } else {
            total / 2.5 + 25.0
        };
        let last_pos = pose(&g.world, g.vehs[slot].built.chassis).map_or(Vec3::ZERO, |q| q.0);
        let mut e = Episode {
            g,
            piece: p,
            model,
            slot,
            laid,
            line,
            cum,
            s: 0.0,
            finish_s,
            kerbs,
            car_start,
            spot,
            block_s,
            t: 0.0,
            limit,
            still: 0.0,
            turned: 0.0,
            last_steer: 0.0,
            last_align: 0.0,
            spot_d: 20.0,
            on_kerb: false,
            end: None,
            tally: Tally::default(),
            last_pos,
            repeat,
            plan,
            si: 0,
            drv: None,
            lane_back,
        };
        // (planned: the road driver with the planner at the wheel, the policy's numbers added to
        // its own; its live stretch the line)
        if planned() && matches!(e.piece.kind, Kind::UTurn | Kind::Kerb) {
            e.drv = Some(road_driver(&e));
            e.refresh_line();
        }
        e.s = e.progress(true);
        e.last_align = e.align();
        e
    }

    /// Its game back, its piece's ground, kerbs and blocks taken away (its cars and vehicle stay
    /// in their slots for the next episode to replace).
    pub(crate) fn into_game(mut self) -> Game {
        for b in std::mem::take(&mut self.laid.bodies) {
            let _ = self.g.world.remove_body(b);
        }
        self.g.laid_grounds.clear();
        self.g
    }

    fn pose(&self) -> (Vec3, Quat) {
        pose(&self.g.world, self.g.vehs[self.slot].built.chassis).unwrap_or_default()
    }

    fn vel(&self) -> (Vec3, Vec3) {
        self.g
            .world
            .body(self.g.vehs[self.slot].built.chassis)
            .map_or((Vec3::ZERO, Vec3::ZERO), |b| {
                (
                    Vec3::from(b.linear_velocity()),
                    Vec3::from(b.angular_velocity()),
                )
            })
    }

    /// Where it is along its line (m): near where it was, or anywhere (`any`, and on a turn
    /// round's straight line back always).
    fn progress(&self, any: bool) -> f32 {
        let (pos, _) = self.pose();
        let q = xz(pos);
        let any = any || (self.piece.kind == Kind::UTurn && self.plan.is_empty());
        let mut best = (f32::INFINITY, self.s);
        for k in 0..self.line.len().saturating_sub(1) {
            if !any && (self.cum[k + 1] < self.s - 8.0 || self.cum[k] > self.s + 15.0) {
                continue;
            }
            let (a, b) = (xz(self.line[k]), xz(self.line[k + 1]));
            let ab = b - a;
            let t = ((q - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
            let d = (a + ab * t).distance(q);
            if d < best.0 {
                best = (d, self.cum[k] + t * (self.cum[k + 1] - self.cum[k]));
            }
        }
        best.1
    }

    /// The line's point and way `s` m along it (past either end, on along its end stretch).
    fn at_s(&self, s: f32) -> (Vec3, Vec3) {
        let n = self.line.len();
        if n < 2 {
            return (self.line.first().copied().unwrap_or(Vec3::ZERO), Vec3::Z);
        }
        if s <= 0.0 {
            let u = (self.line[1] - self.line[0])
                .with_y(0.0)
                .normalize_or(Vec3::Z);
            return (self.line[0] + u * s, u);
        }
        let k = self.cum.partition_point(|&c| c <= s).min(n - 1).max(1);
        let (a, b) = (self.line[k - 1], self.line[k]);
        let u = (b - a).with_y(0.0).normalize_or(Vec3::Z);
        (a + u * (s - self.cum[k - 1]), u)
    }

    /// Its middle's distance from its line now (m) and the line's way there.
    fn off_line(&self) -> (f32, Vec3) {
        let (pos, _) = self.pose();
        let (p, u) = self.at_s(self.s);
        let d = (pos - p).with_y(0.0);
        (d.dot(roadgen::right_of(u)), u)
    }

    /// How far its nose points along its line's way (1 along, -1 back).
    fn align(&self) -> f32 {
        let (_, rot) = self.pose();
        let f = (rot * Vec3::Z).with_y(0.0).normalize_or_zero();
        let (_, u) = self.at_s(self.s);
        f.dot(u) * self.dir()
    }

    /// The way it is to go along its line: -1 on a planned stretch that backs, else 1.
    fn dir(&self) -> f32 {
        match self.plan.get(self.si) {
            Some((true, _)) => -1.0,
            _ => 1.0,
        }
    }

    /// How far to the end of the planned stretch under way (m; none unplanned).
    fn to_go(&self) -> Option<f32> {
        (!self.plan.is_empty()).then(|| (self.cum.last().copied().unwrap_or(0.0) - self.s).max(0.0))
    }

    /// The speed for the bend ahead (m/s): the sharpest turn of its line over the next 30 m.
    fn bend_speed(&self) -> f32 {
        // (a planned stretch: a crawl, stopping at its end; the last, a turn round's way back, at
        // a turn round's speed)
        if let Some(to) = self.to_go() {
            return 1.5f32.min((2.0 * 1.0 * to).sqrt());
        }
        if self.piece.kind == Kind::UTurn {
            return TURN_ROUND;
        }
        let mut most: f32 = CRUISE;
        let step = 5.0;
        let mut d = 0.0;
        while d < 30.0 {
            let (_, u1) = self.at_s(self.s + d);
            let (_, u2) = self.at_s(self.s + d + step);
            let turn = u1.dot(u2).clamp(-1.0, 1.0).acos();
            if turn > 1e-3 {
                let r = step / turn;
                let v = (BEND_PULL * r).sqrt().max(SLOWEST);
                // (as far on as it is, it may come in faster: braking at 2 m/s² to it)
                most = most.min((v * v + 2.0 * 2.0 * d).sqrt());
            }
            d += step;
        }
        // (a stop or a kerb stop: slowing to stand at it)
        let to = match (self.block_s, self.spot) {
            (Some(b), _) => Some(b - STOP_GAP - self.front() - self.s),
            (None, Some((spot, _))) => Some(roadgen::nearest_on(&self.line, spot).1 - self.s),
            _ => None,
        };
        if let Some(to) = to {
            most = most.min((2.0 * 1.5 * to.max(0.0)).sqrt());
        }
        most
    }

    /// From its middle to its nose (m).
    fn front(&self) -> f32 {
        self.g.vehs[self.slot].bounds.1.z
    }

    /// The observation (`OBS_LEN` numbers).
    pub(crate) fn observe(&self) -> Vec<f32> {
        let mut o = Vec::with_capacity(OBS_LEN);
        let (pos, rot) = self.pose();
        let inv = rot.inverse();
        let (vel, ang) = self.vel();
        let lv = inv * vel;
        let v = &self.g.vehs[self.slot];
        let up = rot * Vec3::Y;
        let fwd = rot * Vec3::Z;
        let red = v.file.engine.rpm[1].max(1.0);
        o.extend([
            lv.z / 10.0,
            lv.x / 5.0,
            ang.y / 2.0,
            v.steer,
            if v.gear < 0 { 1.0 } else { -1.0 },
            (v.revs / red).clamp(0.0, 1.5),
            fwd.y * 5.0,
            (rot * Vec3::X).y * 5.0,
        ]);
        let _ = up;
        let local = |p: Vec3| inv * (p - pos).with_y(0.0);
        let heading = |u: Vec3| {
            let l = inv * u;
            (l.x, l.z)
        };
        for &d in &AHEAD {
            let (p, u) = self.at_s(self.s + d);
            let l = local(p);
            let (sx, cz) = heading(u);
            o.extend([
                (l.x / 20.0).clamp(-3.0, 3.0),
                (l.z / 50.0).clamp(-3.0, 3.0),
                sx,
                cz,
            ]);
        }
        for &d in AHEAD.iter().take(KERB_POINTS) {
            let (p, u) = self.at_s(self.s + d);
            let r = roadgen::right_of(u);
            let (a, b) = (xz(p - r * KERB_REACH), xz(p + r * KERB_REACH));
            let (mut left, mut right) = (KERB_REACH, KERB_REACH);
            let c = xz(p);
            for &(k0, k1) in &self.kerbs {
                if k0.distance(c) > KERB_REACH + 3.0 && k1.distance(c) > KERB_REACH + 3.0 {
                    continue;
                }
                if !seg_cross(a, b, k0, k1) {
                    continue;
                }
                // (where along the cross line it meets the kerb)
                let ab = b - a;
                let kk = k1 - k0;
                let den = ab.perp_dot(kk);
                if den.abs() < 1e-6 {
                    continue;
                }
                let t = (k0 - a).perp_dot(kk) / den;
                let side = (t - 0.5) * 2.0 * KERB_REACH;
                if side >= 0.0 {
                    right = right.min(side);
                } else {
                    left = left.min(-side);
                }
            }
            o.extend([left / KERB_REACH, right / KERB_REACH]);
        }
        // the nearest cars and blocks
        let mut things: Vec<(f32, Vec3, Vec2)> = Vec::new();
        for &s in &self.laid.cars {
            if let Some(fp) = footprint(&self.g, s, 0.0) {
                let l = local(Vec3::new(fp.c.x, 0.0, fp.c.y));
                things.push((l.length(), l, fp.h));
            }
        }
        for b in &self.laid.solids {
            let l = local(Vec3::new(b.c.x, 0.0, b.c.y));
            things.push((l.length(), l, b.h));
        }
        things.sort_by(|a, b| a.0.total_cmp(&b.0));
        for k in 0..OBSTACLES {
            match things.get(k).filter(|t| t.0 < 60.0) {
                Some((_, l, h)) => o.extend([
                    (l.x / 20.0).clamp(-3.0, 3.0),
                    (l.z / 50.0).clamp(-3.0, 3.0),
                    h.x / 3.0,
                    h.y / 3.0,
                    1.0,
                ]),
                None => o.extend([0.0, 0.0, 0.0, 0.0, 0.0]),
            }
        }
        o.push(self.bend_speed() / 10.0);
        let kind = self.piece.kind;
        for k in Kind::ALL {
            o.push(if k == kind { 1.0 } else { 0.0 });
        }
        // where it is to finish, and how far to its stopping point along its line
        let (goal, gway) = match (kind, self.spot) {
            (Kind::Kerb, Some((spot, way))) => (spot, way),
            (Kind::UTurn, _) => self.at_s(self.s + 10.0),
            _ => (self.piece.finish + self.laid.at, self.piece.finish_way),
        };
        let l = local(goal);
        let (sx, cz) = heading(gway);
        o.extend([
            (l.x / 50.0).clamp(-3.0, 3.0),
            (l.z / 50.0).clamp(-3.0, 3.0),
            sx,
            cz,
        ]);
        let to = match (self.block_s, self.spot) {
            (Some(b), _) => b - STOP_GAP - self.front() - self.s,
            (None, Some((spot, _))) => roadgen::nearest_on(&self.line, spot).1 - self.s,
            _ => 0.0,
        };
        o.push((to / 50.0).clamp(-2.0, 2.0));
        // (a planned stretch: the way it goes, -1 backing, and how far to its end, /10)
        o.push(self.dir());
        o.push(self.to_go().map_or(0.0, |t| (t / 10.0).min(3.0)));
        debug_assert_eq!(o.len(), OBS_LEN);
        o
    }

    /// The command for actions `a` (the wheel, the pedal, forward or reverse asked).
    /// The few lines a residual policy corrects, for observation `o`: `base_action`'s; nothing on
    /// a planned manoeuvre, where the road driver drives each tick and the policy's numbers are
    /// added to its wheel and pedal (`step`).
    pub(crate) fn base(&self, o: &[f32]) -> [f32; 3] {
        if self.drv.is_some() {
            return [0.0, 0.0, 0.0];
        }
        base_action(o)
    }

    /// One tick of a planned manoeuvre: the road driver's command with the residual `a` (the
    /// wheel and the pedal) added. False if there is no road driver.
    pub(crate) fn drive_tick(&mut self, a: &[f32]) -> bool {
        let Some((mut d, roads)) = self.drv.take() else {
            return false;
        };
        let mut c = self.g.auto_drive(self.slot, &mut d, &roads);
        c.s = (c.s + a.first().copied().unwrap_or(0.0)).clamp(-1.0, 1.0);
        c.f = (c.f + a.get(1).copied().unwrap_or(0.0)).clamp(-1.0, 1.0);
        self.g.auto_command(self.slot, c);
        self.drv = Some((d, roads));
        true
    }

    /// A planned manoeuvre's line now: the stretch the road driver is driving, as the chassis's
    /// middle every 0.25 m (none: the lane back, for a turn round done).
    fn refresh_line(&mut self) {
        let Some((d, _)) = &self.drv else {
            return;
        };
        let Some(q) = self.g.rear_axle_pose(self.slot) else {
            return;
        };
        let w = &self.g.vehs[self.slot].file.wheels;
        let rear = -w.wheelbase.max(0.5) / 2.0 + w.offset;
        let y = self.pose().0.y;
        match crate::manoeuvre::live_stretch(d, q) {
            Some((back, poses)) if poses.len() >= 2 => {
                let mids: Vec<Vec3> = poses
                    .iter()
                    .map(|p| {
                        let f = Vec2::new(p.h.sin(), p.h.cos());
                        let m = p.p - f * rear;
                        Vec3::new(m.x, y, m.y)
                    })
                    .collect();
                self.plan = vec![(back, mids.clone())];
                let (line, cum) = with_cum(mids);
                self.line = line;
                self.cum = cum;
            }
            _ => {
                self.plan.clear();
                self.line = self.lane_back.clone();
                self.cum = with_cum(self.lane_back.clone()).1;
            }
        }
        self.s = self.progress(true);
    }

    pub(crate) fn command(&self, a: &[f32]) -> crate::autodrive::Command {
        let v = &self.g.vehs[self.slot];
        let (vel, _) = self.vel();
        let (_, rot) = self.pose();
        let speed = vel.dot(rot * Vec3::Z);
        let steer = a.first().copied().unwrap_or(0.0).clamp(-1.0, 1.0);
        let pedal = a.get(1).copied().unwrap_or(0.0).clamp(-1.0, 1.0);
        let ask = a.get(2).copied().unwrap_or(0.0);
        let gear = v.gear;
        let mut c = crate::autodrive::Command {
            f: pedal,
            s: steer,
            ..Default::default()
        };
        if speed.abs() < 0.6 {
            if ask > 0.5 && gear != -1 {
                c.gear = Some(-1);
            } else if ask < -0.5 && gear < 1 {
                c.gear = Some(1);
            } else if gear == 0 {
                c.gear = Some(1);
            }
        }
        if c.gear.is_none() && gear >= 1 {
            let top = v.file.gearbox.ratios.len() as i32;
            let [up, down] = v.file.engine.shift;
            let revs = self.g.turned_revs(seats::Car::Jolt(self.slot), gear);
            if gear < top && revs > up {
                c.gear = Some(gear + 1);
            } else if gear > 1 && revs < down {
                c.gear = Some(gear - 1);
            }
        }
        let running = v.ign.running();
        let cranking = matches!(v.ign.run, ignition::Run::Cranking { .. });
        if !running && !cranking && speed.abs() < 0.5 && matches!(gear, 1 | -1) {
            c.crank = true;
        }
        c
    }

    /// One decision: `repeat` ticks on actions `a`; its reward, and whether it ended.
    pub(crate) fn step(&mut self, a: &[f32]) -> (f32, bool) {
        let c = self.command(a);
        let s0 = self.s;
        for _ in 0..self.repeat {
            if !self.drive_tick(a) {
                self.g.auto_command(self.slot, c);
            }
            self.g.step();
            self.t += DT;
            self.watch();
            if self.end.is_some() {
                break;
            }
        }
        self.after(a, s0)
    }

    /// After a decision's ticks on actions `a` (from `s0` along its line): its reward, and whether
    /// it ended.
    pub(crate) fn after(&mut self, a: &[f32], s0: f32) -> (f32, bool) {
        let dt = DT * self.repeat as f32;
        self.s = self.progress(false);
        let (lat, _) = self.off_line();
        let align = self.align();
        let (vel, _) = self.vel();
        let speed = vel.with_y(0.0).length();
        let v_cap = self.bend_speed();
        let kind = self.piece.kind;
        let steer = a.first().copied().unwrap_or(0.0).clamp(-1.0, 1.0);
        let mut r = 0.0;
        let ds = (self.s - s0).clamp(-1.0, v_cap * dt + 0.2);
        // (round: its line runs through what it must go round, so it is held to it less near that)
        let near_thing = kind == Kind::Round
            && self
                .laid
                .solids
                .iter()
                .map(|b| b.c)
                .chain(
                    self.laid
                        .cars
                        .iter()
                        .filter_map(|&s| footprint(&self.g, s, 0.0).map(|f| f.c)),
                )
                .any(|c| {
                    let q = roadgen::nearest_on(&self.line, Vec3::new(c.x, 0.0, c.y));
                    q.0 < 3.0 && q.1 - self.s > -10.0 && q.1 - self.s < 25.0
                });
        let w_lat = if near_thing { 0.15 } else { 1.0 };
        let planned = !self.plan.is_empty();
        if planned {
            // (a planned stretch: along it as it goes, on it, facing as it plans; each stretch
            // finished, stopped at its end, pays 1 and the next one is the line)
            r += 0.1 * ds;
            r -= 0.04 * lat.abs().min(3.0).powi(2);
            r -= 0.1 * (1.0 - align.clamp(-1.0, 1.0));
        } else if kind == Kind::UTurn {
            r += 2.0 * (align - self.last_align);
            if align > 0.7 {
                r += 0.1 * ds.max(0.0) - 0.02 * lat.abs().min(3.0).powi(2);
            }
        } else {
            let target = match (self.block_s, self.spot) {
                (Some(b), _) => Some(b - STOP_GAP - self.front()),
                (None, Some((spot, _))) => Some(roadgen::nearest_on(&self.line, spot).1),
                _ => None,
            };
            let ds = match target {
                Some(t) if self.s > t => ds.min(0.0) - 0.1 * (self.s - t).min(5.0),
                _ => ds,
            };
            r += 0.1 * ds;
            r -= w_lat * 0.02 * lat.abs().min(3.0).powi(2);
            r -= w_lat * 0.05 * (1.0 - align.clamp(-1.0, 1.0));
            if kind == Kind::Kerb
                && let Some((spot, _)) = self.spot
            {
                // (paid for every metre nearer its spot within 20 m, as for progress, and less
                // for each metre off it: night one stood 2 to 6 m out beside it)
                let (pos, _) = self.pose();
                let d = (pos - spot).with_y(0.0).length();
                if d < 20.0 {
                    r += 0.3 * (self.spot_d - d) - 0.02 * d;
                }
                self.spot_d = d;
            }
        }
        let over = (speed - v_cap - 1.0).max(0.0);
        r -= 0.05 * over * over;
        r -= 0.02 * (steer - self.last_steer).powi(2);
        if self.on_kerb {
            r -= if kind == Kind::UTurn { 0.5 } else { 0.1 };
        }
        self.last_steer = steer;
        self.last_align = align;
        // how it ended
        if self.end.is_none() {
            self.judge(lat, align, speed);
        }
        if let Some(e) = self.end {
            r += match e {
                End::Done => match kind {
                    Kind::Stop => {
                        if (GAP_MIN..=GAP_MAX).contains(&self.tally.gap) {
                            10.0
                        } else {
                            3.0
                        }
                    }
                    _ => 10.0,
                },
                End::Hit | End::Rolled => -10.0,
                End::Off | End::Kerbed => -10.0,
                End::Stuck => -5.0,
                End::Time => 0.0,
            };
            self.tally.secs = self.t;
            return (r, true);
        }
        self.refresh_line();
        (r, false)
    }

    /// Each tick: the tally, kerbs, what it hit, a roll.
    pub(crate) fn watch(&mut self) {
        let (pos, rot) = self.pose();
        let (vel, _) = self.vel();
        let speed = vel.with_y(0.0).length();
        self.tally.dist += (pos - self.last_pos).with_y(0.0).length();
        self.last_pos = pos;
        self.tally.top = self.tally.top.max(speed);
        let tick = self.g.tick;
        if tick % 6 == 0 {
            let f = rot * Vec3::Z;
            self.tally.frames.push([
                self.t,
                pos.x - self.laid.at.x,
                pos.z - self.laid.at.z,
                f.x.atan2(f.z).to_degrees(),
                speed,
            ]);
        }
        if tick % 3 == 0
            && let Some(fp) = footprint(&self.g, self.slot, 0.0)
        {
            let cs = fp.corners();
            let touching = self.kerbs.iter().any(|(a, b)| {
                (a.distance(fp.c) < 20.0 || b.distance(fp.c) < 20.0)
                    && (0..4).any(|k| seg_cross(cs[k], cs[(k + 1) % 4], *a, *b))
            });
            if touching && !self.on_kerb {
                self.tally.kerb_hits += 1;
            }
            if touching && self.piece.kind == Kind::UTurn {
                self.end = Some(End::Kerbed);
            }
            if touching {
                self.tally.kerb_secs += 3.0 * DT;
            }
            self.on_kerb = touching;
            let grown = footprint(&self.g, self.slot, 0.03).unwrap_or(fp);
            let mut hit = self.laid.solids.iter().any(|s| s.meets(&grown));
            for (k, &s) in self.laid.cars.iter().enumerate() {
                let moved = pose(&self.g.world, self.g.vehs[s].built.chassis)
                    .is_none_or(|q| q.0.distance(self.car_start[k]) > 0.05);
                if moved || footprint(&self.g, s, 0.0).is_some_and(|o| o.meets(&grown)) {
                    hit = true;
                }
            }
            if hit {
                self.end = Some(End::Hit);
            }
        }
        if (rot * Vec3::Y).y < 0.5 {
            self.end = Some(End::Rolled);
        }
        self.still = if speed < 0.3 { self.still + DT } else { 0.0 };
    }

    /// Whether it has finished, or failed, after a decision.
    fn judge(&mut self, lat: f32, align: f32, speed: f32) {
        let kind = self.piece.kind;
        self.tally.sq += lat * lat;
        self.tally.n += 1;
        self.tally.lane_max = self.tally.lane_max.max(lat.abs());
        let half = self.piece.half.iter().copied().fold(0.0, f32::max);
        if lat.abs() > half + 3.0 && kind != Kind::UTurn {
            self.end = Some(End::Off);
            return;
        }
        match kind {
            Kind::Stop => {
                if self.still > 3.0
                    && let Some(b) = self.laid.solids.first()
                    && let Some(fp) = footprint(&self.g, self.slot, 0.0)
                {
                    let gap = fp
                        .corners()
                        .iter()
                        .map(|q| ((q - b.c).dot(b.f).abs() - b.h.y).max(0.0))
                        .fold(f32::INFINITY, f32::min);
                    // (standing still far short of it is not stopping for it: it waits on, and
                    // stands still too long)
                    if gap <= STOP_NEAR {
                        self.tally.gap = gap;
                        self.end = Some(End::Done);
                        return;
                    }
                }
            }
            Kind::Kerb => {
                if let Some((spot, way)) = self.spot
                    && self.still > 1.0
                {
                    let (pos, _) = self.pose();
                    let off = xz(pos - spot);
                    if off.length() < 8.0 {
                        self.tally.miss =
                            Vec2::new(off.dot(xz(way)), off.dot(xz(roadgen::right_of(way))));
                        let (along, across) = kerb_band();
                        if self.tally.miss.x.abs() < along && self.tally.miss.y.abs() < across {
                            self.end = Some(End::Done);
                            return;
                        }
                    }
                }
            }
            Kind::UTurn => {
                // (facing back along the lane back, in it, going on along it a second)
                let (vel, _) = self.vel();
                let (_, u) = self.at_s(self.s);
                // (planned: only once on its last stretch, the way back)
                let on_last = self.plan.is_empty();
                if on_last && align > 0.94 && lat.abs() < 1.5 && vel.dot(u) > 1.5 {
                    self.turned += DT * self.repeat as f32;
                } else {
                    self.turned = 0.0;
                }
                if self.turned >= 1.0 {
                    self.end = Some(End::Done);
                    return;
                }
            }
            _ => {
                if self.s >= self.finish_s && lat.abs() < 3.0 {
                    self.end = Some(End::Done);
                    return;
                }
            }
        }
        let _ = speed;
        if self.still > 10.0 {
            self.end = Some(End::Stuck);
        } else if self.t >= self.limit {
            self.end = Some(End::Time);
        }
    }
}

/// The few lines that steer by the observation alone (`GYM_PURSUIT`'s): the wheel toward the
/// line's point 14 m on, the pedal toward the bend's speed, forward. A residual policy
/// (`Mode::Residual`) adds its wheel and pedal to these; its forward or reverse is its own.
pub(crate) fn base_action(o: &[f32]) -> [f32; 3] {
    // (a planned stretch, which backs or ends close by: the wheel toward its point 2 m on, the
    // way it goes, the pedal toward its crawl the way it goes, the gear for its way)
    let (dir, to_go) = (o[105], o[106]);
    if dir < 0.0 || to_go > 0.0 {
        let (x, z) = (o[8 + 4] * 20.0, o[8 + 5] * 50.0);
        let steer = (-2.0 * x.atan2(z.abs().max(0.3))).clamp(-1.0, 1.0);
        let (v, cap) = (o[0] * 10.0 * dir, o[92] * 10.0);
        let pedal = ((cap - v) * 0.6).clamp(-1.0, 1.0);
        return [steer, pedal, if dir < 0.0 { 1.0 } else { -1.0 }];
    }
    let (x, z) = (o[8 + 16] * 20.0, o[8 + 17] * 50.0);
    let steer = (-2.0 * x.atan2(z.max(0.5))).clamp(-1.0, 1.0);
    let (v, cap) = (o[0] * 10.0, o[92] * 10.0);
    let pedal = ((cap - v) * 0.3).clamp(-1.0, 1.0);
    [steer, pedal, -1.0]
}

/// What the car is told for a policy's numbers `a` on observation `o`: outright, or (`residual`)
/// added to `base_action`'s wheel and pedal.
pub(crate) fn actions(b: [f32; 3], a: &[f32], residual: bool) -> [f32; 3] {
    let g = |k: usize| a.get(k).copied().unwrap_or(0.0);
    if residual {
        [
            (b[0] + g(0)).clamp(-1.0, 1.0),
            (b[1] + g(1)).clamp(-1.0, 1.0),
            // (its gear the few lines' unless it asks outright)
            if g(2).abs() > 0.5 { g(2) } else { b[2] },
        ]
    } else {
        [g(0), g(1), g(2)]
    }
}

/// A kerb stop's band, along and across (m): 1.5 and 0.6, the baseline's; `GYM_KERB_BAND=A,C`
/// widens it for a first stage (D-201's third run).
pub(crate) fn kerb_band() -> (f32, f32) {
    std::env::var("GYM_KERB_BAND")
        .ok()
        .and_then(|v| {
            let (a, c) = v.split_once(',')?;
            Some((a.trim().parse().ok()?, c.trim().parse().ok()?))
        })
        .unwrap_or((1.5, 0.6))
}

/// Whether episodes take a planned target (`GYM_PLANNED=1`, D-201's phase 3).
pub(crate) fn planned() -> bool {
    std::env::var("GYM_PLANNED").is_ok_and(|v| v == "1")
}

fn with_cum(pts: Vec<Vec3>) -> (Vec<Vec3>, Vec<f32>) {
    let mut cum = Vec::with_capacity(pts.len());
    let mut run = 0.0;
    for (k, p) in pts.iter().enumerate() {
        if k > 0 {
            run += (*p - pts[k - 1]).with_y(0.0).length();
        }
        cum.push(run);
    }
    (pts, cum)
}

/// The road driver with the planner for episode `e`'s piece: its roads, a turn round
/// (`Goal::Round`) or a kerb stop (`Goal::Park`), the cabs' whole-town driver as the measure gives
/// the sedan and the cab.
fn road_driver(e: &Episode) -> (crate::autodrive::Driver, crate::autodrive::Roads) {
    use crate::autodrive::{Driver, Goal, Roads};
    let at = e.laid.at;
    let p = &e.piece;
    let mut r = Roads::default();
    for &n in &p.nodes {
        r.node(n + at);
    }
    for (ed, h) in p.edges.iter().zip(&p.half) {
        r.join(ed[0], ed[1], *h);
    }
    r.patrolled = r.nodes.len();
    r.hilly = true;
    let lane_end = *p.lane(p.keep).last().unwrap() + at;
    let goal = match (p.kind, e.spot) {
        (Kind::Kerb, Some((spot, way))) => Goal::Park { at: spot, way },
        (Kind::UTurn, _) => Goal::Round {
            then: Box::new(Goal::To(lane_end)),
        },
        _ => Goal::To(lane_end),
    };
    let mut d = Driver::whole(
        goal,
        crate::cab::CRUISE,
        crate::cab::TOP,
        crate::cab::KEEP_RIGHT,
        crate::cab::CORNER,
        5,
    );
    let w = &e.g.vehs[e.slot].file.wheels;
    d.stop_short = ((w.wheelbase.max(0.5) / 2.0 - w.offset).abs() - 0.3).max(0.0);
    d.kerb_in = 1.3;
    d.plans = true;
    (d, r)
}

/// The kinds an episode is drawn from, with their shares.
const DEAL: [(Kind, f32); 7] = [
    (Kind::Lane, 2.0),
    (Kind::Turn, 2.0),
    (Kind::Round, 1.0),
    (Kind::Stop, 1.0),
    (Kind::Kerb, 1.0),
    (Kind::UTurn, 1.5),
    (Kind::Slide, 1.0),
];

/// One environment for the trainer: episodes dealt from its own random stream, pieces from seed
/// 1000 on (the measure's are 1 to 5), the sedan or the cab, now and then already rolling.
pub(crate) struct DriveEnv {
    rng: roadgen::Rng,
    files: std::sync::Arc<Files>,
    repeat: u32,
    residual: bool,
    slots: Slots,
    ep: Option<Episode>,
    episodes: u64,
}

impl DriveEnv {
    pub(crate) fn new(
        seed: u64,
        repeat: u32,
        residual: bool,
        files: std::sync::Arc<Files>,
    ) -> DriveEnv {
        let mut e = DriveEnv {
            rng: roadgen::Rng::new(seed),
            files,
            repeat,
            residual,
            slots: Slots::default(),
            ep: None,
            episodes: 0,
        };
        e.next();
        e
    }

    /// The next episode, in the last one's game (a fresh bare game the first time).
    fn next(&mut self) {
        // (a fresh game every `FRESH_EVERY` episodes: a reused one grows (its objects' lists keep
        // what each episode's cars left), and night one's steps slowed tenfold over 6 hours)
        self.episodes += 1;
        let old = self.ep.take();
        let g = match old {
            Some(ep) if self.episodes % FRESH_EVERY != 0 => ep.into_game(),
            _ => {
                self.slots = Slots::default();
                Game::bare(self.rng.next_u64() as u32, 1)
            }
        };
        let (piece, model, speed) = Self::deal(&mut self.rng);
        self.ep = Some(Episode::in_game(
            g,
            &mut self.slots,
            piece,
            model,
            &self.files,
            speed,
            self.repeat,
            true,
        ));
    }

    fn deal(rng: &mut roadgen::Rng) -> (Piece, &'static str, f32) {
        let only: Option<Vec<Kind>> = std::env::var("GYM_KINDS")
            .ok()
            .map(|v| v.split(',').filter_map(Kind::parse).collect());
        let deal: Vec<(Kind, f32)> = DEAL
            .iter()
            .copied()
            .filter(|(k, _)| only.as_ref().is_none_or(|o| o.contains(k)))
            .collect();
        let total: f32 = deal.iter().map(|d| d.1).sum();
        let mut x = rng.unit() * total;
        let mut kind = deal[0].0;
        for (k, w) in &deal {
            if x < *w {
                kind = *k;
                break;
            }
            x -= w;
        }
        let seed = 1000 + (rng.next_u64() % 1_000_000);
        let piece = Piece::random(kind, seed);
        let model = MODELS[(rng.next_u64() % MODELS.len() as u64) as usize];
        let speed = if matches!(kind, Kind::Lane | Kind::Turn | Kind::Round) && rng.chance(0.5) {
            rng.range(3.0, 10.0)
        } else {
            0.0
        };
        (piece, model, speed)
    }

    fn ep(&mut self) -> &mut Episode {
        self.ep.as_mut().expect("an episode")
    }

    pub(crate) fn observe(&self) -> Vec<f32> {
        self.ep.as_ref().expect("an episode").observe()
    }

    /// A decision: the observation after (the next episode's first if this one ended), the
    /// reward, whether it ended.
    pub(crate) fn step(&mut self, a: &[f32]) -> (Vec<f32>, f32, bool) {
        let residual = self.residual;
        let ep = self.ep();
        let o = ep.observe();
        let act = actions(ep.base(&o), a, residual);
        let (r, done) = ep.step(&act);
        if done {
            self.next();
        }
        (self.observe(), r, done)
    }

    pub(crate) fn reset(&mut self) -> Vec<f32> {
        self.next();
        self.observe()
    }
}

/// Piece `p` driven by `policy` (its mean, no noise) in `model`, from rest (a slide at its own
/// speed): the episode as it ended.
pub(crate) fn evaluate(
    p: Piece,
    model: &'static str,
    files: &Files,
    policy: &lab::policy::Policy,
) -> Episode {
    let repeat = policy.repeat.max(1);
    let mut e = Episode::new(p, model, files, 0.0, repeat);
    let residual = policy.mode == lab::policy::Mode::Residual;
    loop {
        let o = e.observe();
        let a = actions(e.base(&o), &policy.act(&o), residual);
        let (_, done) = e.step(&a);
        if done {
            break;
        }
    }
    e
}

enum Cmd {
    Step(Vec<Vec<f32>>),
    Reset,
    Quit,
}

struct Worker {
    to: Sender<Cmd>,
    from: Receiver<Vec<Vec<f32>>>,
    envs: Vec<usize>,
}

fn workers(n: usize, threads: usize, repeat: u32, residual: bool, seed: u64) -> Vec<Worker> {
    let files = std::sync::Arc::new(Files::read());
    (0..threads)
        .map(|w| {
            let mine: Vec<usize> = (w..n).step_by(threads).collect();
            let (to, cmds) = channel::<Cmd>();
            let (reply, from) = channel::<Vec<Vec<f32>>>();
            let ids = mine.clone();
            let files = files.clone();
            std::thread::spawn(move || {
                let mut envs: Vec<DriveEnv> = ids
                    .iter()
                    .map(|i| {
                        DriveEnv::new(seed + *i as u64 * 7919, repeat, residual, files.clone())
                    })
                    .collect();
                let _ = reply.send(envs.iter().map(|e| e.observe()).collect());
                while let Ok(cmd) = cmds.recv() {
                    let rows: Vec<Vec<f32>> = match cmd {
                        Cmd::Step(acts) => envs
                            .iter_mut()
                            .zip(acts)
                            .map(|(env, act)| {
                                let (mut row, r, done) = env.step(&act);
                                row.push(r);
                                row.push(if done { 1.0 } else { 0.0 });
                                row
                            })
                            .collect(),
                        Cmd::Reset => envs.iter_mut().map(|e| e.reset()).collect(),
                        Cmd::Quit => break,
                    };
                    if reply.send(rows).is_err() {
                        break;
                    }
                }
            });
            Worker {
                to,
                from,
                envs: mine,
            }
        })
        .collect()
}

fn gather(ws: &[Worker], n: usize) -> Vec<Vec<f32>> {
    let mut rows: Vec<Vec<f32>> = vec![Vec::new(); n];
    for w in ws {
        let got = w.from.recv().expect("a worker answers");
        for (i, row) in w.envs.iter().zip(got) {
            rows[*i] = row;
        }
    }
    rows
}

fn round(ws: &[Worker], n: usize, acts: Option<&[f32]>) -> Vec<Vec<f32>> {
    for w in ws {
        let cmd = match acts {
            Some(a) => Cmd::Step(
                w.envs
                    .iter()
                    .map(|i| a[i * ACT_LEN..(i + 1) * ACT_LEN].to_vec())
                    .collect(),
            ),
            None => Cmd::Reset,
        };
        let _ = w.to.send(cmd);
    }
    gather(ws, n)
}

/// A bare game's world as the gym wants it: no spiders, no horde, none of the town's machines,
/// vehicles or boards that a game makes for itself even with no town (set before any thread).
fn quiet_world() {
    let off = [
        "PLAY_NO_BASE",
        "PLAY_NO_BROADCAST",
        "PLAY_NO_CABS",
        "PLAY_NO_CORNER",
        "PLAY_NO_COURT",
        "PLAY_NO_DEALER",
        "PLAY_NO_DUMP",
        "PLAY_NO_FACTORY",
        "PLAY_NO_HELI",
        "PLAY_NO_JUNK",
        "PLAY_NO_LAP_BOARDS",
        "PLAY_NO_LIMO",
        "PLAY_NO_LOOP",
        "PLAY_NO_LOWRIDER",
        "PLAY_NO_MONSTER",
        "PLAY_NO_PIT_CHARGER",
        "PLAY_NO_POLICE",
        "PLAY_NO_READY",
        "PLAY_NO_RIVAL",
        "PLAY_NO_ROADSTER",
        "PLAY_NO_SUN",
        "PLAY_NO_TRACK",
        "PLAY_NO_WORKS",
    ];
    // SAFETY: called first thing in `serve` and `bench`, before any thread is started.
    unsafe {
        for k in off {
            std::env::set_var(k, "1");
        }
        std::env::set_var("PLAY_SPIDERS", "0");
        std::env::set_var("PLAY_HORDE", "-");
    }
}

fn threads_for(n: usize) -> usize {
    std::thread::available_parallelism()
        .map_or(1, |t| t.get())
        .min(n.max(1))
}

/// `play --drive-env`: the env server for `train/ppo.py --task drive`, reading its commands on
/// stdin and writing its replies on fd 3 (the trainer runs it as `play --drive-env 3>&1 1>LOG`).
pub(crate) fn serve() -> Result<(), Box<dyn std::error::Error>> {
    use std::os::fd::FromRawFd;
    quiet_world();
    // SAFETY: fd 3 is the trainer's pipe, opened for us by its shell and used by nothing else in
    // this process.
    let mut out = unsafe { std::fs::File::from_raw_fd(3) };
    let mut inp = std::io::stdin().lock();
    let mut head = [0u8; 24];
    inp.read_exact(&mut head)?;
    let u = |k: usize| u32::from_le_bytes([head[k], head[k + 1], head[k + 2], head[k + 3]]);
    let n = u(0) as usize;
    let task = u(4);
    let repeat = u(8).max(1);
    // (mode 1, residual: the policy's wheel and pedal added to `base_action`'s)
    let residual = u(12) == 1;
    let seed = u64::from_le_bytes(head[16..24].try_into()?);
    if task != TASK {
        return Err(format!("play --drive-env: task {task}, this serves {TASK}").into());
    }
    let ws = workers(n, threads_for(n), repeat, residual, seed);
    let first = gather(&ws, n);
    let mut buf = Vec::with_capacity(8 + n * OBS_LEN * 4);
    buf.extend((OBS_LEN as u32).to_le_bytes());
    buf.extend((ACT_LEN as u32).to_le_bytes());
    for row in &first {
        for x in row {
            buf.extend(x.to_le_bytes());
        }
    }
    out.write_all(&buf)?;
    out.flush()?;
    let mut cmd = [0u8; 1];
    let mut acts = vec![0u8; n * ACT_LEN * 4];
    loop {
        if inp.read_exact(&mut cmd).is_err() {
            break;
        }
        let rows = match cmd[0] {
            1 => {
                inp.read_exact(&mut acts)?;
                let a: Vec<f32> = acts
                    .chunks_exact(4)
                    .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                    .map(|x| if x.is_finite() { x } else { 0.0 })
                    .collect();
                round(&ws, n, Some(&a))
            }
            2 => round(&ws, n, None),
            _ => break,
        };
        buf.clear();
        for row in &rows {
            for x in row {
                buf.extend(x.to_le_bytes());
            }
        }
        out.write_all(&buf)?;
        out.flush()?;
    }
    for w in &ws {
        let _ = w.to.send(Cmd::Quit);
    }
    Ok(())
}

/// `play --drive-bench [secs]`: two envs a core on random actions; decisions a second, episodes.
pub(crate) fn bench() -> Result<(), Box<dyn std::error::Error>> {
    quiet_world();
    let secs: f32 = std::env::args()
        .nth(2)
        .and_then(|v| v.parse().ok())
        .unwrap_or(30.0);
    // (the parts' costs alone, one thread: a bare game, a piece laid, one decision)
    {
        let files = Files::read();
        let t = std::time::Instant::now();
        let mut g = Game::bare(3, 1);
        let bare = t.elapsed().as_secs_f32();
        let models: Vec<&str> = g.vehs.iter().map(|v| v.model).collect();
        eprintln!(
            "drive-bench bare: {} vehicles {:?}, {} objects, {} zombies, {} spiders, {} beams",
            g.vehs.len(),
            models,
            g.objs.iter().filter(|o| o.alive).count(),
            g.zombies.len(),
            g.spiders.len(),
            g.beams.len()
        );
        let t = std::time::Instant::now();
        let p = Piece::random(Kind::Lane, 1001);
        let _l = lay(&mut g, &p, Vec3::ZERO, &files);
        let laid = t.elapsed().as_secs_f32();
        let t = std::time::Instant::now();
        for _ in 0..120 {
            g.step();
        }
        let step = t.elapsed().as_secs_f32() / 120.0;
        let t = std::time::Instant::now();
        let _f = files.of("sedan");
        let read = t.elapsed().as_secs_f32();
        let t = std::time::Instant::now();
        for k in 0..10 {
            let slot = g.vehs.len();
            let _ = g.spawn_vehicle(
                "sedan",
                files.of("sedan"),
                slot as u32 + 1,
                CAR_PARK + Vec3::X * (6.0 * k as f32),
                0.0,
                false,
                None,
            );
        }
        let spawn = t.elapsed().as_secs_f32() / 10.0;
        eprintln!(
            "drive-bench parts: a sedan's file read {:.1} ms, a sedan read and spawned {:.1} ms",
            read * 1e3,
            spawn * 1e3
        );
        let t = std::time::Instant::now();
        let mut e = Episode::new(Piece::random(Kind::Lane, 1002), "sedan", &files, 0.0, 6);
        let made = t.elapsed().as_secs_f32();
        let t = std::time::Instant::now();
        let mut k = 0;
        while k < 100 {
            let (_, done) = e.step(&[0.0, 0.3, 0.0]);
            k += 1;
            if done {
                break;
            }
        }
        let dec = t.elapsed().as_secs_f32() / k as f32;
        let t = std::time::Instant::now();
        for _ in 0..100 {
            let _ = e.observe();
        }
        let obs = t.elapsed().as_secs_f32() / 100.0;
        eprintln!(
            "drive-bench parts: bare game {:.0} ms, a piece laid {:.0} ms, a step {:.2} ms, an episode made {:.0} ms, a decision {:.2} ms ({k}), an observation {:.3} ms",
            bare * 1e3,
            laid * 1e3,
            step * 1e3,
            made * 1e3,
            dec * 1e3,
            obs * 1e3
        );
    }
    // (`GYM_PURSUIT=1`: a few lines steering by the observation alone, on the measure's first
    // pieces: that the observation and the rewards make sense before anything learns from them)
    if std::env::var_os("GYM_PURSUIT").is_some() {
        let files = Files::read();
        for k in Kind::ALL {
            for seed in 1..=3u64 {
                let mut e = Episode::new(Piece::random(k, seed), "sedan", &files, 0.0, 6);
                let mut total = 0.0;
                loop {
                    let o = e.observe();
                    let b = e.base(&o);
                    let (r, done) = e.step(&b);
                    total += r;
                    if done {
                        break;
                    }
                }
                eprintln!(
                    "drive-bench pursuit {}: {:?} in {:.1} s, return {total:.1}, lane rms {:.2}, kerb {}",
                    e.piece.name(),
                    e.end,
                    e.tally.secs,
                    (e.tally.sq / e.tally.n.max(1) as f32).sqrt(),
                    e.tally.kerb_hits
                );
            }
        }
        return Ok(());
    }
    let threads = threads_for(usize::MAX);
    let n = threads * 2;
    let t0 = std::time::Instant::now();
    let ws = workers(n, threads, 6, false, 7);
    let _ = gather(&ws, n);
    let made = t0.elapsed().as_secs_f32();
    let start = std::time::Instant::now();
    let (mut decisions, mut episodes, mut r) = (0u64, 0u64, 0u32);
    while start.elapsed().as_secs_f32() < secs {
        r += 1;
        let acts: Vec<f32> = (0..n * ACT_LEN)
            .map(|k| {
                let x = (((k as u32 * 31 + r * 7) % 17) as f32 / 8.0) - 1.0;
                // (mostly gas, a little wheel: it gets somewhere)
                if k % ACT_LEN == 1 {
                    0.3 + 0.3 * x
                } else {
                    0.4 * x
                }
            })
            .collect();
        let rows = round(&ws, n, Some(&acts));
        decisions += n as u64;
        episodes += rows.iter().filter(|row| row[OBS_LEN + 1] > 0.5).count() as u64;
    }
    let took = start.elapsed().as_secs_f32();
    eprintln!(
        "drive-bench: {threads} threads, {n} envs, made in {made:.1} s; {:.0} decisions a second, {episodes} episodes in {took:.0} s",
        decisions as f32 / took
    );
    for w in &ws {
        let _ = w.to.send(Cmd::Quit);
    }
    Ok(())
}

/// The film's town (`PLAY_DRIVE_DEMO`): no town, only piece `p` at `at` as city parts the page
/// draws and the game makes solid: its ground a surface of dirt every 2 m, each road's carriageway
/// asphalt a hair over it (and a disc at each node), its kerbs concrete boxes.
pub(crate) fn demo_city(p: &Piece, at: Vec3) -> city::City {
    let mut parts = Vec::new();
    let y = |x: f32, z: f32| p.ground.at(x, z);
    // the ground: every 2 m over the piece's field
    let step = 2.0;
    let n = ((p.ground.n as f32 - 1.0) * roadgen::CELL / step).floor() as usize + 1;
    let o = p.ground.origin;
    let mut v = Vec::with_capacity(n * n);
    for k in 0..n {
        for i in 0..n {
            let (x, z) = (o.x + i as f32 * step, o.y + k as f32 * step);
            v.push([x + at.x, y(x, z) + at.y, z + at.z]);
        }
    }
    let mut t = Vec::new();
    for k in 0..n - 1 {
        for i in 0..n - 1 {
            let a = (k * n + i) as u32;
            let (b, c, d) = (a + 1, a + n as u32, a + n as u32 + 1);
            t.push([a, c, b]);
            t.push([b, c, d]);
        }
    }
    parts.push(city::Part::Surface {
        v,
        t,
        lift: 0.0,
        s: "dirt".into(),
    });
    // the carriageways, 2 m at a time along each edge, on the ground
    for (e, &half) in p.edges.iter().zip(&p.half) {
        let (a, b) = (p.nodes[e[0]], p.nodes[e[1]]);
        let d = (b - a).with_y(0.0);
        let len = d.length().max(0.01);
        let u = d / len;
        let r = roadgen::right_of(u);
        let segs = (len / 2.0).ceil().max(1.0) as usize;
        let mut v = Vec::new();
        let mut t = Vec::new();
        for k in 0..=segs {
            let c = a + u * (len * k as f32 / segs as f32);
            for side in [-1.0f32, 1.0] {
                let q = c + r * (half * side);
                v.push([q.x + at.x, y(q.x, q.z) + at.y + 0.03, q.z + at.z]);
            }
            if k > 0 {
                let i = (2 * k) as u32;
                t.push([i - 2, i - 1, i]);
                t.push([i - 1, i + 1, i]);
            }
        }
        parts.push(city::Part::Surface {
            v,
            t,
            lift: 0.0,
            s: "asphalt".into(),
        });
    }
    for (k, node) in p.nodes.iter().enumerate() {
        let half = p
            .edges
            .iter()
            .zip(&p.half)
            .filter(|(e, _)| e[0] == k || e[1] == k)
            .map(|(_, h)| *h)
            .fold(0.0, f32::max);
        let sides = 20;
        let mut v = vec![[
            node.x + at.x,
            y(node.x, node.z) + at.y + 0.03,
            node.z + at.z,
        ]];
        let mut t = Vec::new();
        for i in 0..sides {
            let ang = i as f32 / sides as f32 * std::f32::consts::TAU;
            let q = *node + Vec3::new(ang.cos(), 0.0, ang.sin()) * half;
            v.push([q.x + at.x, y(q.x, q.z) + at.y + 0.03, q.z + at.z]);
            let (a, b) = (1 + i as u32, 1 + ((i + 1) % sides) as u32);
            t.push([0, b, a]);
        }
        parts.push(city::Part::Surface {
            v,
            t,
            lift: 0.0,
            s: "asphalt".into(),
        });
    }
    for k in &p.kerbs {
        for w in k.windows(2) {
            let d = w[1] - w[0];
            let len = d.length();
            if len < 0.05 {
                continue;
            }
            let q = Quat::from_rotation_arc(Vec3::Z, d / len);
            let c = (w[0] + w[1]) / 2.0 + Vec3::Y * (roadgen::KERB_HIGH / 2.0) + at;
            parts.push(city::Part::Rbox {
                c: c.to_array(),
                h: [
                    roadgen::KERB_WIDE / 2.0,
                    roadgen::KERB_HIGH / 2.0 + 0.03,
                    len / 2.0 + 0.05,
                ],
                q: q.to_array(),
                s: "concrete".into(),
                skin: [0.0; 3],
            });
        }
    }
    let s = off_road(p) + at;
    city::City {
        streets: vec![-123.0, -41.0, 41.0, 123.0],
        parts,
        start: s.to_array(),
        ..Default::default()
    }
}

/// Where the film's page stands (its player, whom the road driver drives through, D-148's
/// addition): near the piece's start, 4 m clear of every carriageway and 3 m of every parked car
/// and block. The origin it stood on before lay in round-2's lane, and the cab ran it down.
pub(crate) fn off_road(p: &Piece) -> Vec3 {
    let xz = |v: Vec3| glam::Vec2::new(v.x, v.z);
    let clear = |q: glam::Vec2| {
        p.edges.iter().zip(&p.half).all(|(e, h)| {
            let (a, b) = (xz(p.nodes[e[0]]), xz(p.nodes[e[1]]));
            let ab = b - a;
            let t = ((q - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
            (a + ab * t).distance(q) > h + 4.0
        }) && p
            .parked
            .iter()
            .chain(&p.blocks)
            .all(|c| xz(c.at).distance(q) > 3.0)
    };
    let o = xz(p.start);
    for r in (6..=40).step_by(2) {
        for k in 0..24 {
            let a = k as f32 * std::f32::consts::TAU / 24.0;
            let q = o + glam::Vec2::new(a.cos(), a.sin()) * r as f32;
            if clear(q) {
                return Vec3::new(q.x, p.ground.at(q.x, q.y) + 0.05, q.y);
            }
        }
    }
    Vec3::new(o.x, p.ground.at(o.x, o.y) + 0.05, o.y)
}

/// The film's driver (`PLAY_DRIVE_DEMO=PIECE,MODEL,POLICY`, e.g. `turn-3,sedan,/path/best.gmpl`):
/// the piece laid at the town's middle in a town of its own (`demo_city`), its cars set down and
/// the vehicle at its start, driven by the policy each tick of the server's own game. The episode
/// keeps a stand-in game while the server's is out (`tick` swaps them for the decision).
pub(crate) struct Demo {
    ep: Episode,
    policy: lab::policy::Policy,
    /// `planned`: the road driver at the wheel, on the piece's roads, with the planner for a turn
    /// round or a kerb stop (D-201's phase 3), not a policy.
    road: Option<(crate::autodrive::Driver, crate::autodrive::Roads)>,
    residual: bool,
    command: crate::autodrive::Command,
    last: Option<([f32; 3], f32)>,
    ticks: u64,
    wait: u64,
    told: bool,
}

/// `PLAY_DRIVE_DEMO`'s piece, model and policy, if set.
pub(crate) fn demo_spec() -> Option<(Piece, &'static str, Option<lab::policy::Policy>)> {
    let v = std::env::var("PLAY_DRIVE_DEMO").ok()?;
    let mut it = v.split(',');
    let name = it.next()?;
    let (kind, seed) = name.rsplit_once('-')?;
    let piece = Piece::random(Kind::parse(kind)?, seed.parse().ok()?);
    let model = model_name(it.next().unwrap_or("sedan"));
    let which = it.next()?;
    if which == "planned" {
        return Some((piece, model, None));
    }
    let policy = lab::policy::Policy::load(std::path::Path::new(which)).ok()?;
    Some((piece, model, Some(policy)))
}

impl Demo {
    /// The film's game and its driver.
    pub(crate) fn game(
        seed: u32,
        piece: Piece,
        model: &'static str,
        policy: Option<lab::policy::Policy>,
    ) -> Result<(Game, Demo), Box<dyn std::error::Error>> {
        let planned = policy.is_none();
        let policy = policy.unwrap_or_else(|| lab::policy::Policy {
            obs_len: OBS_LEN,
            act_len: ACT_LEN,
            repeat: 6,
            ..Default::default()
        });
        let (lo, _) = piece.ground.range();
        let at = Vec3::new(0.0, -lo.min(0.0), 0.0);
        let g = Game::with_city(seed, &repo_root(), demo_city(&piece, at))?;
        let files = Files::read();
        let repeat = policy.repeat.max(1);
        let mut ep = Episode::in_game(
            g,
            &mut Slots::default(),
            piece,
            model,
            &files,
            0.0,
            repeat,
            false,
        );
        println!(
            "play: drive demo: {} in the {model}, slot {}, policy of {} inputs",
            ep.piece.name(),
            ep.slot,
            policy.obs_len
        );
        let road = planned.then(|| {
            use crate::autodrive::{Driver, Goal, Roads};
            let at = ep.laid.at;
            let p = &ep.piece;
            let mut r = Roads::default();
            for &n in &p.nodes {
                r.node(n + at);
            }
            for (e, h) in p.edges.iter().zip(&p.half) {
                r.join(e[0], e[1], *h);
            }
            r.patrolled = r.nodes.len();
            r.hilly = true;
            let lane_end = *p.lane(p.keep).last().unwrap() + at;
            // (the goals the game gives: a kerb stop, or a point behind it, which the road driver
            // turns round for itself)
            let goal = match (p.kind, ep.spot) {
                (Kind::Kerb, Some((spot, way))) => Goal::Park { at: spot, way },
                _ => Goal::To(lane_end),
            };
            let mut d = Driver::whole(
                goal,
                crate::cab::CRUISE,
                crate::cab::TOP,
                crate::cab::KEEP_RIGHT,
                crate::cab::CORNER,
                5,
            );
            let w = &ep.g.vehs[ep.slot].file.wheels;
            d.stop_short = ((w.wheelbase.max(0.5) / 2.0 - w.offset).abs() - 0.3).max(0.0);
            d.kerb_in = 1.3;
            // (`PLAY_CAB_PLANS=0`: the road driver as before, for a comparison)
            d.plans = std::env::var("PLAY_CAB_PLANS").map_or(true, |v| v != "0");
            (d, r)
        });
        let stand_in = Game::bare(1, 1);
        let game = std::mem::replace(&mut ep.g, stand_in);
        let residual = policy.mode == lab::policy::Mode::Residual;
        Ok((
            game,
            Demo {
                ep,
                policy,
                road,
                residual,
                command: Default::default(),
                last: None,
                ticks: 0,
                wait: 0,
                told: false,
            },
        ))
    }

    /// One tick of the server's game `g`, before its step: a decision every `repeat` ticks, the
    /// vehicle given it; once the episode has ended, braked where it stands.
    pub(crate) fn tick(&mut self, g: &mut Game) {
        // (it waits, braked, until someone has been on 3 s: the film's page joins late)
        if self.ticks == 0 {
            self.wait = if g.players.is_empty() {
                0
            } else {
                self.wait + 1
            };
            if self.wait < 180 {
                let hold = crate::autodrive::Command {
                    f: -1.0,
                    ..Default::default()
                };
                g.auto_command(self.ep.slot, hold);
                return;
            }
            println!("play: drive demo: {} sets off", self.ep.piece.name());
        }
        std::mem::swap(g, &mut self.ep.g);
        if self.ticks > 0 {
            self.ep.watch();
        }
        if self.ticks % self.ep.repeat as u64 == 0 {
            if let Some((a, s0)) = self.last
                && self.ep.end.is_none()
            {
                let _ = self.ep.after(&a, s0);
            }
            let a = if self.ep.end.is_some() {
                [0.0, -1.0, 0.0]
            } else if self.road.is_some() {
                [0.0, 0.0, 0.0]
            } else {
                let o = self.ep.observe();
                actions(self.ep.base(&o), &self.policy.act(&o), self.residual)
            };
            self.last = Some((a, self.ep.s));
            if self.road.is_none() || self.ep.end.is_some() {
                self.command = self.ep.command(&a);
            }
        }
        // (the road driver at the wheel every tick, till the piece is done; standing still a
        // while, or slow, is the road driver's own business in a film, not an end)
        if self.road.is_some() && matches!(self.ep.end, Some(End::Stuck | End::Time)) {
            self.ep.end = None;
            self.ep.still = 0.0;
            self.ep.limit = f32::INFINITY;
        }
        // (a film of the road driver shows what it does to the end, whatever the episode's
        // judge said)
        if let Some((mut d, roads)) = self.road.take() {
            self.command = self.ep.g.auto_drive(self.ep.slot, &mut d, &roads);
            self.road = Some((d, roads));
        }
        if let Some(e) = self.ep.end
            && !self.told
        {
            self.told = true;
            println!(
                "play: drive demo: {} ended {} at {:.1} s",
                self.ep.piece.name(),
                e.name(self.ep.piece.kind),
                self.ep.t
            );
        }
        let residual = self.last.map_or([0.0; 3], |l| l.0);
        if self.ep.end.is_some() || !self.ep.drive_tick(&residual) {
            self.ep.g.auto_command(self.ep.slot, self.command);
        }
        self.ep.t += DT;
        self.ticks += 1;
        std::mem::swap(g, &mut self.ep.g);
    }
}
