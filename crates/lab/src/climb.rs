//! Scene 2b: climbing the step with a closed-loop controller. A foot is placed where it is
//! aimed, the pelvis is carried over it, and each leg's shape comes from inverse kinematics
//! every tick, from where the body actually is. The body still moves only by the torque its
//! motors may use and the contact its feet make; nothing here sets a position.
//!
//! The plan has six phases. Settle on both feet; shift the weight over the right foot; swing
//! the left foot onto the step along an arc; transfer the pelvis forward and up over that
//! foot while both legs push against where their feet are; swing the trailing foot up beside
//! the first; stand. Phases end on conditions (a foot planted, a path finished), with timeouts.

use glam::{Quat, Vec3};

use crate::control::{self, Leg, Target};
use crate::humanoid::{self as h, State};
use crate::replay::{Kind, Recorder, colour};
use crate::step::{STEP_FRONT, STEP_HEIGHT, climbed, step_block};
use crate::world::{DT, floor, new_world};

pub const THIGH: f32 = 0.39;
pub const SHIN: f32 = 0.36;
/// The ankle joint sits this far over the sole, and this far below and out from the pelvis.
pub const ANKLE_HEIGHT: f32 = 0.06;
const HIP_DOWN: f32 = 0.11;
const HIP_OUT: f32 = 0.09;

/// The shape of a leg whose hip is at `hip` and whose ankle should be at `ankle`, both in
/// the frame its rotations are then built in; `side` is +1 left, -1 right. Reach is clamped
/// a centimetre short of straight, so an unreachable target gives a straight leg aimed at it.
pub fn ik(hip: Vec3, ankle: Vec3, side: f32) -> Leg {
    let d = ankle - hip;
    // Tilt in the frontal plane: the rotation about Z that brings the leg into the plane it
    // swings in. Positive X is the body's left.
    let tilt = d.x.atan2(-d.y);
    let down = -d.x * tilt.sin() + d.y * tilt.cos();
    let forward = d.z;
    // Reach between the knee's 2.4 rad limit (0.28 m) and a centimetre short of straight.
    let r = (down * down + forward * forward)
        .sqrt()
        .clamp(0.28, THIGH + SHIN - 0.01);
    let line = forward.atan2(-down);
    let cos_a = ((THIGH * THIGH + r * r - SHIN * SHIN) / (2.0 * THIGH * r)).clamp(-1.0, 1.0);
    let cos_b = ((THIGH * THIGH + SHIN * SHIN - r * r) / (2.0 * THIGH * SHIN)).clamp(-1.0, 1.0);
    Leg {
        hip: line + cos_a.acos(),
        knee: std::f32::consts::PI - cos_b.acos(),
        foot: 0.0,
        abduct: tilt * side,
    }
}

/// Where the ankle lands for `leg` with its hip at `hip`, in the leg's frame: the forward
/// kinematics `ik` inverts.
pub fn fk_ankle(hip: Vec3, leg: Leg, side: f32) -> Vec3 {
    let abduct = Quat::from_rotation_z(leg.abduct * side);
    let thigh = abduct * Quat::from_rotation_x(-leg.hip);
    let shin = abduct * Quat::from_rotation_x(-leg.hip + leg.knee);
    let knee = hip + thigh * Vec3::new(0.0, -THIGH, 0.0);
    knee + shin * Vec3::new(0.0, -SHIN, 0.0)
}

/// The hip joint's offset from the pelvis origin, in the body's frame.
fn hip_offset(side: f32) -> Vec3 {
    Vec3::new(HIP_OUT * side, -HIP_DOWN, 0.0)
}

/// Smooth step from 0 to 1.
fn smooth(s: f32) -> f32 {
    let s = s.clamp(0.0, 1.0);
    s * s * (3.0 - 2.0 * s)
}

/// A swing arc for an ankle from `from` to `to` at progress `s`: the lift comes first and
/// the forward travel is delayed, so the toe clears the step's edge.
fn arc(from: Vec3, to: Vec3, lift: f32, s: f32) -> Vec3 {
    let up = smooth(s);
    let along = smooth((s - 0.15) / 0.85);
    Vec3::new(
        from.x + (to.x - from.x) * along,
        from.y + (to.y - from.y) * up + lift * (std::f32::consts::PI * s.clamp(0.0, 1.0)).sin(),
        from.z + (to.z - from.z) * along,
    )
}

