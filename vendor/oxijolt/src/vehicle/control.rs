//! Controlling a vehicle: the wheeled driver input and the settings every kind shares.

use std::marker::PhantomData;

use oxijolt_sys::*;

use super::settings::MAX_PITCH_ROLL_RULE;
use super::{
    engine_and_transmission, install_tester, VehicleCollisionTester, VehicleEntry, VehicleKind,
    VehicleType, WheeledVehicle,
};
use crate::{limits, Vec3, VehicleError, VehicleRef};

/// What the driver asks of a wheeled vehicle or a motorcycle (Jolt
/// `WheeledVehicleController::SetDriverInput`).
///
/// The default is no input: no throttle, straight ahead, no brakes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DriverInput {
    /// Throttle in `[-1, 1]`; negative drives backwards. Pressing against the direction of
    /// travel brakes first.
    pub forward: f32,
    /// Steering in `[-1, 1]`; 1 steers fully right, −1 fully left.
    pub right: f32,
    /// Brake in `[0, 1]`.
    pub brake: f32,
    /// Hand brake in `[0, 1]`.
    pub hand_brake: f32,
}

impl DriverInput {
    pub(super) fn validate(&self) -> Result<(), VehicleError> {
        let within = |value: f32, low: f32| value.is_finite() && (low..=1.0).contains(&value);
        let valid = within(self.forward, -1.0)
            && within(self.right, -1.0)
            && within(self.brake, 0.0)
            && within(self.hand_brake, 0.0);
        if valid {
            Ok(())
        } else {
            Err(VehicleError::InvalidValue(
                "forward and right must be in [-1, 1], brake and hand brake in [0, 1]",
            ))
        }
    }

    /// Hands this validated input to a wheeled controller.
    ///
    /// # Safety
    /// `controller` is a live `WheeledVehicleController` (a motorcycle's included) that nothing
    /// else uses during the call.
    pub(super) unsafe fn apply(&self, controller: *mut JPH_WheeledVehicleController) {
        // SAFETY: the controller is live and unshared (contract); the setter writes members.
        unsafe {
            JPH_WheeledVehicleController_SetDriverInput(
                controller,
                self.forward,
                self.right,
                self.brake,
                self.hand_brake,
            );
        }
    }

    /// The input a wheeled controller holds.
    ///
    /// # Safety
    /// `controller` is a live `WheeledVehicleController` (a motorcycle's included).
    pub(super) unsafe fn of(controller: *mut JPH_WheeledVehicleController) -> Self {
        // SAFETY: the controller is live (contract); the getters read members.
        unsafe {
            Self {
                forward: JPH_WheeledVehicleController_GetForwardInput(controller),
                right: JPH_WheeledVehicleController_GetRightInput(controller),
                brake: JPH_WheeledVehicleController_GetBrakeInput(controller),
                hand_brake: JPH_WheeledVehicleController_GetHandBrakeInput(controller),
            }
        }
    }
}

impl VehicleRef<'_, WheeledVehicle> {
    /// The driver input last set.
    pub fn driver_input(&self) -> DriverInput {
        // SAFETY: a wheeled vehicle's controller is a `WheeledVehicleController`, which derives
        // from `VehicleController` with single inheritance; the world borrowed here keeps it
        // alive.
        unsafe { DriverInput::of(self.controller().cast()) }
    }
}

/// Write access to one vehicle of kind `K`, borrowed mutably from its world.
///
/// Read the vehicle through [`PhysicsWorld::vehicle`](crate::PhysicsWorld::vehicle) once this
/// borrow ends.
///
/// The kind of the id selects the driver input: a wheeled vehicle takes a [`DriverInput`], a
/// tracked vehicle a [`TrackedDriverInput`](crate::TrackedDriverInput), and the other one does
/// not compile:
///
/// ```compile_fail,E0308
/// use oxijolt::*;
///
/// fn drive(world: &mut PhysicsWorld, car: VehicleId) -> Result<(), VehicleError> {
///     world.vehicle_mut(car)?.set_driver_input(TrackedDriverInput::default())
/// }
/// ```
///
/// ```compile_fail,E0308
/// use oxijolt::*;
///
/// fn drive(world: &mut PhysicsWorld, tank: VehicleId<TrackedVehicle>) -> Result<(), VehicleError> {
///     world.vehicle_mut(tank)?.set_driver_input(DriverInput::default())
/// }
/// ```
pub struct VehicleMut<'w, K: VehicleKind = WheeledVehicle> {
    pub(super) entry: &'w mut VehicleEntry,
    pub(super) object_layer_count: u32,
    pub(super) kind: PhantomData<fn() -> K>,
}

