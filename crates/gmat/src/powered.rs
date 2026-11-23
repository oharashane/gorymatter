//! A powered hinge (D-133): a hinge turned by its own motor to an angle asked for, no faster than
//! the motor's `speed` and with no more than its `torque`, and held there with that torque. The
//! dump truck's bed tips on one (`vehicles/dump.toml`'s `bed`, a vehicle panel's `hinge` with a
//! `motor`; play's `dump.rs` asks it for an angle), its tailgate is latched by another; and the
//! contraption kit's hinges, when things have hinges (D-127's next families), are meant to be
//! driven by the same: a Jolt hinge constraint and a `Motor`, tended each tick before the step.
//!
//! It is Jolt's hinge motor in velocity mode: each tick the angle still to go, times `GAIN`, is the
//! speed asked for, at most `speed` either way, so it turns at its speed until it is near the angle
//! and eases onto it, and a push that moves it off is pushed back, as a hydraulic ram holds what
//! its valve shuts on, up to its pressure. Past its `torque` it gives: a load too heavy is not
//! lifted, and one dropped onto it pushes it down. Nothing is moved without force (D-03): what it
//! carries rides on it by contact and friction, and slides off when it tips far enough.
//!
//! A hinge with no limits can also be asked to spin (D-134, the helicopter's rotor): `spin` asks
//! Jolt's motor for a speed outright with a torque, as an engine through a governor holds its
//! revs, and gives what the load needs up to that torque; past it the rotor slows.

use oxijolt::{
    ConstraintId, HingeConstraint, MotorSettings, MotorState, PhysicsWorld, SliderConstraint,
};
use serde::Deserialize;

/// A hinge's motor, as a file gives it: the most it turns or holds with (N·m) and the fastest it
/// turns (degrees a second).
#[derive(Debug, Deserialize, Clone, Copy, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Motor {
    pub torque: f32,
    pub speed: f32,
    /// The solver's velocity and position iterations its hinge's island asks Jolt for, at least
    /// (none, the default: the world's): a hinge on a long arm carrying heavy pieces on welds (the
    /// dually's plow, D-137) gives at the world's 20 and 4.
    #[serde(default)]
    pub steps: Option<[u32; 2]>,
}

impl Motor {
    /// What is wrong with it, if anything.
    pub fn problems(&self) -> Option<&'static str> {
        (!(self.torque > 0.0 && self.speed > 0.0 && self.speed <= 360.0))
            .then_some("a torque above 0 N·m and a speed above 0, at most 360 degrees a second")
    }
}

/// The angle still to go (rad) times this is the speed asked for (rad/s), up to the motor's
/// speed: within its speed over this of the angle, it eases onto it.
pub const GAIN: f32 = 4.0;
/// A speed or a torque asked of Jolt again only when it has changed by more than these (rad/s,
/// N·m): asking wakes the hinge's bodies, so a hinge standing still lets them sleep.
const ASK_SPEED: f32 = 1e-3;
const ASK_TORQUE: f32 = 1.0;

/// A hinge and its motor, the angle it is asked for and what was last asked of Jolt.
#[derive(Debug, Clone)]
pub struct PoweredHinge {
    pub joint: ConstraintId<HingeConstraint>,
    pub motor: Motor,
    /// The angle asked for (rad, as the hinge measures it, clamped by Jolt to its limits), or
    /// none: free on its hinge, turned only by what pushes it (the hinge's friction aside).
    target: Option<f32>,
    /// A speed asked for outright (rad/s, the second body against the first about the hinge's
    /// axis) with the most torque to hold it with (N·m), in place of an angle (D-134).
    spinning: Option<(f32, f32)>,
    asked: Option<(f32, f32)>,
}

impl PoweredHinge {
    /// `joint` driven by `motor`, asked to hold the angle it stands at when built (0).
    pub fn new(joint: ConstraintId<HingeConstraint>, motor: Motor) -> PoweredHinge {
        PoweredHinge {
            joint,
            motor,
            target: Some(0.0),
            spinning: None,
            asked: None,
        }
    }

