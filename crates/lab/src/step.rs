//! Scene 2: the humanoid climbs a step by placing a foot on it and pushing itself up. The
//! script only says which joint angles to aim for and when; whether the body rises is up to
//! contact, friction and the torque the motors are allowed.

use glam::Vec3;
use oxijolt::{Activation, JointTransform, SkeletonPose};

use crate::control::{self, Leg, Target};
use crate::humanoid::{self as h, State};
use crate::replay::{Kind, Recorder, colour};
use crate::world::{DT, block, floor, new_world};

/// Step height and where its front face stands, metres from the start.
pub const STEP_HEIGHT: f32 = 0.25;
pub const STEP_FRONT: f32 = 0.30;

/// One phase of the climb: when it ends (seconds) and the legs and trunk it aims for.
struct Phase {
    name: &'static str,
    until: f32,
    left: Leg,
    right: Leg,
    trunk: f32,
    /// Which feet carry the body, for the balance point.
    stance: (bool, bool),
    /// An extra shift of the balance point along Z, metres: leaning into the step.
    shift_z: f32,
    /// Whether the balance lean runs. It assumes both feet on one level, so it is off
    /// while one foot is on the step and the other on the floor.
    balance: bool,
}

fn deg(d: f32) -> f32 {
    d.to_radians()
}

fn phases() -> Vec<Phase> {
    let stand = Leg::default();
    let lifted = Leg {
        hip: deg(80.0),
        knee: deg(100.0),
        foot: 0.0,
        abduct: 0.0,
    };
    let reach = Leg {
        hip: deg(60.0),
        knee: deg(30.0),
        foot: 0.0,
        abduct: 0.0,
    };
    let planted = Leg {
        hip: deg(45.0),
        knee: deg(25.0),
        foot: 0.0,
        abduct: 0.0,
    };
    let pushing = Leg {
        hip: deg(-15.0),
        knee: deg(10.0),
        foot: deg(30.0),
        abduct: 0.0,
    };
    let climbing = Leg {
        hip: deg(10.0),
        knee: 0.0,
        foot: 0.0,
        abduct: 0.0,
    };
    let trailing = Leg {
        hip: deg(40.0),
        knee: deg(90.0),
        foot: 0.0,
        abduct: 0.0,
    };
    let p = |name, until, left, right, trunk, stance, shift_z, balance| Phase {
        name,
        until,
        left,
        right,
        trunk,
        stance,
        shift_z,
        balance,
    };
    vec![
        p(
            "Settle on both feet.",
            1.0,
            stand,
            stand,
            0.0,
            (true, true),
            0.0,
            true,
        ),
        // Weight onto the right foot, leaning a little into the step.
        p(
            "Weight onto the right foot.",
            1.6,
            stand,
            stand,
            0.0,
            (false, true),
            0.05,
            true,
        ),
        // Lift the left leg high; keep the mass forward so the reach does not tip the body back.
        p(
            "Lift the left leg: hip 80°, knee 100°.",
            2.1,
            lifted,
            stand,
            deg(5.0),
            (false, true),
            0.10,
            true,
        ),
        // Reach it forward over the step, mass over the toes.
        p(
            "Reach the foot forward over the step.",
            2.6,
            reach,
            stand,
            deg(10.0),
            (false, true),
            0.18,
            true,
        ),
        // Plant: the left foot comes down on the step, the trunk leans in. No balance lean from
        // here: the feet are on different levels.
        p(
            "Plant: the foot comes down on the step.",
            3.1,
            planted,
            stand,
            deg(20.0),
            (true, true),
            0.0,
            false,
        ),
        // Push: the left leg straightens, the right leg extends and its toe pushes off.
        p(
            "Push: the left leg straightens, the right toe pushes off.",
            4.3,
            climbing,
            pushing,
            deg(20.0),
            (true, false),
            0.0,
            false,
        ),
        // Bring the right leg up and forward.
        p(
            "Trailing leg up.",
            4.8,
            climbing,
            trailing,
            deg(10.0),
            (true, false),
            0.0,
            false,
        ),
        p(
            "Trailing leg forward.",
            5.3,
            climbing,
            reach,
            deg(10.0),
            (true, false),
            0.0,
            false,
        ),
        p("Stand.", 6.5, stand, stand, 0.0, (true, true), 0.0, true),
    ]
}