impl<K: VehicleKind> std::fmt::Debug for VehicleMut<'_, K> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VehicleMut").finish_non_exhaustive()
    }
}

impl<K: VehicleKind> VehicleMut<'_, K> {
    pub(super) fn ptr(&self) -> *mut JPH_VehicleConstraint {
        self.entry.constraint.as_ptr()
    }

    /// The vehicle's controller; the world, borrowed mutably through this view, owns the
    /// constraint, which owns the controller.
    pub(super) fn controller(&mut self) -> *mut JPH_VehicleController {
        // SAFETY: the world is borrowed mutably through this view and owns the constraint; the
        // getter returns a member.
        unsafe { JPH_VehicleConstraint_GetController(self.ptr()) }
    }

    /// Replaces the world's gravity for this vehicle by `gravity`, m/s² (Jolt
    /// `VehicleConstraint::OverrideGravity`). It must be finite and at most
    /// [`limits::MAX_ACCELERATION`] long. The chassis is a dynamic body, so its mass is at most
    /// [`limits::MAX_MASS`] and the force Jolt derives from the override stays finite.
    ///
    /// On every step while the chassis is awake, Jolt sets the chassis' gravity factor to 0 and
    /// adds the force `gravity / inverse mass` at its centre of mass; a sleeping chassis gets no
    /// force. With [`step_with_collision_steps`](crate::PhysicsWorld::step_with_collision_steps)
    /// the force acts once in every collision step, like world gravity and on top of the forces
    /// the caller added. The opposite of `gravity` also becomes the world up of the pitch and
    /// roll limit; a zero `gravity` keeps the last world up, which a restore does not undo (see
    /// [`WorldState`](crate::WorldState)).
    /// The override stays until it is set again; there is no reset, because Jolt's reset writes
    /// gravity factor 1 to the chassis. For radial gravity, set it every tick.
    /// Not part of [`WorldState`](crate::WorldState):
    /// [`PhysicsWorld::restore_state`](crate::PhysicsWorld::restore_state) does not undo it.
    pub fn set_gravity(&mut self, gravity: Vec3) -> Result<(), VehicleError> {
        if !limits::is_acceleration(gravity) {
            return Err(VehicleError::InvalidValue(limits::GRAVITY_RULE));
        }
        let gravity = gravity.to_jph();
        // SAFETY: the world is borrowed mutably through this view and owns the constraint;
        // `gravity` is a live local.
        unsafe { JPH_VehicleConstraint_OverrideGravity(self.ptr(), &gravity) };
        Ok(())
    }

    /// Puts the gearbox in manual and in `gear` (−1 reverse, 0 neutral, 1 first and so on),
    /// with the clutch's friction `clutch` in `[0, 1]` (Jolt `VehicleTransmission::SetMode`
    /// and `Set`). Added in gorymatter's vendored copy, for paddle shifting.
    pub fn set_gear(&mut self, gear: i32, clutch: f32) -> Result<(), VehicleError> {
        if !(clutch.is_finite() && (0.0..=1.0).contains(&clutch)) {
            return Err(VehicleError::InvalidValue("clutch must be in [0, 1]"));
        }
        let (_, transmission) = engine_and_transmission(self.entry);
        // SAFETY: the transmission is a member of the controller, which the constraint owns
        // and the world borrowed mutably through this view keeps alive.
        unsafe {
            JPH_VehicleTransmission_SetMode(transmission.cast_mut(), JPH_TransmissionMode_Manual);
            JPH_VehicleTransmission_Set(transmission.cast_mut(), gear, clutch);
        }
        Ok(())
    }

    /// Wheel `index`'s attachment point, forward direction and steering axis in the vehicle
    /// body's frame (Jolt's `WheelSettings`), `None` when there is no such wheel. Added in
    /// gorymatter's vendored copy, for bent wheels.
    pub fn wheel_geometry(&self, index: u32) -> Option<(Vec3, Vec3, Vec3)> {
        if index as usize >= self.entry.wheels.len() {
            return None;
        }
        // SAFETY: the world borrowed through this view owns the constraint; `index` is in
        // range. The wheel and its settings live as long as the constraint; they are only
        // read, into live locals.
        unsafe {
            let wheel = JPH_VehicleConstraint_GetWheel(self.ptr(), index);
            let settings = JPH_Wheel_GetSettings(wheel);
            let (mut p, mut f, mut a) = (
                Vec3::ZERO.to_jph(),
                Vec3::ZERO.to_jph(),
                Vec3::ZERO.to_jph(),
            );
            JPH_WheelSettings_GetPosition(settings, &mut p);
            JPH_WheelSettings_GetWheelForward(settings, &mut f);
            JPH_WheelSettings_GetSteeringAxis(settings, &mut a);
            Some((Vec3::from_jph(p), Vec3::from_jph(f), Vec3::from_jph(a)))
        }
    }

    /// Moves wheel `index`'s attachment to `position` and turns its forward direction to
    /// `forward` (unit, at right angles to its up), in the vehicle body's frame. Jolt reads
    /// both every step. Added in gorymatter's vendored copy, for bent wheels.
    pub fn set_wheel_geometry(
        &mut self,
        index: u32,
        position: Vec3,
        forward: Vec3,
    ) -> Result<(), VehicleError> {
        if index as usize >= self.entry.wheels.len() {
            return Err(VehicleError::InvalidValue("no such wheel"));
        }
        if !(position.is_finite() && forward.is_finite()) {
            return Err(VehicleError::InvalidValue("position and forward must be finite"));
        }
        let (p, f) = (position.to_jph(), forward.to_jph());
        // SAFETY: as in `wheel_geometry`; the settings are the wheel's own (one per wheel),
        // written while no step runs (the world is borrowed mutably through this view).
        unsafe {
            let wheel = JPH_VehicleConstraint_GetWheel(self.ptr(), index);
            let settings = JPH_Wheel_GetSettings(wheel).cast_mut();
            JPH_WheelSettings_SetPosition(settings, &p);
            JPH_WheelSettings_SetWheelForward(settings, &f);
        }
        Ok(())
    }

    /// Sets whether wheel `index` pushes on the body at its suspension force point (its
    /// settings' `suspension_force_point`, when it was given one) or at the point its cast
    /// found. Jolt reads it every step. Added in gorymatter's vendored copy (D-168's and
    /// D-111's additions): a tyre pushes at its tread's middle only while it stands on its tread.
    pub fn set_suspension_force_point_enabled(
        &mut self,
        index: u32,
        on: bool,
    ) -> Result<(), VehicleError> {
        if index as usize >= self.entry.wheels.len() {
            return Err(VehicleError::InvalidValue("no such wheel"));
        }
        // SAFETY: as in `set_wheel_geometry`; the settings are the wheel's own (one per wheel),
        // written while no step runs.
        unsafe {
            let wheel = JPH_VehicleConstraint_GetWheel(self.ptr(), index);
            let settings = JPH_Wheel_GetSettings(wheel).cast_mut();
            JPH_WheelSettings_SetEnableSuspensionForcePoint(settings, on);
        }
        Ok(())
    }

    /// Wheel `index`'s shortest and longest suspension, m (Jolt's `WheelSettings`), `None` when
    /// there is no such wheel. Added in gorymatter's vendored copy, for a lowrider's rams.
    pub fn suspension_lengths(&self, index: u32) -> Option<(f32, f32)> {
        if index as usize >= self.entry.wheels.len() {
            return None;
        }
        // SAFETY: as in `wheel_geometry`: the settings are only read.
        unsafe {
            let wheel = JPH_VehicleConstraint_GetWheel(self.ptr(), index);
            let settings = JPH_Wheel_GetSettings(wheel);
            Some((
                JPH_WheelSettings_GetSuspensionMinLength(settings),
                JPH_WheelSettings_GetSuspensionMaxLength(settings),
            ))
        }
    }

    /// Sets wheel `index`'s shortest and longest suspension, m: finite, `0 <= min <= max`. The
    /// spring's natural length is the longest plus its preload, and the wheel's cast reaches the
    /// longest plus its radius; Jolt reads both every step. Added in gorymatter's vendored copy,
    /// for a lowrider's rams (D-141): a ram under the spring moves its seat, so the spring's
    /// natural length and the wheel's droop move with it.
    pub fn set_suspension_lengths(
        &mut self,
        index: u32,
        min: f32,
        max: f32,
    ) -> Result<(), VehicleError> {
        if index as usize >= self.entry.wheels.len() {
            return Err(VehicleError::InvalidValue("no such wheel"));
        }
        if !(min.is_finite() && max.is_finite() && min >= 0.0 && max >= min) {
            return Err(VehicleError::InvalidValue(
                "suspension lengths must be finite, 0 <= min <= max",
            ));
        }
        // SAFETY: as in `set_wheel_geometry`; the settings are the wheel's own (one per wheel),
        // written while no step runs.
        unsafe {
            let wheel = JPH_VehicleConstraint_GetWheel(self.ptr(), index);
            let settings = JPH_Wheel_GetSettings(wheel).cast_mut();
            JPH_WheelSettings_SetSuspensionMinLength(settings, min);
            JPH_WheelSettings_SetSuspensionMaxLength(settings, max);
        }
        Ok(())
    }

    /// Wheel `index`'s suspension spring as Jolt has it (`WheelSettings::mSuspensionSpring`): its
    /// frequency (Hz) or stiffness (N/m), as its mode says, and its damping; `true` when the mode
    /// is frequency. `None` for no such wheel. Added in gorymatter's vendored copy, for dark magic
    /// (D-203).
    pub fn suspension_spring(&self, index: u32) -> Option<(f32, f32, bool)> {
        if index as usize >= self.entry.wheels.len() {
            return None;
        }
        let mut s = JPH_SpringSettings {
            mode: JPH_SpringMode_FrequencyAndDamping,
            frequencyOrStiffness: 0.0,
            damping: 0.0,
        };
        // SAFETY: as in `wheel_geometry`: the settings are only read, into a live local.
        unsafe {
            let wheel = JPH_VehicleConstraint_GetWheel(self.ptr(), index);
            let settings = JPH_Wheel_GetSettings(wheel);
            JPH_WheelSettings_GetSuspensionSpring(settings, &mut s);
        }
        Some((
            s.frequencyOrStiffness,
            s.damping,
            s.mode == JPH_SpringMode_FrequencyAndDamping,
        ))
    }

    /// Sets wheel `index`'s suspension spring: `value` its frequency (Hz) when `frequency`, else
    /// its stiffness (N/m), above 0 and finite, and its damping, 0 or more and finite. Jolt reads
    /// it every step. Added in gorymatter's vendored copy, for dark magic (D-203).
    pub fn set_suspension_spring(
        &mut self,
        index: u32,
        value: f32,
        damping: f32,
        frequency: bool,
    ) -> Result<(), VehicleError> {
        if index as usize >= self.entry.wheels.len() {
            return Err(VehicleError::InvalidValue("no such wheel"));
        }
        if !(value.is_finite() && value > 0.0 && damping.is_finite() && damping >= 0.0) {
            return Err(VehicleError::InvalidValue(
                "a spring's frequency or stiffness above 0, its damping 0 or more, both finite",
            ));
        }
        let mut s = JPH_SpringSettings {
            mode: if frequency {
                JPH_SpringMode_FrequencyAndDamping
            } else {
                JPH_SpringMode_StiffnessAndDamping
            },
            frequencyOrStiffness: value,
            damping,
        };
        // SAFETY: as in `set_wheel_geometry`; the settings are the wheel's own (one per wheel),
        // written while no step runs; joltc copies the spring from a live local.
        unsafe {
            let wheel = JPH_VehicleConstraint_GetWheel(self.ptr(), index);
            let settings = JPH_Wheel_GetSettings(wheel).cast_mut();
            JPH_WheelSettings_SetSuspensionSpring(settings, &mut s);
        }
        Ok(())
    }

    /// Wheel `index`'s tyre (Jolt's `WheelSettings` radius and `WheelSettingsWV` friction curves
    /// and angular damping): its radius, m, its grip along (slip ratio, friction) and across (slip
    /// angle in degrees, friction), and its angular damping, 1/s. `None` for no such wheel or a
    /// tracked vehicle's (whose wheels are not `WheelSettingsWV`). Added in gorymatter's vendored
    /// copy, for flat tyres (D-165).
    pub fn tyre(&self, index: u32) -> Option<Tyre> {
        if index as usize >= self.entry.wheels.len() || self.entry.kind == VehicleType::Tracked {
            return None;
        }
        let read = |curve: *const JPH_LinearCurve| -> Vec<(f32, f32)> {
            // SAFETY: the curve is a member of the wheel's live settings, only read.
            let n = unsafe { JPH_LinearCurve_GetPointCount(curve) };
            (0..n)
                .map(|i| {
                    let mut p = JPH_Point { x: 0.0, y: 0.0 };
                    // SAFETY: `i` is below the curve's point count.
                    unsafe { JPH_LinearCurve_GetPoint(curve, i, &mut p) };
                    (p.x, p.y)
                })
                .collect()
        };
        // SAFETY: as in `wheel_geometry`: the settings are only read. A wheeled vehicle's and a
        // motorcycle's wheels are `WheelWV`, whose settings are `WheelSettingsWV`, deriving from
        // `WheelSettings` with single inheritance; joltc's getters return the curves' members.
        unsafe {
            let wheel = JPH_VehicleConstraint_GetWheel(self.ptr(), index);
            let settings = JPH_Wheel_GetSettings(wheel);
            let wv: *const JPH_WheelSettingsWV = settings.cast();
            Some(Tyre {
                radius: JPH_WheelSettings_GetRadius(settings),
                along: read(JPH_WheelSettingsWV_GetLongitudinalFriction(wv)),
                across: read(JPH_WheelSettingsWV_GetLateralFriction(wv)),
                angular_damping: JPH_WheelSettingsWV_GetAngularDamping(wv),
            })
        }
    }

    /// Sets wheel `index`'s tyre (see [`Self::tyre`]): a radius above 0, friction curves of at
    /// least one finite point with x rising, an angular damping of 0 or more. Jolt reads all of
    /// them every step (the wheel's cast reaches its longest suspension plus the radius, so a
    /// smaller radius lowers that corner). Added in gorymatter's vendored copy, for flat tyres
    /// (D-165).
    pub fn set_tyre(&mut self, index: u32, tyre: &Tyre) -> Result<(), VehicleError> {
        if index as usize >= self.entry.wheels.len() {
            return Err(VehicleError::InvalidValue("no such wheel"));
        }
        if self.entry.kind == VehicleType::Tracked {
            return Err(VehicleError::InvalidValue("a tracked vehicle's wheels have no tyre"));
        }
        if !(tyre.radius.is_finite()
            && tyre.radius > 0.0
            && tyre.angular_damping.is_finite()
            && tyre.angular_damping >= 0.0
            && super::settings::is_curve(&tyre.along)
            && super::settings::is_curve(&tyre.across))
        {
            return Err(VehicleError::InvalidValue(
                "a tyre's radius above 0, its damping 0 or more, its curves finite with x rising",
            ));
        }
        let along = super::settings::create_curve(&tyre.along);
        let across = super::settings::create_curve(&tyre.across);
        // SAFETY: as in `set_wheel_geometry`; the settings are the wheel's own (one per wheel),
        // written while no step runs; joltc copies each curve into them.
        unsafe {
            let wheel = JPH_VehicleConstraint_GetWheel(self.ptr(), index);
            let settings = JPH_Wheel_GetSettings(wheel).cast_mut();
            let wv: *mut JPH_WheelSettingsWV = settings.cast();
            JPH_WheelSettings_SetRadius(settings, tyre.radius);
            JPH_WheelSettingsWV_SetLongitudinalFriction(wv, along.as_ptr());
            JPH_WheelSettingsWV_SetLateralFriction(wv, across.as_ptr());
            JPH_WheelSettingsWV_SetAngularDamping(wv, tyre.angular_damping);
        }
        Ok(())
    }

    /// Adds `delta` rad/s to wheel `index`'s angular velocity (Jolt's `Wheel::SetAngularVelocity`):
    /// a torque `T` on the wheel alone for `dt` is `T * dt / inertia`, which the tyre then hands to
    /// the road in the next step. Added in gorymatter's vendored copy, for a car with a motor at each
    /// wheel (D-145, the roadster's torque vectoring): equal and opposite changes on the two wheels
    /// of an open differential leave the engine's side of it as it was.
    pub fn add_wheel_spin(&mut self, index: u32, delta: f32) -> Result<(), VehicleError> {
        if index as usize >= self.entry.wheels.len() {
            return Err(VehicleError::InvalidValue("no such wheel"));
        }
        if !delta.is_finite() {
            return Err(VehicleError::InvalidValue("a wheel's spin must be finite"));
        }
        // SAFETY: the wheel is the constraint's own, which the world borrowed mutably through this
        // view keeps alive; written while no step runs.
        unsafe {
            let wheel = JPH_VehicleConstraint_GetWheel(self.ptr(), index);
            let w = JPH_Wheel_GetAngularVelocity(wheel);
            JPH_Wheel_SetAngularVelocity(wheel, w + delta);
        }
        Ok(())
    }

    /// Shares a sliding tyre's grip out along its slide (Jolt `WheeledVehicleController::
    /// SetTireMaxImpulseCallback`). Jolt limits a tyre's push along and across each by its own
    /// friction, so a locked wheel, sliding, holds sideways as hard as a rolling one, and a
    /// truck's locked drive axles never let its tail come round. With this on, once a tyre's
    /// longitudinal slip passes the end of the default longitudinal friction curve
    /// ([`SLIDE_FROM`]), its limits blend (fully by [`SLIDE_FULL`]) to its sliding friction,
    /// the longitudinal curve's value there, split between along and across as its slide is:
    /// along by the slip, across by the tangent of its slip angle. Below that it is Jolt's own.
    /// A wheeled vehicle only; it stays on for the vehicle's life. Added in gorymatter's
    /// vendored copy, for the 18-wheeler's jackknife (D-112).
    pub fn set_sliding_tyres(&mut self) -> Result<(), VehicleError> {
        if self.entry.kind != VehicleType::Wheeled {
            return Err(VehicleError::InvalidValue("sliding tyres are a wheeled vehicle's"));
        }
        let controller: *mut JPH_WheeledVehicleController = self.controller().cast();
        // SAFETY: a wheeled vehicle's controller is a `WheeledVehicleController`; the world,
        // borrowed mutably through this view, owns it and no step runs. The callback reads only
        // its arguments and writes only its two out pointers, which Jolt passes live, so it is
        // safe from any of Jolt's threads; it needs no user data.
        unsafe {
            JPH_WheeledVehicleController_SetTireMaxImpulseCallback(
                controller,
                Some(sliding_tyre),
                std::ptr::null_mut(),
            );
        }
        Ok(())
    }

    /// Turns the engine's shaft by `torque` N·m for `dt` seconds (Jolt
    /// `VehicleEngine::ApplyTorque`): negative slows it, and the clutch passes that on to the
    /// wheels in the next step, as an engine's own drag does. Added in gorymatter's vendored
    /// copy, for engine braking.
    pub fn engine_torque(&mut self, torque: f32, dt: f32) -> Result<(), VehicleError> {
        if !(torque.is_finite() && dt.is_finite() && dt >= 0.0) {
            return Err(VehicleError::InvalidValue("torque and dt must be finite, dt >= 0"));
        }
        let (engine, _) = engine_and_transmission(self.entry);
        // SAFETY: the engine is a member of the controller, which the constraint owns and the
        // world borrowed mutably through this view keeps alive.
        unsafe { JPH_VehicleEngine_ApplyTorque(engine.cast_mut(), torque, dt) };
        Ok(())
    }

    /// Sets the largest pitch and roll angle, radians in `[0, π]`; π turns the limit off. See
    /// [`WheeledVehicleSettings::max_pitch_roll_angle`](crate::WheeledVehicleSettings::max_pitch_roll_angle).
    /// Not part of [`WorldState`](crate::WorldState):
    /// [`PhysicsWorld::restore_state`](crate::PhysicsWorld::restore_state) does not undo it.
    pub fn set_max_pitch_roll_angle(&mut self, radians: f32) -> Result<(), VehicleError> {
        if !(radians.is_finite() && (0.0..=std::f32::consts::PI).contains(&radians)) {
            return Err(VehicleError::InvalidValue(MAX_PITCH_ROLL_RULE));
        }
        // SAFETY: as in `set_gravity`.
        unsafe { JPH_VehicleConstraint_SetMaxPitchRollAngle(self.ptr(), radians) };
        Ok(())
    }

    /// Replaces the collision tester, checked against this vehicle's wheels as at creation. The
    /// next step tests the wheels with it.
    /// Not part of [`WorldState`](crate::WorldState):
    /// [`PhysicsWorld::restore_state`](crate::PhysicsWorld::restore_state) does not undo it.
    pub fn set_collision_tester(
        &mut self,
        tester: VehicleCollisionTester,
    ) -> Result<(), VehicleError> {
        tester.validate(self.object_layer_count, self.entry.wheels.iter().copied())?;
        install_tester(self.entry, tester);
        Ok(())
    }
}