    /// Turn to `angle` (rad) and hold it there.
    pub fn aim(&mut self, angle: f32) {
        self.target = Some(angle);
        self.spinning = None;
    }

    /// Let it swing free: the motor off.
    pub fn free(&mut self) {
        self.target = None;
        self.spinning = None;
    }

    /// Turn at `speed` (rad/s) with at most `torque` (N·m), whatever the angle (D-134: a rotor on
    /// a hinge with no limits); a speed of 0 with a torque is a brake.
    pub fn spin(&mut self, speed: f32, torque: f32) {
        self.target = None;
        self.spinning = Some((speed, torque.max(0.0)));
    }

    /// The speed and torque asked for, if it is asked to spin.
    pub fn spinning(&self) -> Option<(f32, f32)> {
        self.spinning
    }

    /// The angle asked for, or none if free.
    pub fn target(&self) -> Option<f32> {
        self.target
    }

    /// The angle it stands at (rad), if its hinge is still there.
    pub fn angle(&self, world: &PhysicsWorld) -> Option<f32> {
        world.constraint(self.joint).ok().map(|c| c.current_angle())
    }

    /// The torque its motor gave over the last step (N·m), `dt` the step's length.
    pub fn torque(&self, world: &PhysicsWorld, dt: f32) -> f32 {
        world
            .constraint(self.joint)
            .map_or(0.0, |c| c.total_lambda_motor().abs() / dt)
    }

    /// Whether it stands within `within` rad of the angle asked for (never, free).
    pub fn there(&self, world: &PhysicsWorld, within: f32) -> bool {
        match (self.target, self.angle(world)) {
            (Some(t), Some(a)) => (t - a).abs() <= within,
            _ => false,
        }
    }

    /// Before a step: the motor asked for the speed the angle still to go calls for, with its
    /// torque (or switched off, free). Nothing if its hinge is gone (torn off).
    pub fn tend(&mut self, world: &mut PhysicsWorld) -> bool {
        let Some(angle) = self.angle(world) else {
            return false;
        };
        let speed = self.motor.speed.to_radians();
        let want = match (self.spinning, self.target) {
            (Some(s), _) => s,
            (None, Some(t)) => (((t - angle) * GAIN).clamp(-speed, speed), self.motor.torque),
            (None, None) => (0.0, 0.0),
        };
        if self.asked.is_some_and(|(v, t)| {
            (v - want.0).abs() <= ASK_SPEED && (t - want.1).abs() <= ASK_TORQUE
        }) {
            return false;
        }
        let Ok(mut c) = world.constraint_mut(self.joint) else {
            return false;
        };
        if want.1 > 0.0 {
            let _ = c.set_motor_settings(MotorSettings::default().torque_limits(-want.1, want.1));
            let _ = c.set_target_angular_velocity(want.0);
            c.set_motor_state(MotorState::Velocity);
        } else {
            c.set_motor_state(MotorState::Off);
        }
        self.asked = Some(want);
        true
    }
}

/// A slide's motor (D-143's second addition, the front loader's telescoping arms), as a file gives
/// it: the most it pushes or holds with (N) and the fastest it runs (m/s).
#[derive(Debug, Deserialize, Clone, Copy, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SlideMotor {
    pub force: f32,
    pub speed: f32,
}

impl SlideMotor {
    /// What is wrong with it, if anything.
    pub fn problems(&self) -> Option<&'static str> {
        (!(self.force > 0.0 && self.speed > 0.0 && self.speed <= 10.0))
            .then_some("a force above 0 N and a speed above 0, at most 10 m/s")
    }
}

