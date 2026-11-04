//! Steps many worlds at once, each with its own job threads, to find a step that never
//! finishes (D-68). Each world is the game's kind (`vehicle::new_world`): a floor, a pile of
//! boxes that never sleep and is dropped again every few seconds, two ragdolls and a sedan
//! driving circles through it all; optionally swept boxes (`ccd`), soft cubes (`soft=N`),
//! spiders of the game's build walking circles (`spiders=N`), parked cars (`parked=N`), fast
//! swept balls fired into the pile (`shots`) and parked v2 jeeps with their bonnets of sheet
//! metal (`sheets=N`), the world built again every `churn=N` steps. A watchdog reports a world
//! whose step has not returned for `stall` seconds.
//!
//! `cargo run --release -p gmat --example job_stress -- [worlds=24] [workers=4] [secs=60]
//! [stall=5] [boxes=150] [ccd] [soft=0] [spiders=0] [parked=0] [shots] [sheets=0] [churn=0]
//! [abort]`, from the repository's root; the job system is `LAB_JOBS`'s
//! (`lab::world::with_workers`: ours, or `jolt`). With `abort` the first stall writes the
//! stalled world's thread id to `train/runs/stall-tid.txt` and aborts, so that gdb, as its
//! parent, stops there with every thread as it was. Keep it to a share of the machine:
//! `taskset`, or a CPU quota (`systemd-run --user --scope -p CPUQuota=800%`). The race of D-68
//! is a few instructions wide: this harness has never hit it on Jolt's own build unaided.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use glam::{Quat, Vec3};
use oxijolt::{
    Activation, BodyId, BodySettings, DriverInput, MotionQuality, PhysicsWorld, RVec3, Shape,
    SoftBodySettings,
};

use gmat::vehicle;
use lab::replay::Recorder;
use lab::world::{DT, floor};

struct Watch {
    steps: AtomicU64,
    /// nanoseconds since the start when the last step returned (or the world was built)
    last: AtomicU64,
    stuck: AtomicBool,
    tid: AtomicU64,
}

fn arg<T: std::str::FromStr>(args: &[String], name: &str, default: T) -> T {
    args.iter()
        .find_map(|a| a.strip_prefix(&format!("{name}=")))
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

/// A small deterministic generator for the pile's sizes and places.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 40) as f32) / ((1u64 << 24) as f32)
    }
}

/// Puts the pile back up in the air over (cx, cz), each box awake and still.
fn drop_pile(world: &mut PhysicsWorld, boxes: &[BodyId], cx: f32, cz: f32, rng: &mut Lcg) {
    for (i, &b) in boxes.iter().enumerate() {
        let (layer, k) = (i / 16, i % 16);
        let x = cx + (k % 4) as f32 * 0.9 - 1.35 + rng.next() * 0.2;
        let z = cz + (k / 4) as f32 * 0.9 - 1.35 + rng.next() * 0.2;
        let y = 1.0 + layer as f32 * 0.9;
        let q = Quat::from_rotation_y(rng.next() * 3.0) * Quat::from_rotation_x(rng.next());
        if let Ok(mut body) = world.body_mut(b) {
            let _ = body.set_position_and_rotation(
                RVec3::new(x as _, y as _, z as _),
                q.into(),
                Activation::Activate,
            );
            let _ = body.set_linear_velocity(Vec3::new(0.0, -1.0, 0.0).into());
        }
    }
}

#[derive(Clone, Copy)]
struct Scene {
    workers: u32,
    boxes: usize,
    /// boxes swept (`LinearCast`), as the game's loose things are
    ccd: bool,
    /// soft cubes
    soft: usize,
    /// steps a world lives before it is dropped and built again (0: for good)
    churn: u64,
    /// spiders of the game's build (`Build::GAIT`, whose hinges ask Jolt for 120 velocity
    /// and 24 position iterations), walking circles on gmgof's walk
    spiders: usize,
    /// parked cars (vehicles are step listeners; more than 8 make more than one job of them)
    parked: usize,
    /// swept balls fired into the pile every few steps (continuous collision jobs)
    shots: bool,
    /// parked v2 jeeps, each with its bonnet of sheet metal (a soft body, D-32), tended every
    /// step as the game does
    sheets: usize,
}

fn run_world(i: usize, scene: Scene, watch: Arc<Watch>, start: Instant, stop: Arc<AtomicBool>) {
    let mut n = 0u64;
    let mut round = 0u64;
    while !stop.load(Ordering::Relaxed) {
        build_and_step(i, round, scene, &watch, start, &stop, &mut n);
        round += 1;
    }
}