/// What the climb is tuned by.
#[derive(Clone, Copy, Debug)]
pub struct Plan {
    /// The ankle's swing cone, a body parameter the climb needs more of than standing does.
    pub ankle_cone: f32,
    /// Where the pelvis is put over the stance foot's ankle while the other swings, metres
    /// toward the body's left (so negative moves it over the right foot).
    pub over_foot: f32,
    /// Pelvis height while standing on one leg, below full extension so the leg can reach.
    pub hold_height: f32,
    /// How long the weight shift takes, seconds.
    pub shift_time: f32,
    /// Feedback against the pelvis's velocity: seconds of travel the target is pulled back.
    pub pelvis_damping: f32,
    /// The most the feedback may move the pelvis target, metres.
    pub aim_clamp: f32,
    /// How far the trailing foot may pivot onto its toe during the push-off, radians.
    pub toe: f32,
    /// The frontal hip strategy: trunk roll per metre the centre of mass is off the stance
    /// foot sideways, and per metre per second it drifts.
    pub roll_gain: f32,
    pub roll_damping: f32,
    pub swing_time: f32,
    /// Peak of the swing arc over the straight line, metres.
    pub lift: f32,
    /// How far the step foot's ankle is placed past the step's front, metres.
    pub onto: f32,
    /// How far in from its hip the step foot is placed, metres, so the body can stand on it.
    pub foot_in: f32,
    /// Where the pelvis is aimed sideways relative to the step foot's ankle while the body
    /// stands on it, metres toward the body's left.
    pub over_left: f32,
    /// The push-off: the pelvis lunges forward in a crouch to a point `via_back` behind the
    /// step foot's ankle at `via_height`, over `push_time` seconds, with the trailing leg
    /// pushing; then it rises over `rise_time` to the end point while the trailing foot
    /// swings up. The trailing leg is released at the via point.
    pub push_time: f32,
    pub via_height: f32,
    pub via_back: f32,
    pub rise_time: f32,
    /// Pelvis height over the floor at the end of the transfer.
    pub end_height: f32,
    /// Forward pitch of the pelvis through the transfer, radians.
    pub pelvis_pitch: f32,
    /// How far the pelvis sits over the step foot's ankle at the end of the transfer, metres
    /// forward.
    pub end_over: f32,
    /// Feedback on the pelvis target: the target is pushed further by this fraction of the
    /// pelvis's lag behind it.
    pub pelvis_gain: f32,
    /// Trunk pitch during the transfer, radians forward.
    pub trunk: f32,
    pub trail_time: f32,
    /// How long the final rise to standing takes, seconds.
    pub stand_time: f32,
}