/// Linear blend of the previous phase into this one over `blend` seconds.
fn target_at(t: f32, phases: &[Phase], state: &State, blend: f32) -> Target {
    let mut index = phases.len() - 1;
    for (i, phase) in phases.iter().enumerate() {
        if t < phase.until {
            index = i;
            break;
        }
    }
    let phase = &phases[index];
    let start = if index == 0 {
        0.0
    } else {
        phases[index - 1].until
    };
    let f = ((t - start) / blend).clamp(0.0, 1.0);
    let (left, right, trunk) = if index == 0 {
        (phase.left, phase.right, phase.trunk)
    } else {
        let prev = &phases[index - 1];
        (
            prev.left.lerp(phase.left, f),
            prev.right.lerp(phase.right, f),
            prev.trunk + (phase.trunk - prev.trunk) * f,
        )
    };
    let support = control::feet_centre(state, phase.stance.0, phase.stance.1)
        + Vec3::new(0.0, 0.0, phase.shift_z);
    let mut target = Target::standing(support);
    target.kp = if phase.balance { 3.0 } else { 0.0 };
    target.kd = if phase.balance { 1.2 } else { 0.0 };
    target.left = left;
    target.right = right;
    target.trunk_pitch = trunk;
    target
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    for strength in [1.0f32, 1.5] {
        println!("muscle strength x{strength}:");
        attempt(strength, None)?;
    }
    println!("from a planted start (left foot already on the step):");
    push_up(1.0)?;
    Ok(())
}

/// Forward kinematics of the legs: part positions and rotations for `left` and `right`, the
/// pelvis at `pelvis` with rotation `pelvis_rot`; the other parts keep their bind offsets.
pub fn posed(pelvis: Vec3, pelvis_rot: glam::Quat, left: Leg, right: Leg) -> SkeletonPose {
    use glam::Quat;
    let mut rot = vec![Quat::IDENTITY; h::PART_COUNT];
    let mut pos = vec![Vec3::ZERO; h::PART_COUNT];
    for i in 0..h::PART_COUNT {
        rot[i] = pelvis_rot * h::bind_rotation(i);
        pos[i] = pelvis + pelvis_rot * h::PARTS[i].centre;
    }
    for (leg, side, thigh, shin, foot) in [
        (left, 1.0f32, h::THIGH_L, h::SHIN_L, h::FOOT_L),
        (right, -1.0, h::THIGH_R, h::SHIN_R, h::FOOT_R),
    ] {
        let abduct = Quat::from_rotation_z(leg.abduct * side);
        let r_thigh = pelvis_rot * abduct * Quat::from_rotation_x(-leg.hip);
        let r_shin = pelvis_rot * abduct * Quat::from_rotation_x(-leg.hip + leg.knee);
        let r_foot = Quat::from_rotation_x(leg.foot);
        let hip = pelvis + pelvis_rot * Vec3::new(0.09 * side, -0.11, 0.0);
        let knee = hip + r_thigh * Vec3::new(0.0, -0.39, 0.0);
        let ankle = knee + r_shin * Vec3::new(0.0, -0.36, 0.0);
        rot[thigh] = r_thigh;
        pos[thigh] = hip + r_thigh * Vec3::new(0.0, -0.195, 0.0);
        rot[shin] = r_shin;
        pos[shin] = knee + r_shin * Vec3::new(0.0, -0.19, 0.0);
        rot[foot] = r_foot;
        pos[foot] = ankle + r_foot * Vec3::new(0.0, -0.03, 0.04);
    }
    SkeletonPose {
        root_offset: pos[0].into(),
        joints: (0..h::PART_COUNT)
            .map(|i| JointTransform {
                translation: (pos[i] - pos[0]).into(),
                rotation: rot[i].into(),
            })
            .collect(),
    }
}