impl VehicleMut<'_, WheeledVehicle> {
    /// Sets what the driver asks for the next steps; see [`DriverInput`] for the ranges.
    pub fn set_driver_input(&mut self, input: DriverInput) -> Result<(), VehicleError> {
        input.validate()?;
        // SAFETY: a wheeled vehicle's controller is a `WheeledVehicleController`, which derives
        // from `VehicleController` with single inheritance; the world is borrowed mutably
        // through this view.
        unsafe { input.apply(self.controller().cast()) };
        Ok(())
    }

    /// Shares each tyre's grip between along and across, as a real tyre's is (a friction
    /// circle, Jolt `WheeledVehicleController::SetTireMaxImpulseCallback`): a wheel spinning or
    /// locked grips little across, and one sliding across grips little along. Jolt's own gives
    /// each direction its whole curve whatever the other does. For wheels on the shape of
    /// Jolt's default curves (`WheelSettings::DEFAULT_LONGITUDINAL_FRICTION` and
    /// `DEFAULT_LATERAL_FRICTION`, their friction scaled or not), the along curve's peak at
    /// `peak_along` (Jolt's 0.06) and its fall to the slide's grip at 10/3 of that, as its own.
    /// Not part of [`WorldState`](crate::WorldState). Added in gorymatter's vendored copy (D-110).
    pub fn share_tire_grip(&mut self, peak_along: f32) {
        let along = crate::WheelSettings::DEFAULT_LONGITUDINAL_FRICTION;
        let across = crate::WheelSettings::DEFAULT_LATERAL_FRICTION;
        let k = peak_along / along[1].0;
        let slips = Box::new([along[1].0 * k, along[2].0 * k, across[1].0, across[2].0]);
        let data = (&*slips as *const [f32; 4]).cast_mut().cast();
        // SAFETY: as in `set_driver_input`. The callback keeps nothing and only reads `slips`,
        // which this vehicle's entry holds until it is dropped after the constraint (and so the
        // controller and its callback) or replaced after the new callback is set; it may run on
        // any of the solver's threads.
        unsafe {
            JPH_WheeledVehicleController_SetTireMaxImpulseCallback(
                self.controller().cast(),
                Some(shared_grip),
                data,
            );
        }
        self.entry.grip = Some(slips);
    }
}