/// A powered slide (D-143's second addition): a panel on a slider along a line, run in and out by
/// its own motor to a place asked for, no faster than the motor's `speed` and with no more than its
/// `force`, and held there with that force, as a hydraulic cylinder's piston rod runs out and in.
/// The front loader's arms telescope on two (`vehicles/loader.toml`'s `arm_l_in` and `arm_r_in`).
/// As the powered hinge, it is Jolt's slider motor in velocity mode: the distance still to go,
/// times `GAIN`, is the speed asked for, at most `speed` either way; past its `force` it gives.
#[derive(Debug, Clone)]
pub struct PoweredSlide {
    pub joint: ConstraintId<SliderConstraint>,
    pub motor: SlideMotor,
    /// Where it is asked to stand (m along its slider from where it was built, clamped by Jolt to
    /// its limits).
    target: f32,
    asked: Option<(f32, f32)>,
    /// A sprung bumper's (D-202's addition): it holds against any motion with its force, so a knock's
    /// energy goes into it and is not given back, and only once it has stood still `CREEP_AFTER`
    /// ticks does it creep back out at this speed (m/s). None for every other slide.
    pub creep: Option<f32>,
    /// A sprung bumper's travel to its stop (m): it holds with `BUMPER_FIRST` of its force at
    /// first and the whole of it at its stop, rising as it is pushed in.
    pub stroke: f32,
    last: Option<f32>,
    still: u32,
    stepped: bool,
}

/// A sprung bumper moving slower than this against its car (m/s) is still.
pub const CREEP_STILL: f32 = 0.01;
/// The share of its force a sprung bumper holds with as it starts to go in (all of it). Tried at
/// 0.15, rising to all of it at its stop, so a light knock would move it and be taken there: at
/// 10 mph a car covers 7.5 cm a tick, and the bumper was 6.4 cm in after one tick and past its 10 cm
/// before its force came up; the rebound off the post at 3 and 5 mph did not change.
pub const BUMPER_FIRST: f32 = 1.0;
/// The share of its force it holds with on average over its travel.
pub const BUMPER_MEAN: f32 = (1.0 + BUMPER_FIRST) / 2.0;
/// Ticks a sprung bumper stands still before it creeps back out.
pub const CREEP_AFTER: u32 = 30;

impl PoweredSlide {
    /// `joint` driven by `motor`, asked to hold where it stands when built (0).
    pub fn new(joint: ConstraintId<SliderConstraint>, motor: SlideMotor) -> PoweredSlide {
        PoweredSlide {
            joint,
            motor,
            target: 0.0,
            asked: None,
            creep: None,
            stroke: 0.0,
            last: None,
            still: 0,
            stepped: false,
        }
    }

    /// Run to `at` (m) and hold there.
    pub fn aim(&mut self, at: f32) {
        self.target = at;
    }

    /// What a sprung bumper holds with, in by `at` m (N).
    pub fn held_at(&self, at: f32) -> f32 {
        let share = (at.abs() / self.stroke.max(1e-3)).min(1.0);
        self.motor.force * (BUMPER_FIRST + (1.0 - BUMPER_FIRST) * share)
    }

    /// Where it is asked to stand (m).
    pub fn target(&self) -> f32 {
        self.target
    }

    /// Where it stands (m), if its slider is still there.
    pub fn at(&self, world: &PhysicsWorld) -> Option<f32> {
        world
            .constraint(self.joint)
            .ok()
            .map(|c| c.current_position())
    }