fn build_and_step(
    i: usize,
    round: u64,
    scene: Scene,
    watch: &Watch,
    start: Instant,
    stop: &AtomicBool,
    n: &mut u64,
) {
    let (workers, nboxes) = (scene.workers, scene.boxes);
    if let Ok(link) = std::fs::read_link("/proc/thread-self") {
        let tid = link
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.parse().ok());
        watch.tid.store(tid.unwrap_or(0), Ordering::Relaxed);
    }
    let mut world = vehicle::new_world(workers).expect("a world");
    floor(&mut world).expect("a floor");
    let mut rng = Lcg(0x9e37_79b9 ^ i as u64 ^ (round << 20));
    let mut boxes = Vec::with_capacity(nboxes);
    for _ in 0..nboxes {
        let half = oxijolt::Vec3::new(
            0.2 + rng.next() * 0.2,
            0.2 + rng.next() * 0.2,
            0.2 + rng.next() * 0.2,
        );
        let shape = Shape::new_box(half).expect("a box");
        let id = world
            .create_body(
                &shape,
                &BodySettings::new_dynamic()
                    .position(RVec3::new(0.0, 50.0, 0.0))
                    .motion_quality(if scene.ccd {
                        MotionQuality::LinearCast
                    } else {
                        MotionQuality::Discrete
                    })
                    .allow_sleeping(false),
            )
            .expect("a box");
        boxes.push(id);
    }
    drop_pile(&mut world, &boxes, 0.0, 0.0, &mut rng);
    let settings = lab::humanoid::settings(1.0, false);
    for k in 0..2 {
        let at = Vec3::new(-2.0 + 4.0 * k as f32, 0.0, 4.0);
        lab::humanoid::spawn(&mut world, &settings, at, 0.0).expect("a ragdoll");
    }
    if scene.soft > 0 {
        let (shared, _) = lab::soft::cube(1.0e-5).expect("a soft cube");
        for k in 0..scene.soft {
            world
                .create_soft_body(
                    &shared,
                    &SoftBodySettings::default()
                        .position(RVec3::new(6.0, 1.5 + 2.0 * k as f32, 0.0))
                        .num_iterations(8)
                        .friction(0.6),
                )
                .expect("a soft cube");
        }
    }
    let build = lab::spider::Build::GAIT;
    let mut spiders = Vec::new();
    for k in 0..scene.spiders {
        let at = Vec3::new(
            -8.0 + 16.0 * (k % 2) as f32,
            0.0,
            8.0 + 6.0 * (k / 2) as f32,
        );
        let s = lab::spider::Spider::spawn(&mut world, at, 0.0, 100 + k as u32, &build)
            .expect("a spider");
        spiders.push((s, lab::spider_gait::Gait::new(&build)));
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let file = vehicle::load(&root.join("vehicles/sedan.toml")).expect("the sedan");
    let mut rec = Recorder::new(DT, 0.01);
    let kinds = ["sedan", "police", "jeep", "cyber", "dually"];
    for k in 0..scene.parked {
        let f = vehicle::load(&root.join(format!("vehicles/{}.toml", kinds[k % kinds.len()])))
            .expect("a car");
        let mut parked = vehicle::spawn(
            &mut world,
            &mut rec,
            &f,
            10 + k as u32,
            Vec3::new(
                -30.0 + 6.0 * (k % 10) as f32,
                0.0,
                20.0 + 8.0 * (k / 10) as f32,
            ),
            0.0,
            false,
        )
        .expect("a parked car");
        parked.set_input(
            &mut world,
            DriverInput {
                forward: 0.0,
                right: 0.0,
                brake: 0.0,
                hand_brake: 1.0,
            },
        );
    }
    let mut tended = Vec::new();
    if scene.sheets > 0 {
        let f = vehicle::load(&root.join("vehicles/jeep2.toml")).expect("the v2 jeep");
        for k in 0..scene.sheets {
            let jeep = vehicle::spawn(
                &mut world,
                &mut rec,
                &f,
                40 + k as u32,
                Vec3::new(
                    -30.0 + 6.0 * (k % 10) as f32,
                    0.0,
                    -25.0 - 8.0 * (k / 10) as f32,
                ),
                180.0,
                false,
            )
            .expect("a v2 jeep");
            tended.push(jeep);
        }
    }
    let ball = Shape::new_sphere(0.05).expect("a ball");
    let mut shots: Vec<BodyId> = Vec::new();
    let mut car = vehicle::spawn(
        &mut world,
        &mut rec,
        &file,
        1,
        Vec3::new(0.0, 0.0, -12.0),
        90.0,
        false,
    )
    .expect("a sedan");
    car.set_input(
        &mut world,
        DriverInput {
            forward: 1.0,
            right: 0.6,
            brake: 0.0,
            hand_brake: 0.0,
        },
    );
    watch
        .last
        .store(start.elapsed().as_nanos() as u64, Ordering::Relaxed);
    let mut k = 0u64;
    while !stop.load(Ordering::Relaxed) && (scene.churn == 0 || k < scene.churn) {
        for jeep in tended.iter_mut() {
            jeep.tend_sheets(&mut world, DT);
        }
        for (s, gait) in spiders.iter_mut() {
            let rot = s.torso_state(&world).1;
            let dir = Quat::from_rotation_y(0.4) * (rot * Vec3::Z);
            lab::spider::drive(&mut world, s, gait, dir, 1.0, &[], 0.0);
        }
        if let Err(e) = world.step(DT) {
            eprintln!("world {i}: step: {e}");
        }
        for (_, gait) in spiders.iter_mut() {
            gait.advance(DT);
        }
        *n += 1;
        k += 1;
        watch.steps.store(*n, Ordering::Relaxed);
        watch
            .last
            .store(start.elapsed().as_nanos() as u64, Ordering::Relaxed);
        if scene.shots && k % 6 == 0 {
            if shots.len() >= 40 {
                let old = shots.remove(0);
                let _ = world.remove_body(old);
            }
            let from = Vec3::new(rng.next() * 8.0 - 4.0, 1.5, -15.0);
            let to = Vec3::new(rng.next() * 3.0 - 1.5, 0.5 + rng.next(), 0.0);
            if let Ok(id) = world.create_body(
                &ball,
                &BodySettings::new_dynamic()
                    .position(RVec3::new(from.x, from.y, from.z))
                    .linear_velocity(((to - from).normalize() * 300.0).into())
                    .motion_quality(MotionQuality::LinearCast)
                    .mass(0.01),
            ) {
                shots.push(id);
            }
        }
        if k % 240 == 0 {
            let (cx, cz) = (rng.next() * 6.0 - 3.0, rng.next() * 6.0 - 3.0);
            drop_pile(&mut world, &boxes, cx, cz, &mut rng);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let worlds: usize = arg(&args, "worlds", 24);
    let workers: u32 = arg(&args, "workers", 4);
    let secs: f64 = arg(&args, "secs", 60.0);
    let stall: f64 = arg(&args, "stall", 5.0);
    let nboxes: usize = arg(&args, "boxes", 150);
    let abort = args.iter().any(|a| a == "abort");
    let scene = Scene {
        workers,
        boxes: nboxes,
        ccd: args.iter().any(|a| a == "ccd"),
        soft: arg(&args, "soft", 0),
        churn: arg(&args, "churn", 0),
        spiders: arg(&args, "spiders", 0),
        parked: arg(&args, "parked", 0),
        shots: args.iter().any(|a| a == "shots"),
        sheets: arg(&args, "sheets", 0),
    };
    let jobs = std::env::var("LAB_JOBS").unwrap_or_else(|_| "pool".into());
    eprintln!(
        "job_stress: {worlds} worlds, {workers} workers each ({jobs}), {nboxes} boxes, {secs} s, a stall at {stall} s; {}",
        args.join(" ")
    );
    let start = Instant::now();
    let stop = Arc::new(AtomicBool::new(false));
    let watches: Vec<Arc<Watch>> = (0..worlds)
        .map(|_| {
            Arc::new(Watch {
                steps: AtomicU64::new(0),
                last: AtomicU64::new(u64::MAX),
                stuck: AtomicBool::new(false),
                tid: AtomicU64::new(0),
            })
        })
        .collect();
    for (i, w) in watches.iter().enumerate() {
        let (w, stop) = (Arc::clone(w), Arc::clone(&stop));
        std::thread::Builder::new()
            .name(format!("world {i}"))
            .spawn(move || run_world(i, scene, w, start, stop))
            .expect("a world thread");
    }
    let total = |ws: &[Arc<Watch>]| {
        ws.iter()
            .map(|w| w.steps.load(Ordering::Relaxed))
            .sum::<u64>()
    };
    let mut next_report = 30.0;
    let mut stuck = 0usize;
    loop {
        std::thread::sleep(Duration::from_millis(50));
        let now = start.elapsed();
        for (i, w) in watches.iter().enumerate() {
            let last = w.last.load(Ordering::Relaxed);
            if last == u64::MAX || w.stuck.load(Ordering::Relaxed) {
                continue;
            }
            let quiet = now.as_secs_f64() - last as f64 * 1e-9;
            if quiet > stall {
                w.stuck.store(true, Ordering::Relaxed);
                stuck += 1;
                eprintln!(
                    "STALL world {i} (thread {}): no step for {quiet:.1} s, after {} steps; {} steps in all, {:.1} s in",
                    w.tid.load(Ordering::Relaxed),
                    w.steps.load(Ordering::Relaxed),
                    total(&watches),
                    now.as_secs_f64()
                );
                if abort {
                    // for gdb's script: which thread to look at
                    let _ = std::fs::write(
                        "train/runs/stall-tid.txt",
                        w.tid.load(Ordering::Relaxed).to_string(),
                    );
                    std::process::abort();
                }
            }
        }
        let t = now.as_secs_f64();
        if t >= next_report {
            next_report += 30.0;
            let steps = total(&watches);
            eprintln!(
                "{t:.0} s: {steps} steps ({:.0} a second), {stuck} worlds stalled",
                steps as f64 / t
            );
        }
        if t >= secs {
            break;
        }
    }
    stop.store(true, Ordering::Relaxed);
    let t = start.elapsed().as_secs_f64();
    let steps = total(&watches);
    println!(
        "RESULT jobs={jobs} [{}] secs={t:.1} steps={steps} stalled={stuck} per_million_steps={:.3} per_minute={:.4}",
        args.join(" "),
        stuck as f64 * 1e6 / steps.max(1) as f64,
        stuck as f64 * 60.0 / t
    );
    // a stalled world's thread never returns; leave without joining
    std::process::exit(0);
}