/// The step the climbs use: 2 m wide, 1 m deep, its front face at STEP_FRONT.
pub fn step_block(
    world: &mut oxijolt::PhysicsWorld,
) -> Result<oxijolt::BodyId, oxijolt::BodyError> {
    block(
        world,
        Vec3::new(1.0, STEP_HEIGHT / 2.0, 0.5),
        0.0,
        STEP_FRONT + 0.5,
    )
}

/// Whether `s` has climbed: pelvis up by most of the step, upright, both feet on it.
pub fn climbed(s: &State, pelvis_start: f32) -> (f32, bool) {
    let rise = s.pos[h::PELVIS].y - pelvis_start;
    let on_step = |foot: usize| s.pos[foot].z > STEP_FRONT && s.pos[foot].y > STEP_HEIGHT;
    let climbed =
        rise > STEP_HEIGHT * 0.8 && s.upright() > 0.85 && on_step(h::FOOT_L) && on_step(h::FOOT_R);
    (rise, climbed)
}

/// The body starts with its left foot on the step and its right leg straight on the floor,
/// then straightens the left leg while the right pushes. Does the leg lift the body?
fn push_up(strength: f32) -> Result<(), Box<dyn std::error::Error>> {
    let mut world = new_world(1)?;
    floor(&mut world)?;
    step_block(&mut world)?;
    let planted = Leg {
        hip: deg(45.0),
        knee: deg(25.0),
        foot: 0.0,
        abduct: 0.0,
    };
    let stand = Leg::default();
    // With the right leg straight the pelvis is 0.92 up; the bent left leg then puts its sole
    // exactly 0.25 up, 0.39 m ahead: on the step.
    let settings = h::settings(strength, true);
    let start = posed(
        Vec3::new(0.0, h::PELVIS_HEIGHT + 0.01, 0.0),
        glam::Quat::IDENTITY,
        planted,
        stand,
    );
    let id = world.create_ragdoll(&settings, Some(&start), Activation::Activate)?;
    let body = h::Body {
        id,
        parts: world.ragdoll(id)?.body_ids().to_vec(),
        spec: h::default_spec(),
    };

    let climbing = Leg {
        hip: deg(10.0),
        knee: 0.0,
        foot: 0.0,
        abduct: 0.0,
    };
    let pushing = Leg {
        hip: deg(-15.0),
        knee: deg(10.0),
        foot: deg(30.0),
        abduct: 0.0,
    };
    let mut pelvis_max = 0.0f32;
    for tick in 0..240 {
        let t = tick as f32 * DT;
        let state = State::read(&world, &body);
        // Hold for half a second, then straighten over a second.
        let f = ((t - 0.5) / 1.0).clamp(0.0, 1.0);
        let mut target = Target::standing(Vec3::ZERO);
        target.kp = 0.0;
        target.kd = 0.0;
        target.left = planted.lerp(climbing, f);
        target.right = stand.lerp(pushing, f);
        target.trunk_pitch = deg(20.0) * f;
        let desired = control::desired(&state, &target);
        control::drive(&mut world, &body, &state, &desired)?;
        assert!(world.step(DT)?.is_complete());
        let s = State::read(&world, &body);
        pelvis_max = pelvis_max.max(s.pos[h::PELVIS].y);
        if tick % 20 == 19 {
            println!(
                "  t {t:>4.2}: pelvis y {:.3} z {:.3} | foot L y {:.3} z {:.3} | foot R y {:.3} z {:.3} | upright {:.2}",
                s.pos[h::PELVIS].y,
                s.pos[h::PELVIS].z,
                s.pos[h::FOOT_L].y,
                s.pos[h::FOOT_L].z,
                s.pos[h::FOOT_R].y,
                s.pos[h::FOOT_R].z,
                s.upright()
            );
        }
    }
    let s = State::read(&world, &body);
    println!(
        "  result: pelvis peaked at {pelvis_max:.3} m (started 0.93, a full step up is 1.18), ends at {:.3}, upright {:.2}",
        s.pos[h::PELVIS].y,
        s.upright()
    );
    Ok(())
}