    /// Before a step: the motor asked for the speed the distance still to go calls for, with its
    /// force. Nothing if its slider is gone (torn off).
    pub fn tend(&mut self, world: &mut PhysicsWorld) -> bool {
        let Some(at) = self.at(world) else {
            return false;
        };
        let speed = self.motor.speed;
        let mut want = (
            ((self.target - at) * GAIN).clamp(-speed, speed),
            self.motor.force,
        );
        if let Some(creep) = self.creep {
            // (pushed in or moving, it holds where it is: what moves it is taken, not given back;
            // still a while, it creeps out)
            let v = self.last.map_or(0.0, |l| (at - l) / lab::world::DT);
            self.last = Some(at);
            // (its own creep, out towards where it rests at no more than the creep's speed, is not
            // a push: counted so, it crept one tick in thirty-one and kept a dent it should not)
            let creeping = self.still >= CREEP_AFTER
                && v * (self.target - at).signum() > 0.0
                && v.abs() <= creep * 1.5;
            self.still = if v.abs() < CREEP_STILL || creeping {
                self.still + 1
            } else {
                0
            };
            want.0 = if self.still >= CREEP_AFTER {
                ((self.target - at) * GAIN).clamp(-creep, creep)
            } else {
                0.0
            };
            if (self.target - at).abs() < 0.001 {
                want.0 = 0.0;
            }
            if self.stroke > 0.0 {
                want.1 = self.held_at(at);
            }
            // (its island solved harder, D-202's addition: a light body between what it meets and
            // its heavy car, which the world's 20 velocity steps did not bring to its motor's hold.
            // Always so, from its first tick: raised only while pushed, the steps came a tick after
            // a parked car asleep was struck and woken, and the same crash broke other glass asleep
            // than awake)
            if !self.stepped {
                if let Ok(mut c) = world.constraint_mut(self.joint) {
                    let (sv, sp) = crate::vehicle::bumper_steps();
                    c.set_solver_steps(sv, sp);
                }
                self.stepped = true;
            }
        }
        if self.asked.is_some_and(|(v, f)| {
            (v - want.0).abs() <= ASK_SPEED && (f - want.1).abs() <= ASK_TORQUE
        }) {
            return false;
        }
        let Ok(mut c) = world.constraint_mut(self.joint) else {
            return false;
        };
        let set = c.set_motor_settings(MotorSettings::default().force_limits(-want.1, want.1));
        if std::env::var_os("SLIDE_TRACE").is_some() && self.creep.is_some() {
            eprintln!("  slide motor {want:?} at {at:.3}: {set:?}");
        }
        let _ = c.set_target_velocity(want.0);
        c.set_motor_state(MotorState::Velocity);
        self.asked = Some(want);
        true
    }
}

/// A vehicle's hydraulic rams (D-141, the lowrider), as its file's `[hydraulics]` gives them: one
/// under each wheel's spring, in series with it, its pump driving it out and its dump valve letting
/// it back in. A ram out by `x` moves its spring's seat down `x`: the spring's natural length and the
/// wheel's droop are longer by `x` (Jolt's wheel's longest suspension, set every tick it changes), so
/// a ram pumped out pushes the car up through its own spring with the spring's force, and a ram that
/// comes out fast throws the car up. It pumps only while the spring's push on it, last step, is under
/// its `force` (the pump's pressure on its piston): past that it stalls. Its valve shut, it holds, as
/// a check valve holds what it shuts on; dumped, it goes back in only under load, the car's weight
/// on its spring pushing the oil out (a wheel hanging in the air leaves its ram where it was).
#[derive(Debug, Deserialize, Clone, Copy, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct RamSpec {
    /// Each ram's travel, m.
    pub stroke: f32,
    /// The most a ram pushes with, N: the pump's pressure on its piston.
    pub force: f32,
    /// How fast the pump drives a ram out, m/s.
    pub pump: f32,
    /// How fast a loaded ram goes back in through its dump valve, m/s.
    pub dump: f32,
    /// The front rams' most push and pump speed, where they differ (`force` and `pump` if not
    /// given): a hopper's front rams have more pumps behind them.
    #[serde(default)]
    pub front_force: Option<f32>,
    #[serde(default)]
    pub front_pump: Option<f32>,
    /// The front rams' travel where it differs (`stroke` if not given): a hopper's front rams are
    /// longer.
    #[serde(default)]
    pub front_stroke: Option<f32>,
    /// How long a pump's motor takes to come up to its speed, s (D-141's addition; 0, the default,
    /// at once): its flow, and the ram's speed out, rise with how long it has run, so a short press
    /// moves a ram a little and slowly and a long one all the way and fast.
    #[serde(default)]
    pub spin_up: f32,
    /// How long its motor takes to run down from full speed once its switch is let go, s (0, the
    /// default, at once): pressed again before it has, it picks up from where it has run down to.
    #[serde(default)]
    pub spin_down: f32,
}