/// A wheel's tyre as Jolt has it (`VehicleMut::tyre`, `set_tyre`): its radius (m), its friction
/// along (slip ratio, friction) and across (slip angle in degrees, friction), and its angular
/// damping (1/s). Added in gorymatter's vendored copy (D-165).
#[derive(Clone, Debug, PartialEq)]
pub struct Tyre {
    /// Its radius, m.
    pub radius: f32,
    /// Its friction along against the slip ratio.
    pub along: Vec<(f32, f32)>,
    /// Its friction across against the slip angle, degrees.
    pub across: Vec<(f32, f32)>,
    /// How fast its spin dies by itself, 1/s.
    pub angular_damping: f32,
}

/// A tyre's grip shared between along and across (`VehicleMut::share_tire_grip`). Each slip is
/// taken as a share of where its curve peaks (`user`: along, a slip ratio, Jolt's 0.06; across,
/// degrees, 3; then where each falls to its slide's grip),
/// and the two together, `s`, as one slip in the direction they make: the grip is each curve's
/// at `s`, split between along and across as the two shares are. Below the peak (`s` up to 1)
/// the curves rise in a straight line, so this is what each curve gives on its own; past it,
/// the two take from one grip.
#[allow(clippy::too_many_arguments)]
unsafe extern "C" fn shared_grip(
    user: *mut std::os::raw::c_void,
    _wheel: u32,
    out_longitudinal: *mut f32,
    out_lateral: *mut f32,
    suspension: f32,
    longitudinal: f32,
    lateral: f32,
    longitudinal_slip: f32,
    lateral_slip: f32,
    _dt: f32,
) {
    let mut along = crate::WheelSettings::DEFAULT_LONGITUDINAL_FRICTION;
    let mut across = crate::WheelSettings::DEFAULT_LATERAL_FRICTION;
    if !user.is_null() {
        // SAFETY: `share_tire_grip` hands four floats its vehicle keeps while this is set.
        let [ap, ae, cp, ce] = unsafe { *(user as *const [f32; 4]) };
        (along[1].0, along[2].0, across[1].0, across[2].0) = (ap, ae, cp, ce);
    }
    let sx = (longitudinal_slip / along[1].0).max(0.0);
    let sy = (lateral_slip.to_degrees() / across[1].0).max(0.0);
    let s = (sx * sx + sy * sy).sqrt();
    let (rx, ry) = if s.is_finite() && s > 1.0 {
        (
            per_slip(&along, s) / per_slip(&along, sx),
            per_slip(&across, s) / per_slip(&across, sy),
        )
    } else {
        (1.0, 1.0)
    };
    // SAFETY: Jolt hands two live floats to write.
    unsafe {
        *out_longitudinal = longitudinal * suspension * rx;
        *out_lateral = lateral * suspension * ry;
    }
}