impl Default for Plan {
    fn default() -> Self {
        Plan {
            ankle_cone: h::ANKLE_CONE,
            over_foot: 0.02,
            hold_height: 0.88,
            shift_time: 1.0,
            pelvis_damping: 0.25,
            aim_clamp: 0.08,
            toe: 0.4,
            roll_gain: 3.0,
            roll_damping: 0.6,
            swing_time: 0.5,
            lift: 0.2,
            onto: 0.14,
            foot_in: 0.06,
            over_left: 0.03,
            push_time: 0.5,
            via_height: 0.877,
            via_back: 0.2,
            rise_time: 0.8,
            pelvis_pitch: 0.2,
            end_height: 1.14,
            end_over: 0.0,
            pelvis_gain: 0.3,
            trunk: 0.4,
            trail_time: 0.6,
            stand_time: 0.8,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Settle,
    Shift,
    Swing,
    Transfer,
    Trail,
    Rise,
    Stand,
}

impl Phase {
    fn name(self) -> &'static str {
        match self {
            Phase::Settle => "Settle on both feet.",
            Phase::Shift => "Weight over the right foot.",
            Phase::Swing => "The left foot is aimed at a point on the step and swung there.",
            Phase::Transfer => {
                "Push-off: both legs push the pelvis forward and up, from where the feet actually are."
            }
            Phase::Trail => {
                "The step leg carries the pelvis on over its foot while the trailing foot swings up beside it."
            }
            Phase::Rise => "Both feet on the step: the legs straighten together.",
            Phase::Stand => "Stand.",
        }
    }
}

pub struct Outcome {
    pub rise: f32,
    pub peak: f32,
    pub climbed: bool,
    pub upright: f32,
    pub left_slip: f32,
    pub phases: Vec<(f32, Phase)>,
}

/// World orientations of a leg's parts for `leg`, built in `frame` (the feet stay level in
/// `heading`).
fn leg_orientations(frame: Quat, heading: Quat, leg: Leg, side: f32) -> (Quat, Quat, Quat) {
    let (thigh, shin, foot) = control::leg_rotations(leg, side);
    (frame * thigh, frame * shin, heading * foot)
}

/// Runs the climb with `plan`; records it when a recorder is given; prints a trace when
/// `verbose`.
pub fn attempt(
    plan: &Plan,
    mut rec: Option<&mut Recorder>,
    verbose: bool,
) -> Result<Outcome, Box<dyn std::error::Error>> {
    let mut world = new_world(1)?;
    floor(&mut world)?;
    let step = step_block(&mut world)?;
    let settings = h::settings_with(1.0, true, plan.ankle_cone);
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

    if let Some(rec) = rec.as_deref_mut() {
        rec.caption(0.0, Phase::Settle.name());
    }
    let step_top = STEP_HEIGHT;
    let mut phase = Phase::Settle;
    let mut phase_start = 0.0f32;
    let mut phases = vec![(0.0, Phase::Settle)];
    // Targets fixed at phase changes.
    let mut pelvis_hold = Vec3::new(0.0, h::PELVIS_HEIGHT, 0.0);
    let mut left_from = Vec3::ZERO;
    let mut left_to = Vec3::ZERO;
    let mut right_from = Vec3::ZERO;
    let mut right_to = Vec3::ZERO;
    let mut left_planted = Vec3::ZERO;
    let mut right_planted = Vec3::ZERO;
    let mut transfer_from = Vec3::ZERO;
    let mut transfer_via = Vec3::ZERO;
    let mut transfer_to = Vec3::ZERO;
    let mut pelvis_start = 0.0;
    let mut pelvis_peak = f32::MIN;
    let mut left_slip = 0.0f32;

    let ticks = (8.5 / DT) as usize;
    for tick in 0..ticks {
        let t = tick as f32 * DT;
        let state = State::read(&world, &body);
        let heading = control::heading(&state);
        let pelvis = state.pos[h::PELVIS];
        // Ankle positions: the foot centre is 0.04 ahead of and 0.03 below the ankle.
        let ankle_of =
            |foot: usize| state.pos[foot] - state.rot[foot] * Vec3::new(0.0, -0.03, 0.04);
        let ankle_l = ankle_of(h::FOOT_L);
        let ankle_r = ankle_of(h::FOOT_R);
        let foot_vel = |foot: usize| state.vel[foot];
        if tick == 119 {
            pelvis_start = pelvis.y;
        }
        if tick >= 120 {
            pelvis_peak = pelvis_peak.max(pelvis.y - pelvis_start);
        }
        let since = t - phase_start;

        // Phase transitions, on conditions with timeouts.
        let next = match phase {
            Phase::Settle if since >= 2.0 => Some(Phase::Shift),
            Phase::Shift => {
                // Over the right foot and no longer moving sideways.
                let com = state.centre_of_mass();
                let com_vel = state.com_velocity();
                let over = Vec3::new(
                    com.x - (ankle_r.x + plan.over_foot),
                    0.0,
                    com.z - state.pos[h::FOOT_R].z,
                );
                // Waiting for stillness never ends: once the mass is over the right foot,
                // the left leg has no load to push with and only kicks. Go as soon as the
                // mass is there.
                let _ = com_vel;
                if (over.length() < 0.03 && since > plan.shift_time * 0.5) || since > 2.5 {
                    Some(Phase::Swing)
                } else {
                    None
                }
            }
            Phase::Swing => {
                let planted = ankle_l.y < step_top + ANKLE_HEIGHT + 0.015
                    && ankle_l.z > STEP_FRONT + 0.07
                    && foot_vel(h::FOOT_L).y.abs() < 0.15
                    && since > plan.swing_time * 0.6;
                if planted || since > plan.swing_time + 0.4 {
                    Some(Phase::Transfer)
                } else {
                    None
                }
            }
            Phase::Transfer if since >= plan.push_time => Some(Phase::Trail),
            Phase::Trail => {
                let planted = ankle_r.y < step_top + ANKLE_HEIGHT + 0.015
                    && ankle_r.z > STEP_FRONT + 0.07
                    && foot_vel(h::FOOT_R).y.abs() < 0.15
                    && since > plan.trail_time * 0.6;
                if planted || since > plan.trail_time + 0.4 {
                    Some(Phase::Rise)
                } else {
                    None
                }
            }
            Phase::Rise if since >= plan.stand_time => Some(Phase::Stand),
            _ => None,
        };
        if let Some(next) = next {
            phase = next;
            phase_start = t;
            phases.push((t, next));
            if let Some(rec) = rec.as_deref_mut() {
                rec.caption(t, next.name());
            }
            match next {
                Phase::Shift => {
                    left_planted = ankle_l;
                    right_planted = ankle_r;
                    transfer_from = pelvis;
                    pelvis_hold = Vec3::new(
                        ankle_r.x + plan.over_foot,
                        plan.hold_height,
                        ankle_r.z + 0.02,
                    );
                }
                Phase::Swing => {
                    right_planted = ankle_r;
                    left_from = ankle_l;
                    left_to = Vec3::new(
                        HIP_OUT - plan.foot_in,
                        step_top + ANKLE_HEIGHT,
                        STEP_FRONT + plan.onto,
                    );
                }
                Phase::Transfer => {
                    left_planted = ankle_l;
                    right_planted = ankle_r;
                    transfer_from = pelvis;
                    transfer_via = Vec3::new(
                        left_planted.x + plan.over_left,
                        plan.via_height,
                        left_planted.z - plan.via_back,
                    );
                    transfer_to = Vec3::new(
                        left_planted.x + plan.over_left,
                        plan.end_height,
                        left_planted.z + plan.end_over,
                    );
                }
                Phase::Rise => {
                    left_planted = ankle_l;
                    right_planted = ankle_r;
                    transfer_from = pelvis;
                    let mid = (ankle_l + ankle_r) * 0.5;
                    transfer_to = Vec3::new(mid.x, mid.y - ANKLE_HEIGHT + plan.hold_height, mid.z);
                }
                Phase::Trail => {
                    left_planted = ankle_l;
                    right_from = ankle_r;
                    right_to = Vec3::new(-HIP_OUT, step_top + ANKLE_HEIGHT, left_planted.z + 0.05);
                }
                _ => {}
            }
        }

        // The pelvis target with feedback: pushed further by the pelvis's lag behind it and
        // back against the pelvis's velocity, so an approach does not overshoot.
        let pelvis_vel = state.vel[h::PELVIS];
        let aim = |target: Vec3| {
            let lag = target - pelvis;
            target
                + (lag * plan.pelvis_gain - pelvis_vel * plan.pelvis_damping)
                    .clamp_length_max(plan.aim_clamp)
        };
        // A stance leg: shaped for the pelvis target in the heading frame, built in `frame`
        // so the balance lean tilts it against its planted foot.
        let stance = |pelvis_target: Vec3, ankle: Vec3, side: f32, frame: Quat, toe: f32| {
            let hip = pelvis_target + heading * hip_offset(side);
            let local = heading.inverse() * (ankle - hip);
            let mut leg = ik(Vec3::ZERO, local, side);
            // Well past full reach the foot pivots on its toe by up to `toe` radians: the
            // ankle rises as the leg extends. Not before: two plantarflexing ankles lift the
            // whole body.
            let over = local.length() - (THIGH + SHIN + 0.03);
            leg.foot = (over * 2.0).clamp(0.0, toe);
            leg_orientations(frame, heading, leg, side)
        };
        // A swing leg: placed exactly, from where its hip actually is, in `frame`. The
        // motors aim each joint at the rotation between its parts' desired orientations, so
        // the chain inherits the pelvis's actual tilt; the leg's orientations are pre-turned
        // by that tilt so the foot lands where it is aimed, not where a tilted pelvis would
        // put it.
        let swing = |ankle: Vec3, side: f32, frame: Quat, pitch: f32, pelvis_desired: Quat| {
            let hip_actual = pelvis + state.rot[h::PELVIS] * hip_offset(side);
            let local = frame.inverse() * (ankle - hip_actual);
            let mut leg = ik(Vec3::ZERO, local, side);
            leg.foot = pitch;
            let (thigh, shin, foot) = leg_orientations(frame, heading, leg, side);
            let fix = pelvis_desired * state.rot[h::PELVIS].inverse();
            (fix * thigh, fix * shin, fix * foot)
        };
        let set = |desired: &mut Vec<Quat>, left: (Quat, Quat, Quat), right: (Quat, Quat, Quat)| {
            desired[h::THIGH_L] = left.0;
            desired[h::SHIN_L] = left.1;
            desired[h::FOOT_L] = left.2;
            desired[h::THIGH_R] = right.0;
            desired[h::SHIN_R] = right.1;
            desired[h::FOOT_R] = right.2;
        };

        // Trunk roll that brings the centre of mass back over `support_x`: positive tilts
        // the trunk's top to the right, moving the mass right.
        let com = state.centre_of_mass();
        let com_vel = state.com_velocity();
        let roll_toward = |support_x: f32| {
            let error = com.x - support_x;
            (plan.roll_gain * error + plan.roll_damping * com_vel.x).clamp(-0.45, 0.45)
        };

        let mut target = Target::standing(control::feet_centre(&state, true, true));
        target.kp = 3.0;
        target.kd = 1.2;
        let mut desired;
        match phase {
            Phase::Settle | Phase::Stand | Phase::Rise => {
                desired = control::desired(&state, &target);
            }
            Phase::Shift => {
                // No ankle lean: the feet are too narrow to roll the body sideways. The legs
                // are shaped to put the pelvis over the right foot, which the hips can do.
                target.kp = 0.0;
                target.kd = 0.0;
                let s = smooth(since / plan.shift_time);
                let along = transfer_from + (pelvis_hold - transfer_from) * s;
                target.trunk_roll = roll_toward(along.x + (com.x - pelvis.x) * 0.0);
                desired = control::desired(&state, &target);
                let aimed = aim(along);
                set(
                    &mut desired,
                    stance(aimed, left_planted, 1.0, heading, 0.0),
                    stance(aimed, right_planted, -1.0, heading, 0.0),
                );
            }
            Phase::Swing => {
                // The right leg holds the pelvis over its foot; the left foot follows its
                // arc, placed from where its hip actually is.
                target.kp = 0.0;
                target.kd = 0.0;
                target.trunk_pitch = 0.1;
                target.trunk_roll = roll_toward(right_planted.x);
                desired = control::desired(&state, &target);
                let s = since / plan.swing_time;
                let ankle = arc(left_from, left_to, plan.lift, s);
                let pelvis_desired = desired[h::PELVIS];
                set(
                    &mut desired,
                    swing(
                        ankle,
                        1.0,
                        heading,
                        -0.15 * (1.0 - smooth(s)),
                        pelvis_desired,
                    ),
                    stance(aim(pelvis_hold), right_planted, -1.0, heading, 0.0),
                );
            }
            Phase::Transfer => {
                target.kp = 0.0;
                target.kd = 0.0;
                target.trunk_pitch = plan.trunk;
                target.trunk_roll = roll_toward(left_planted.x + plan.over_left * 0.5);
                desired = control::desired(&state, &target);
                desired[h::PELVIS] = heading * Quat::from_rotation_x(plan.pelvis_pitch);
                let s = smooth(since / plan.push_time);
                let along = transfer_from + (transfer_via - transfer_from) * s;
                let aimed = aim(along);
                set(
                    &mut desired,
                    stance(aimed, left_planted, 1.0, heading, 0.0),
                    stance(aimed, right_planted, -1.0, heading, plan.toe),
                );
                left_slip = left_slip.max((ankle_l - left_planted).length());
            }
            Phase::Trail => {
                // The left leg holds the pelvis where the transfer left it; the right foot
                // follows its arc up beside the left.
                target.kp = 0.0;
                target.kd = 0.0;
                target.trunk_pitch = plan.trunk * (1.0 - 0.5 * smooth(since / plan.rise_time));
                target.trunk_roll = roll_toward(left_planted.x + plan.over_left * 0.5);
                desired = control::desired(&state, &target);
                desired[h::PELVIS] = heading
                    * Quat::from_rotation_x(
                        plan.pelvis_pitch * (1.0 - smooth(since / plan.rise_time)),
                    );
                // The rise runs from the planned via point, not from wherever the lunge
                // left the pelvis, so an overshoot is pulled back.
                let along = smooth(since / plan.rise_time);
                let pelvis_target = transfer_via + (transfer_to - transfer_via) * along;
                let s = since / plan.trail_time;
                let ankle = arc(right_from, right_to, plan.lift, s);
                let pelvis_desired = desired[h::PELVIS];
                set(
                    &mut desired,
                    stance(aim(pelvis_target), left_planted, 1.0, heading, 0.0),
                    swing(
                        ankle,
                        -1.0,
                        heading,
                        -0.15 * (1.0 - smooth(s)),
                        pelvis_desired,
                    ),
                );
            }
        }
        if phase == Phase::Rise {
            // Both legs lift the pelvis together to standing height over the feet; the
            // trunk comes upright. No sudden straight legs: that is a jump.
            let s = smooth(since / plan.stand_time);
            target.kp = 0.0;
            target.kd = 0.0;
            target.trunk_pitch = plan.trunk * 0.5 * (1.0 - s);
            target.trunk_roll = roll_toward(transfer_to.x);
            desired = control::desired(&state, &target);
            desired[h::PELVIS] = heading * Quat::from_rotation_x(plan.pelvis_pitch * (1.0 - s));
            let aimed = aim(transfer_from + (transfer_to - transfer_from) * s);
            set(
                &mut desired,
                stance(aimed, left_planted, 1.0, heading, 0.0),
                stance(aimed, right_planted, -1.0, heading, 0.0),
            );
        }
        control::drive(&mut world, &body, &state, &desired)?;
        if let Some(rec) = rec.as_deref_mut() {
            rec.capture(&world);
        }
        assert!(world.step(DT)?.is_complete());

        if verbose && (tick % 6 == 0 || next.is_some()) {
            let com = state.centre_of_mass();
            println!(
                "t {t:>4.2} {:<9} pelvis ({:+.2} {:.3} {:+.3}) com x {:+.3} | ankle L ({:+.2} {:.3} {:+.3}) R ({:+.2} {:.3} {:+.3}) | upright {:.2}",
                format!("{phase:?}"),
                pelvis.x,
                pelvis.y,
                pelvis.z,
                com.x,
                ankle_l.x,
                ankle_l.y,
                ankle_l.z,
                ankle_r.x,
                ankle_r.y,
                ankle_r.z,
                state.upright()
            );
        }
    }
    let s = State::read(&world, &body);
    let (rise, ok) = climbed(&s, pelvis_start);
    let verdict = if ok {
        format!("Climbed: the pelvis is {rise:.2} m higher, both feet on the step, upright.")
    } else {
        format!(
            "Not yet: the pelvis rose {pelvis_peak:.2} m at most of the {STEP_HEIGHT} needed{}.",
            if s.upright() < 0.5 {
                " and the body ended on the floor"
            } else {
                ""
            }
        )
    };
    if let Some(rec) = rec.as_deref_mut() {
        rec.caption(7.8, verdict.clone());
    }
    if verbose {
        println!("result: {verdict} (left foot slipped {left_slip:.3} m during the transfer)");
    }
    Ok(Outcome {
        rise,
        peak: pelvis_peak,
        climbed: ok,
        upright: s.upright(),
        left_slip,
        phases,
    })
}

fn phases_line(out: &Outcome) -> String {
    out.phases
        .iter()
        .map(|(t, p)| format!("{p:?}@{t:.2}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The plan from `key=value` arguments after `climb`, over the default.
pub fn plan_from_args() -> Result<Plan, Box<dyn std::error::Error>> {
    let mut plan = Plan::default();
    for arg in std::env::args().skip(2) {
        let Some((key, value)) = arg.split_once('=') else {
            continue;
        };
        let v: f32 = value.parse()?;
        match key {
            "ankle_cone" => plan.ankle_cone = v,
            "over_foot" => plan.over_foot = v,
            "hold_height" => plan.hold_height = v,
            "shift_time" => plan.shift_time = v,
            "pelvis_damping" => plan.pelvis_damping = v,
            "aim_clamp" => plan.aim_clamp = v,
            "toe" => plan.toe = v,
            "roll_gain" => plan.roll_gain = v,
            "roll_damping" => plan.roll_damping = v,
            "swing_time" => plan.swing_time = v,
            "lift" => plan.lift = v,
            "onto" => plan.onto = v,
            "foot_in" => plan.foot_in = v,
            "over_left" => plan.over_left = v,
            "push_time" => plan.push_time = v,
            "via_height" => plan.via_height = v,
            "via_back" => plan.via_back = v,
            "rise_time" => plan.rise_time = v,
            "pelvis_pitch" => plan.pelvis_pitch = v,
            "end_height" => plan.end_height = v,
            "end_over" => plan.end_over = v,
            "pelvis_gain" => plan.pelvis_gain = v,
            "trunk" => plan.trunk = v,
            "trail_time" => plan.trail_time = v,
            "stand_time" => plan.stand_time = v,
            other => return Err(format!("no plan field named {other}").into()),
        }
    }
    Ok(plan)
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args().nth(2).as_deref() == Some("sweep") {
        return sweep();
    }
    let plan = plan_from_args()?;
    println!("plan: {plan:?}");
    let out = attempt(&plan, None, true)?;
    println!("phases: {}", phases_line(&out));
    Ok(())
}

/// One line per plan variant: how far it got.
pub fn sweep() -> Result<(), Box<dyn std::error::Error>> {
    let base = Plan::default();
    let mut variants: Vec<(String, Plan)> = vec![("default".into(), base)];
    for foot_in in [0.06f32, 0.09, 0.12] {
        for over_left in [0.0f32, 0.03, 0.06] {
            for roll_gain in [3.0f32, 6.0] {
                variants.push((
                    format!("foot_in {foot_in} over_left {over_left} roll {roll_gain}"),
                    Plan {
                        foot_in,
                        over_left,
                        roll_gain,
                        ..base
                    },
                ));
            }
        }
    }
    for (name, plan) in variants {
        let out = attempt(&plan, None, false)?;
        println!(
            "{name:<48} peak {:+.3} m, upright {:+.2}, slip {:.2} m, {} | {}",
            out.peak,
            out.upright,
            out.left_slip,
            if out.climbed { "CLIMBED" } else { "no" },
            phases_line(&out)
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::Rng;

    #[test]
    fn ik_inverts_fk() {
        let mut rng = Rng::new(3);
        let mut checked = 0;
        for _ in 0..400 {
            let side = if rng.unit() < 0.5 { 1.0 } else { -1.0 };
            let hip = Vec3::new(
                rng.range(-1.0, 1.0),
                rng.range(0.5, 1.2),
                rng.range(-1.0, 1.0),
            );
            let target = hip
                + Vec3::new(
                    rng.range(-0.15, 0.15),
                    rng.range(-0.72, -0.2),
                    rng.range(-0.3, 0.5),
                );
            let reach = (target - hip).length();
            if !(0.29..THIGH + SHIN - 0.01).contains(&reach) {
                continue;
            }
            let leg = ik(hip, target, side);
            let back = fk_ankle(hip, leg, side);
            assert!(
                (back - target).length() < 1e-3,
                "ik/fk mismatch: target {target:?}, got {back:?}, leg {leg:?}"
            );
            assert!(leg.knee >= -1e-4 && leg.knee <= 2.4, "knee {}", leg.knee);
            checked += 1;
        }
        assert!(checked > 100, "only {checked} targets were in reach");
    }
}