impl RamSpec {
    /// What is wrong with it, if anything.
    pub fn problems(&self) -> Option<&'static str> {
        let positive = |v: f32| v.is_finite() && v > 0.0;
        (!(positive(self.stroke)
            && self.stroke <= 1.0
            && positive(self.force)
            && positive(self.pump)
            && positive(self.dump)
            && self.front_force.is_none_or(positive)
            && self.front_pump.is_none_or(positive)
            && self.front_stroke.is_none_or(|s| positive(s) && s <= 1.0)
            && self.spin_up.is_finite()
            && self.spin_up >= 0.0
            && self.spin_down.is_finite()
            && self.spin_down >= 0.0))
        .then_some(
            "a stroke above 0 and at most 1 m, a force, a pump and a dump above 0, a spin_up and a spin_down of 0 or more",
        )
    }
}

/// What a ram's valves do: its pump drives it out, it holds, or its dump valve lets it in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Valve {
    #[default]
    Hold,
    Pump,
    Dump,
}

/// One ram: its stroke, its most push and its speeds, how far out it is, and its valve.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ram {
    pub stroke: f32,
    pub force: f32,
    pub pump: f32,
    pub dump: f32,
    /// How far out it is, m, 0 to `stroke`.
    pub out: f32,
    pub valve: Valve,
    /// Its pump's motor's times to full speed and back to rest (s), and how near full speed it
    /// runs now, 0 to 1.
    pub spin_up: f32,
    pub spin_down: f32,
    pub spin: f32,
    /// How fast it moved over the last step, m/s: out positive (pumped), in negative (dumped).
    pub rate: f32,
}

impl Ram {
    /// A ram in, its valve shut; `front` takes the front's push and pump.
    pub fn new(spec: &RamSpec, front: bool) -> Ram {
        Ram {
            stroke: if front {
                spec.front_stroke.unwrap_or(spec.stroke)
            } else {
                spec.stroke
            },
            force: if front {
                spec.front_force.unwrap_or(spec.force)
            } else {
                spec.force
            },
            pump: if front {
                spec.front_pump.unwrap_or(spec.pump)
            } else {
                spec.pump
            },
            dump: spec.dump,
            out: 0.0,
            valve: Valve::Hold,
            spin_up: spec.spin_up,
            spin_down: spec.spin_down,
            spin: 0.0,
            rate: 0.0,
        }
    }

