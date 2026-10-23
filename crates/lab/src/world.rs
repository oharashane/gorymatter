//! A world with a floor, as every scene wants it.

use oxijolt::{
    BodyError, BodyId, BodySettings, PhysicsWorld, RVec3, Shape, WorldError, WorldSettings,
};

pub const DT: f32 = 1.0 / 60.0;

pub fn new_world(workers: u32) -> Result<PhysicsWorld, WorldError> {
    PhysicsWorld::new(
        WorldSettings::default()
            .worker_threads(workers)
            .max_bodies(20_000)
            .max_body_pairs(1 << 17)
            .max_contact_constraints(1 << 16)
            .temp_allocator_size(64 * 1024 * 1024),
    )
}

/// A small world for one body on a floor, run on the calling thread alone: what a training
/// environment wants, many to a machine. Jolt starts no threads for it, and its answers are
/// the same as the thread pool's.
pub fn env_world() -> Result<PhysicsWorld, WorldError> {
    PhysicsWorld::new(
        WorldSettings::default()
            .single_threaded()
            .max_bodies(64)
            .max_body_pairs(1024)
            .max_contact_constraints(1024)
            .temp_allocator_size(8 * 1024 * 1024),
    )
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
