//! A world with a floor, as every scene wants it.

use oxijolt::{
    BodyError, BodyId, BodySettings, PhysicsWorld, RVec3, Shape, WorldError, WorldSettings,
};

pub const DT: f32 = 1.0 / 60.0;

pub fn new_world(workers: u32) -> Result<PhysicsWorld, WorldError> {
    let (velocity_steps, position_steps) = solver_steps();
    PhysicsWorld::new(
        with_workers(WorldSettings::default(), workers)
            .max_bodies(20_000)
            .max_body_pairs(1 << 17)
            .max_contact_constraints(1 << 16)
            .temp_allocator_size(64 * 1024 * 1024)
            .velocity_steps(velocity_steps)
            .position_steps(position_steps),
    )
}

/// Which threads run a step's jobs besides the stepping thread (D-68): a pool of our own
/// (`jobs::Pool`, `workers` threads) through oxijolt's caller job system, which holds back the
/// jobs a job queues so that Jolt 5.6.0's barrier cannot end a step early (and a later step
/// never). `LAB_JOBS=jolt` picks Jolt's `JobSystemThreadPool` and `single` the stepping thread
/// alone, for a comparison.
pub fn with_workers(settings: WorldSettings, workers: u32) -> WorldSettings {
    match std::env::var("LAB_JOBS").as_deref() {
        Ok("jolt") => settings.worker_threads(workers),
        Ok("single") => settings.single_threaded(),
        _ => settings.job_system(crate::jobs::pool(workers)),
    }
}

/// A small world for one body on a floor, run on the calling thread alone: what a training
/// environment wants, many to a machine. Jolt starts no threads for it, and its answers are
/// the same as the thread pool's.
pub fn env_world() -> Result<PhysicsWorld, WorldError> {
    let (velocity_steps, position_steps) = solver_steps();
    PhysicsWorld::new(
        WorldSettings::default()
            .single_threaded()
            .max_bodies(64)
            .max_body_pairs(1024)
            .max_contact_constraints(1024)
            .temp_allocator_size(8 * 1024 * 1024)
            .velocity_steps(velocity_steps)
            .position_steps(position_steps),
    )
}

/// The solver's velocity and position iterations per step. Jolt's defaults are 10 and 2, at
/// which a motor-driven joint overshoots its limit by up to 20 degrees (`lab wiggle`); at 20
/// and 4 it stays within a few, for a quarter more per step (D-09). `LAB_STEPS=v,p`
/// overrides them for a measurement.
pub fn solver_steps() -> (u32, u32) {
    std::env::var("LAB_STEPS")
        .ok()
        .and_then(|s| {
            let (v, p) = s.split_once(',')?;
            Some((v.trim().parse().ok()?, p.trim().parse().ok()?))
        })
        .unwrap_or((20, 4))
}

/// A 200 m square floor whose top is at y = 0.
pub fn floor(world: &mut PhysicsWorld) -> Result<BodyId, BodyError> {
    let shape = Shape::new_box(oxijolt::Vec3::new(100.0, 0.5, 100.0)).expect("a box");
    world.create_body(
        &shape,
        &BodySettings::new_static()
            .position(RVec3::new(0.0, -0.5, 0.0))
            .friction(0.9),
    )
}

/// The 200 m floor tilted by `turn` about the origin (D-186's addition: a slope, its top through
/// the origin where the body stands); `Quat::IDENTITY` is `floor`.
pub fn floor_turned(world: &mut PhysicsWorld, turn: glam::Quat) -> Result<BodyId, BodyError> {
    let shape = Shape::new_box(oxijolt::Vec3::new(100.0, 0.5, 100.0)).expect("a box");
    let c = turn * glam::Vec3::new(0.0, -0.5, 0.0);
    world.create_body(
        &shape,
        &BodySettings::new_static()
            .position(RVec3::new(c.x, c.y, c.z))
            .rotation(turn.into())
            .friction(0.9),
    )
}

/// A static box standing on the floor tilted by `turn` (as `floor_turned`), centred at (x, z) of
/// the floor's own frame.
pub fn block_turned(
    world: &mut PhysicsWorld,
    half: glam::Vec3,
    x: f32,
    z: f32,
    turn: glam::Quat,
) -> Result<BodyId, BodyError> {
    let shape = Shape::new_box(half.into()).expect("a box");
    let c = turn * glam::Vec3::new(x, half.y, z);
    world.create_body(
        &shape,
        &BodySettings::new_static()
            .position(RVec3::new(c.x, c.y, c.z))
            .rotation(turn.into())
            .friction(0.9),
    )
}

/// A static box whose bottom sits on the floor, centred at (x, z).
pub fn block(
    world: &mut PhysicsWorld,
    half: glam::Vec3,
    x: f32,
    z: f32,
) -> Result<BodyId, BodyError> {
    let shape = Shape::new_box(half.into()).expect("a box");
    world.create_body(
        &shape,
        &BodySettings::new_static()
            .position(RVec3::new(x, half.y, z))
            .friction(0.9),
    )
}