pub struct Outcome {
    pub rise: f32,
    pub peak: f32,
    pub climbed: bool,
}

/// The scripted attempt: fixed poses on a fixed clock. Prints a trace when not recording.
pub fn attempt(
    strength: f32,
    mut rec: Option<&mut Recorder>,
) -> Result<Outcome, Box<dyn std::error::Error>> {
    let mut world = new_world(1)?;
    floor(&mut world)?;
    let step = step_block(&mut world)?;
    let settings = h::settings(strength, true);
    let body = h::spawn(&mut world, &settings, Vec3::ZERO, 0.0)?;
    if let Some(rec) = rec.as_deref_mut() {
        rec.fixed(
            &world,
            step,
            Kind::Box,
            [1.0, STEP_HEIGHT / 2.0, 0.5],
            colour::BLOCK,
        );
        rec.humanoid(&body, colour::JACKET);
    }
    let phases = phases();

    let mut pelvis_start = 0.0;
    let mut pelvis_peak = f32::MIN;
    let ticks = (6.5 / DT) as usize;
    let mut last_phase = usize::MAX;
    for tick in 0..ticks {
        let t = tick as f32 * DT;
        let state = State::read(&world, &body);
        if tick == 59 {
            pelvis_start = state.pos[h::PELVIS].y;
        }
        if tick >= 60 {
            pelvis_peak = pelvis_peak.max(state.pos[h::PELVIS].y - pelvis_start);
        }
        let target = target_at(t, &phases, &state, 0.25);
        let desired = control::desired(&state, &target);
        control::drive(&mut world, &body, &state, &desired)?;
        if let Some(rec) = rec.as_deref_mut() {
            rec.capture(&world);
        }
        assert!(world.step(DT)?.is_complete());

        let phase = phases
            .iter()
            .position(|p| t < p.until)
            .unwrap_or(phases.len() - 1);
        if phase != last_phase {
            if let Some(rec) = rec.as_deref_mut() {
                rec.caption(t, phases[phase].name);
            }
        }
        if (phase != last_phase || tick % 30 == 0) && rec.is_none() {
            let s = State::read(&world, &body);
            println!(
                "t {t:>4.2} phase {phase}: pelvis y {:.3} z {:.3} | foot L y {:.3} z {:.3} | foot R y {:.3} z {:.3} | upright {:.2}",
                s.pos[h::PELVIS].y,
                s.pos[h::PELVIS].z,
                s.pos[h::FOOT_L].y,
                s.pos[h::FOOT_L].z,
                s.pos[h::FOOT_R].y,
                s.pos[h::FOOT_R].z,
                s.upright()
            );
        }
        last_phase = phase;
    }
    let s = State::read(&world, &body);
    let (rise, climbed) = climbed(&s, pelvis_start);
    let verdict = if climbed {
        format!("Pelvis rose {rise:.2} m of {STEP_HEIGHT}: climbed.")
    } else {
        format!(
            "The pelvis rose {pelvis_peak:.2} m at most of the {STEP_HEIGHT} needed{}. Straightening a leg whose foot is ahead of the body pushes the body back off it.",
            if s.upright() < 0.5 {
                " and the body ended on the floor"
            } else {
                ""
            }
        )
    };
    if let Some(rec) = rec.as_deref_mut() {
        rec.caption(5.4, verdict.clone());
    } else {
        println!("result: {verdict} upright {:.2}", s.upright());
    }
    Ok(Outcome {
        rise,
        peak: pelvis_peak,
        climbed,
    })
}