/// A three-point curve `[(0, 0), (peak, top), (end, slide)]`'s friction at `u` times its peak's
/// slip, over its top and over `u`: 1 up to the peak, falling past it.
fn per_slip(curve: &[(f32, f32); 3], u: f32) -> f32 {
    if u <= 1.0 {
        return 1.0;
    }
    let [_, (peak, top), (end, slide)] = *curve;
    let x = u * peak;
    let f = if x >= end {
        slide
    } else {
        top + (slide - top) * (x - peak) / (end - peak)
    };
    f / top / u
}

/// Where a tyre's longitudinal slip starts to count as a slide for
/// [`VehicleMut::set_sliding_tyres`] (the end of Jolt's default longitudinal friction curve),
/// and where it is all slide.
pub const SLIDE_FROM: f32 = 0.2;
pub const SLIDE_FULL: f32 = 0.6;

/// [`VehicleMut::set_sliding_tyres`]' tyre: Jolt's limits (friction times the suspension's
/// impulse) up to [`SLIDE_FROM`] of longitudinal slip, the sliding friction split along the
/// slide from [`SLIDE_FULL`], blended between.
unsafe extern "C" fn sliding_tyre(
    _: *mut std::os::raw::c_void,
    _: u32,
    out_longitudinal: *mut f32,
    out_lateral: *mut f32,
    suspension: f32,
    longitudinal_friction: f32,
    lateral_friction: f32,
    longitudinal_slip: f32,
    lateral_slip: f32,
    _: f32,
) {
    let (along, across) = sliding_limits(
        suspension,
        longitudinal_friction,
        lateral_friction,
        longitudinal_slip,
        lateral_slip,
    );
    // SAFETY: Jolt passes the two out values live (references in its callback).
    unsafe {
        *out_longitudinal = along;
        *out_lateral = across;
    }
}

/// The sliding tyre's two limits (see [`sliding_tyre`]): the suspension's impulse, the
/// frictions along and across from Jolt's curves, the longitudinal slip (0 rolling, 1 locked)
/// and the slip angle (radians, 0 to π/2).
pub fn sliding_limits(
    suspension: f32,
    longitudinal_friction: f32,
    lateral_friction: f32,
    longitudinal_slip: f32,
    lateral_slip: f32,
) -> (f32, f32) {
    let (along, across) = (
        longitudinal_friction * suspension,
        lateral_friction * suspension,
    );
    if !(longitudinal_slip > SLIDE_FROM) {
        return (along, across);
    }
    let k = ((longitudinal_slip - SLIDE_FROM) / (SLIDE_FULL - SLIDE_FROM)).clamp(0.0, 1.0);
    let side = lateral_slip.clamp(0.0, 1.5).tan();
    let len = (longitudinal_slip * longitudinal_slip + side * side).sqrt().max(1e-6);
    let slide = longitudinal_friction * suspension;
    (
        along + (slide * longitudinal_slip / len - along) * k,
        across + (slide * side / len - across) * k,
    )
}