    /// One step of `dt` s, its spring's push on it `load` N over the last: pumped out while that is
    /// under its force, at its pump's speed as far as its motor has come up to it, or let in while
    /// there is a load on it. Whether it moved.
    pub fn tend(&mut self, load: f32, dt: f32) -> bool {
        let was = self.out;
        // (its pump's motor runs while its valve pumps, coming up to speed over `spin_up`, and runs
        // down over `spin_down` once it stops)
        self.spin = match self.valve {
            Valve::Pump if self.spin_up > 0.0 => (self.spin + dt / self.spin_up).min(1.0),
            Valve::Pump => 1.0,
            _ if self.spin_down > 0.0 => (self.spin - dt / self.spin_down).max(0.0),
            _ => 0.0,
        };
        match self.valve {
            Valve::Pump if load < self.force => {
                self.out = (self.out + self.pump * self.spin * dt).min(self.stroke)
            }
            Valve::Dump if load > 0.0 => self.out = (self.out - self.dump * dt).max(0.0),
            _ => {}
        }
        self.rate = (self.out - was) / dt;
        self.out != was
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lab::world::DT;
    use oxijolt::{BodySettings, HingeConstraintSettings, RVec3, Shape};

    /// A plank 3 m long on a hinge at one end to a block behind it (clear of it), level, with
    /// `load` kg on it as its own mass; its motor `motor`. The world, the hinge, the plank.
    fn plank(load: f32, motor: Motor) -> (PhysicsWorld, PoweredHinge, oxijolt::BodyId) {
        let mut world = crate::vehicle::new_world(1).expect("a world");
        let base = world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(0.5, 0.4, 0.5)).unwrap(),
                &BodySettings::new_static().position(RVec3::new(0.0, 0.4, -0.6)),
            )
            .unwrap();
        let plank = world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(0.5, 0.05, 1.5)).unwrap(),
                &BodySettings::new_dynamic()
                    .position(RVec3::new(0.0, 1.0, 1.5))
                    .mass(load),
            )
            .unwrap();
        let joint = world
            .create_constraint(
                base,
                plank,
                &HingeConstraintSettings::new(
                    RVec3::new(0.0, 1.0, 0.0),
                    oxijolt::Vec3::new(-1.0, 0.0, 0.0),
                    oxijolt::Vec3::new(0.0, 1.0, 0.0),
                )
                .limits(-0.3, 60f32.to_radians()),
            )
            .unwrap();
        (world, PoweredHinge::new(joint, motor), plank)
    }

    fn run(world: &mut PhysicsWorld, hinge: &mut PoweredHinge, secs: f32) {
        for _ in 0..(secs / DT).round() as usize {
            hinge.tend(world);
            world.step(DT).unwrap();
        }
    }

    #[test]
    fn a_powered_hinge_turns_at_its_speed_holds_and_gives_past_its_torque() {
        // (D-133) a tonne 1.5 m out takes 14.7 kN·m to hold level: a motor of 20 kN·m at 10
        // degrees a second holds it, turns it to 45 degrees in about 4.5 s and holds it there, and
        // brings it back; one of 10 kN·m lets it sink onto its stop below and never lifts it
        let m = Motor {
            torque: 20_000.0,
            speed: 10.0,
            steps: None,
        };
        let (mut world, mut hinge, _) = plank(1000.0, m);
        run(&mut world, &mut hinge, 1.0);
        let held = hinge.angle(&world).unwrap().to_degrees();
        hinge.aim(45f32.to_radians());
        run(&mut world, &mut hinge, 2.0);
        let half_way = hinge.angle(&world).unwrap().to_degrees();
        run(&mut world, &mut hinge, 4.0);
        let there = hinge.angle(&world).unwrap().to_degrees();
        let torque = hinge.torque(&world, DT);
        hinge.aim(0.0);
        run(&mut world, &mut hinge, 6.0);
        let back = hinge.angle(&world).unwrap().to_degrees();
        let weak = Motor {
            torque: 10_000.0,
            speed: 10.0,
            steps: None,
        };
        let (mut world, mut hinge, _) = plank(1000.0, weak);
        hinge.aim(45f32.to_radians());
        run(&mut world, &mut hinge, 6.0);
        let sank = hinge.angle(&world).unwrap().to_degrees();
        hinge.free();
        run(&mut world, &mut hinge, 1.0);
        let free = hinge.target();
        println!(
            "POWERED: held level at {held:.2}°; asked 45°, at {half_way:.2}° 2 s on and {there:.2}° 6 s on, holding with {:.1} kN·m; back to {back:.2}°; the weak motor's at {sank:.2}°",
            torque / 1000.0
        );
        assert!(held.abs() < 0.5, "held level");
        assert!((half_way - 20.0).abs() < 1.0, "at its speed");
        assert!((there - 45.0).abs() < 0.5, "there");
        assert!(back.abs() < 0.5, "back");
        assert!(sank < -10.0, "gave");
        assert!(free.is_none());
    }
}
