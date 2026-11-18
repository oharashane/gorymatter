//! The cyber truck's battery (D-74; the owner, 2026-11-03, on "the cyber truck is almost too
//! good": "for now let's do the battery idea, minimal hud, just a small phone-like battery icon
//! that turns red when on low, and let's use power fairly quickly").
//!
//! The battery holds `CAPACITY` kWh (the world's setting `battery`, D-75). Each tick its motor gives what Jolt's engine gives, the
//! throttle times its torque at its speed (`electric_curve`) times that speed, and the battery
//! pays that over `EFFICIENCY`. Braking, by S or by D-52's regeneration off the gas, the motor
//! brakes it by `electric::REGEN` and `REGEN_BACK` of that power comes back. Standing still
//! nothing drains. Under `LIMP` of full the motor limps, its power held to `LIMP_POWER`,
//! until a charger has it back over `LIMP_UNTIL`; at nothing it still limps, so it can
//! always creep to a charger. Parked (slower than `CHARGE_STILL`) with its body within
//! `CHARGE_REACH` of a charging post (`city::Charger`: one at the car lot by its bay, one at the
//! auto shop, and since D-167 two in the race track's pit stop, along the pit wall), it fills
//! in `CHARGE_SECS` from empty (the setting `charge_secs`); the repair bay
//! fills it too (`worn`), and a
//! truck built new starts full.
//!
//! The roadster (D-145) runs on the same battery, its size its own setting (`roadster_battery`,
//! `capacity`); every other electric car's is the cyber truck's. A post fills either from empty in
//! the same `charge_secs`, whatever it holds.

use super::*;

/// What a full battery holds by default, kWh (`the_battery_flat_out`, `the_battery_in_town`;
/// the owner, having driven 23: "cyber truck needs much smaller battery, like 30s at full
/// throttle, 1 minute at moderate usage"; it was 6 then; and, 2026-11-11, "and move the
/// cybertruck to more like a 90sec battery (similar for roadster)", D-145). The world's setting
/// `battery` holds it now.
pub(crate) const CAPACITY: f32 = 14.5;
/// What a full battery holds in vehicle `model`, kWh, as the world's settings have it: the
/// roadster's its own (D-145), every other electric car's the cyber truck's.
pub(crate) fn capacity(settings: &settings::Live, model: &str) -> f32 {
    if crate::roadster::is_roadster(model) {
        settings.get(settings::K::RoadsterBattery)
    } else {
        settings.get(settings::K::Battery)
    }
}

/// The motor and its electronics: the mechanical power out over what the battery gives.
pub(crate) const EFFICIENCY: f32 = 0.9;
/// The share of the motor's braking power (`electric::REGEN` times the mass times the speed)
/// that comes back into the battery.
pub(crate) const REGEN_BACK: f32 = 0.6;
/// Under this share of full the icon is red.
pub(crate) const LOW: f32 = 0.2;
/// Under this share the motor limps, held to `LIMP_POWER` kW, until charged past
/// `LIMP_UNTIL` (so what braking puts back does not flick it in and out). Holding 29.7 km/h on
/// the flat took 12.9 kW (`holding_a_speed`).
pub(crate) const LIMP: f32 = 0.05;
pub(crate) const LIMP_UNTIL: f32 = 0.08;
pub(crate) const LIMP_POWER: f32 = 13.0;
/// A post charges a vehicle whose body is within this of it (m), parked: slower than
/// `CHARGE_STILL` (m/s); from empty to full in `CHARGE_SECS` by default (the setting
/// `charge_secs`).
pub(crate) const CHARGE_REACH: f32 = 2.0;
pub(crate) const CHARGE_STILL: f32 = 0.5;
pub(crate) const CHARGE_SECS: f32 = 20.0;
/// The chargers are looked at every this many ticks. A vehicle at a post says so (an event,
/// for the post's light and cable on the page) every `CHARGE_SAY` ticks while it fills, every
/// `CHARGE_SAY_FULL` once full and still there.
const CHARGE_EVERY: u64 = 10;
const CHARGE_SAY: u64 = 30;
const CHARGE_SAY_FULL: u64 = 120;

/// An electric vehicle's battery (every vehicle has one; only an electric motor uses it).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Battery {
    /// Its charge, a share of full.
    pub(crate) charge: f32,
    /// Limping: since it fell under `LIMP`, until it is charged past `LIMP_UNTIL`.
    pub(crate) limp: bool,
    /// The charging post it is parked at, and whether it is filling there.
    pub(crate) post: Option<usize>,
    pub(crate) filling: bool,
    /// What it has given the motor and taken back from braking since it was built, kWh.
    pub(crate) drawn: f32,
    pub(crate) back: f32,
    /// Someone in it when the chargers last looked (for `PLAY_CHARGE`).
    driven: bool,
    /// Its motor and pack's heat (°C, fire2), the motor's current since it was last warmed (the
    /// square of its share of the most, times seconds), a short in its crushed cells (W), and
    /// whether it has said it sparks.
    pub(crate) heat: f32,
    pub(crate) load: f32,
    /// Its motor's windings (°C, fire3), and whether it has given its warning sparks since it was
    /// last cool, and the rounds of the burst still to come.
    pub(crate) motor: f32,
    /// The hottest its motor has been (°C), for the measures.
    pub(crate) motor_most: f32,
    pub(crate) warned: bool,
    pub(crate) burst: u8,
    pub(crate) fault: f32,
    pub(crate) sparked: bool,
}

impl Default for Battery {
    /// A full one, as a new vehicle has.
    fn default() -> Self {
        Battery {
            charge: 1.0,
            limp: false,
            post: None,
            filling: false,
            drawn: 0.0,
            back: 0.0,
            driven: false,
            heat: crate::fire::AMBIENT,
            load: 0.0,
            motor: crate::fire::AMBIENT,
            motor_most: crate::fire::AMBIENT,
            warned: false,
            burst: 0,
            fault: 0.0,
            sparked: false,
        }
    }
}

impl Battery {
    /// One tick of a battery of `capacity` kWh: the motor giving `out` W and braking with
    /// `braking` W. Draws `out` over `EFFICIENCY`, takes back `REGEN_BACK` of `braking`.
    pub(crate) fn tick(&mut self, out: f32, braking: f32, capacity: f32) {
        let j = |w: f32| w.max(0.0) * DT / 3.6e6;
        let (drawn, back) = (j(out) / EFFICIENCY, j(braking) * REGEN_BACK);
        self.drawn += drawn;
        self.back += back;
        self.charge = (self.charge + (back - drawn) / capacity.max(0.01)).clamp(0.0, 1.0);
        if self.charge < LIMP {
            self.limp = true;
        }
    }

    /// Its pack over `secs` (fire3): only a crushed pack's short heats it (fire2's crash rule); its
    /// cooling sheds heat by how much hotter than the air it is. Its motor is its own
    /// (`Battery::motor_warm`).
    pub(crate) fn warm(&mut self, secs: f32, rated: f32) {
        let air = crate::fire::AMBIENT;
        let cool = cooling(rated);
        self.heat += (self.fault - cool * (self.heat - air)) / (cool * HOT_SECS) * secs;
        self.heat = self.heat.max(air);
    }

    /// Its motor over `secs` (fire3; the owner: "it should be tied to engine heat basically, so
    /// only sustained 95% full throttle should make it overheat"): its windings heat with the square
    /// of its current (the pedal's share, after the battery's limp) and shed heat to its coolant at
    /// all times by how much hotter than the air they are. Alike in every electric: held at a
    /// share `p` of the pedal it would settle `p² / MOTOR_AT` of the way from the air to
    /// `MOTOR_FAILS`, so under about 93% of the pedal it never gets there; `MOTOR_SECS` the time it
    /// takes to come most of the way up, `overheat::COOL_SECS` back down (D-188's fourth addition).
    pub(crate) fn motor_warm(&mut self, secs: f32) {
        let share = (self.load / secs.max(1e-3)).clamp(0.0, 1.0);
        self.load = 0.0;
        let air = crate::fire::AMBIENT;
        let settle = air + share / MOTOR_AT * (MOTOR_FAILS - air);
        // (heating most of the way in `MOTOR_SECS`, cooling in `overheat::COOL_SECS`: D-188's
        // fourth addition, "cool off slowly")
        self.motor = crate::overheat::toward(self.motor, settle, secs, MOTOR_SECS);
        self.motor = self.motor.max(air);
        self.motor_most = self.motor_most.max(self.motor);
    }

    /// Charged by a post for `secs`, one that fills it from empty in `full_in` s.
    fn fill(&mut self, secs: f32, full_in: f32) {
        self.charge = (self.charge + secs / full_in.max(0.1)).min(1.0);
        if self.charge >= LIMP_UNTIL {
            self.limp = false;
        }
    }

    /// What the snapshot says of it (D-74, a byte as the dials are): its charge in percent,
    /// and 128 more while a post fills it.
    /// Nothing left reads 0, and only then (D-96: flat, it does not start, and its gauge
    /// blinks red); anything left reads 1 or more.
    pub(crate) fn byte(&self) -> u8 {
        let pct = (self.charge * 100.0).round().clamp(0.0, 100.0) as u8;
        let pct = if self.charge > 0.0 { pct.max(1) } else { 0 };
        pct | if self.filling { 128 } else { 0 }
    }
}

/// An electric motor's torque, as a share of its most, at `rpm` (Jolt reads the curve straight
/// between its points, against the share of the top rpm).
fn curve_at(file: &VehicleFile, rpm: f32) -> f32 {
    let e = &file.engine;
    let curve = vehicle::electric_curve(e.torque, e.power, e.rpm[1]);
    let x = (rpm / e.rpm[1].max(1.0)).clamp(0.0, 1.0);
    for w in curve.windows(2) {
        let ((x0, y0), (x1, y1)) = (w[0], w[1]);
        if x <= x1 {
            let k = if x1 > x0 { (x - x0) / (x1 - x0) } else { 1.0 };
            return y0 + (y1 - y0) * k.clamp(0.0, 1.0);
        }
    }
    curve.last().map_or(0.0, |p| p.1)
}

/// What the motor gives at `rpm` with the throttle at `forward` (Jolt's engine: the throttle
/// times its most torque times the curve there), W.
pub(crate) fn motor_power(file: &VehicleFile, forward: f32, rpm: f32) -> f32 {
    let torque = forward.max(0.0) * file.engine.torque * curve_at(file, rpm);
    torque * rpm.abs() * std::f32::consts::TAU / 60.0
}

/// The throttle the battery allows: limping, as much of `forward` as keeps the motor under
/// `LIMP_POWER` at `rpm` (all its torque from a standstill, until that power).
pub(crate) fn throttle(file: &VehicleFile, b: &Battery, forward: f32, rpm: f32) -> f32 {
    if !b.limp {
        return forward;
    }
    let most = LIMP_POWER * 1000.0;
    let full = motor_power(file, 1.0, rpm);
    if full <= most {
        forward
    } else {
        forward.min(most / full)
    }
}

/// The motor's heat (fire3): its windings fail (their insulation's class H, 180 °C) at
/// `MOTOR_FAILS` and it catches; it warns from `MOTOR_WARN` with a burst of sparks; held at the
/// pedal's full share it would settle `1 / MOTOR_AT` of the way from the air to failing (the pedal's
/// share whose square is `MOTOR_AT` would settle at failing: 0.927, between 90% which never fails
/// and 95% which does), coming most of the way in `MOTOR_SECS` (s); it cools below `MOTOR_WARN`
/// less `MOTOR_REARM` before it warns again.
pub(crate) const MOTOR_FAILS: f32 = 180.0;
pub(crate) const MOTOR_WARN: f32 = 172.0;
pub(crate) const MOTOR_AT: f32 = 0.86;
pub(crate) const MOTOR_SECS: f32 = 10.0;
pub(crate) const MOTOR_REARM: f32 = 20.0;
/// A robot at the wheel (the race's, a cab's, D-154's) never overheats its car (fire4: "robots
/// are perfect"): from `ROBOT_EASE_FROM` it holds the pedal to the share that would settle the motor
/// at `ROBOT_HOLD`, under the warning, eased in on the way there. Players get no such help. (160 and
/// 168 °C until D-188's fourth addition slowed the cooling: held at 168 °C the motor no longer fell
/// back between corners, the robot raced its second lap on a held-back pedal, and the roadster went
/// into a wall at 180 km/h; from 150 to 160 °C it finished its three laps.)
pub(crate) const ROBOT_EASE_FROM: f32 = 150.0;
pub(crate) const ROBOT_HOLD: f32 = 160.0;

/// The pedal a robot at the wheel gives for `forward` (`ROBOT_EASE_FROM`, fire4).
pub(crate) fn robot_eases(b: &Battery, forward: f32) -> f32 {
    if b.motor < ROBOT_EASE_FROM {
        return forward;
    }
    // (eased in over the way from `ROBOT_EASE_FROM` to `ROBOT_HOLD`, not all at once)
    let air = crate::fire::AMBIENT;
    let hold = (MOTOR_AT * (ROBOT_HOLD - air) / (MOTOR_FAILS - air)).sqrt();
    let k = ((b.motor - ROBOT_EASE_FROM) / (ROBOT_HOLD - ROBOT_EASE_FROM)).clamp(0.0, 1.0);
    forward.min(1.0 - (1.0 - hold) * k)
}

/// The pack's heat (fire2): it sparks from `SPARKS_AT` (°C) and its cells run away from
/// `RUNAWAY_AT` (a lithium-ion cell's separator gives about there); at full power its heat would
/// settle `HOT_MARGIN` times as far over the air as `RUNAWAY_AT` is, and it comes most of the way in
/// `HOT_SECS` (s).
pub(crate) const SPARKS_AT: f32 = 120.0;
pub(crate) const RUNAWAY_AT: f32 = 150.0;
pub(crate) const HOT_MARGIN: f32 = 1.12;
pub(crate) const HOT_SECS: f32 = 27.0;
/// What its cooling sheds, W per K over the air, for a motor of `rated` kW.
pub(crate) fn cooling(rated: f32) -> f32 {
    (1.0 / EFFICIENCY - 1.0) * rated * 1000.0 / (HOT_MARGIN * (RUNAWAY_AT - crate::fire::AMBIENT))
}
/// A crushed pack's short (W) for a motor of `rated` kW: enough to carry it 300 K over the air,
/// so from the air it sparks in a few seconds and runs away soon after.
pub(crate) fn short_heat(rated: f32) -> f32 {
    cooling(rated) * 300.0
}

/// How far `p` (on the ground) is from the footprint of a vehicle at `at`, turned `r`, of the
/// half sizes (across, along) `half`; and the point of its side nearest `p`, `up` m up.
fn to_body(p: Vec3, at: Vec3, r: Quat, half: [f32; 2], up: f32) -> (f32, Vec3) {
    let local = r.inverse() * (p - at);
    let near = Vec3::new(
        local.x.clamp(-half[0], half[0]),
        up,
        local.z.clamp(-half[1], half[1]),
    );
    let gap = Vec3::new(local.x - near.x, 0.0, local.z - near.z).length();
    (gap, at + r * near)
}

impl Game {
    /// The charging posts' solid parts (`city::Charger`), static, as the city's are, made after
    /// everything else so the town's bodies are made as they were before them.
    pub(crate) fn make_chargers(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        // (its parts lie before the range's and the alleys' walls, D-66, D-100)
        let end = self.city.parts.len()
            - self.city.track_parts
            - self.city.last_parts
            - self.city.raised_parts
            - self.city.alley_parts
            - self.city.range_parts;
        for p in &self.city.parts[end - self.city.charger_parts..end] {
            if let city::Part::Box { b, .. } = p {
                let half = Vec3::new(b[3] - b[0], b[4] - b[1], b[5] - b[2]) / 2.0;
                let c = Vec3::new(b[0] + b[3], b[1] + b[4], b[2] + b[5]) / 2.0;
                self.world.create_body(
                    &Shape::new_box(half.max(Vec3::splat(0.02)).into())?,
                    &BodySettings::new_static().position(v3(c)).friction(0.8),
                )?;
            }
        }
        Ok(())
    }

    /// The pit stop's two charging posts (D-167, `city::City::pit_charger_parts`: the town's
    /// last parts, the end of the race track's), static compounds as the city's solids are, made
    /// at the very end of the first step so every body made before them keeps its number. None
    /// where the track is left out (`PLAY_NO_TRACK`), nor with `PLAY_NO_PIT_CHARGER=1` (for a
    /// scene whose dice they turn; a car still charges where they would stand).
    pub(crate) fn make_pit_charger(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if std::env::var_os("PLAY_NO_TRACK").is_some()
            || std::env::var_os("PLAY_NO_PIT_CHARGER").is_some()
            || self.city.pit_charger_parts == 0
        {
            return Ok(());
        }
        let len = self.city.parts.len();
        let mut shapes = Vec::new();
        for p in &self.city.parts[len - self.city.pit_charger_parts..] {
            if let Some(s) = breakables::static_shape(p)? {
                shapes.push(s);
            }
        }
        let n = shapes.len();
        self.compounds(shapes)?;
        println!("play: the pit stop's charging posts: {n} solid parts");
        Ok(())
    }

    /// Where a vehicle of `file` stands in pit charging bay `bay` (0 the first after the way in,
    /// 1 the second): its middle on the ground, in the bay's middle, and its heading (degrees:
    /// west, the pit lane's way).
    pub(crate) fn pit_bay_place(&self, bay: usize) -> Option<(Vec3, f32)> {
        let [x0, z0, x1, z1] = *self.city.pits.as_ref()?.charge.get(bay)?;
        let at = Vec3::new((x0 + x1) / 2.0, 0.0, (z0 + z1) / 2.0);
        Some((at.with_y(self.floor_at(at.x, at.z, 2.0)), -90.0))
    }

    /// For pictures, `PLAY_PIT_CHARGE_DEMO=model[+model][,share[,secs]]`: `secs` s in (3 by
    /// default) a fresh `model` stands in the pit stop's first charging bay (and the second
    /// model in the second), facing down the lane, its battery at `share` of full (0.2 by
    /// default; `trackcar`: the ready track car, electric).
    pub(crate) fn pit_charge_demo(&mut self) {
        let Ok(v) = std::env::var("PLAY_PIT_CHARGE_DEMO") else {
            return;
        };
        let f: Vec<&str> = v.split(',').collect();
        let secs = f.get(2).and_then(|s| s.parse::<f32>().ok()).unwrap_or(3.0);
        if self.tick != (secs / DT) as u64 {
            return;
        }
        let share = f.get(1).and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.2);
        for (bay, model) in f[0].split('+').enumerate() {
            let Some((at, heading)) = self.pit_bay_place(bay) else {
                return;
            };
            let model: &'static str = Box::leak(model.to_string().into_boxed_str());
            let mut file = match vehicle::load(&self.root.join(vehicle::model_path(model))) {
                Ok(file) => file,
                Err(e) => return eprintln!("play: PLAY_PIT_CHARGE_DEMO: {}", e.join("; ")),
            };
            tune(&mut file);
            let spec = crate::ready::spec_of(model);
            if let Some(s) = spec {
                s.apply(&mut file);
            }
            let group = self.vehs.len() as u32 + 1;
            match self.spawn_vehicle(model, file, group, at, heading, false, None) {
                Ok(slot) => {
                    let v = &mut self.vehs[slot];
                    v.spec = spec;
                    v.battery.charge = share.clamp(0.0, 1.0);
                    v.battery.limp = v.battery.charge < LIMP;
                    println!(
                        "play: the pit charge demo: a {model} in the pit stop's charging bay {bay}, its battery at {:.0}%",
                        share * 100.0
                    );
                }
                Err(e) => eprintln!("play: PLAY_PIT_CHARGE_DEMO: {e}"),
            }
        }
    }

    /// The charging posts at work (every `CHARGE_EVERY` ticks, from `places`): each electric
    /// vehicle parked by one fills, and says so.
    pub(crate) fn chargers(&mut self) {
        if self.tick % CHARGE_EVERY != 0 || self.city.chargers.is_empty() {
            return;
        }
        // (`PLAY_CHARGE=share` sets an electric vehicle's charge as someone gets in: for
        // looking at the page's icon and the chargers without driving it flat first)
        let set = std::env::var("PLAY_CHARGE")
            .ok()
            .and_then(|v| v.parse::<f32>().ok());
        for v in self.vehs.iter_mut().filter(|v| v.file.engine.electric) {
            let driven = v.driver.is_some();
            if let Some(c) = set
                && driven
                && !v.battery.driven
            {
                v.battery.charge = c.clamp(0.0, 1.0);
                v.battery.limp = v.battery.charge < LIMP;
            }
            v.battery.driven = driven;
        }
        let secs = CHARGE_EVERY as f32 * DT;
        let full_in = self.settings.get(settings::K::ChargeSecs);
        for slot in 0..self.vehs.len() {
            if !self.vehs[slot].file.engine.electric {
                continue;
            }
            let v = &self.vehs[slot];
            let c = v.built.chassis;
            let Some(((at, r), vel)) = pose(&self.world, c).zip(
                self.world
                    .body(c)
                    .ok()
                    .map(|b| Vec3::from(b.linear_velocity())),
            ) else {
                continue;
            };
            let half = [v.file.chassis.size[0] / 2.0, v.file.chassis.size[2] / 2.0];
            // the nearest post within reach, parked, not burning
            let near = (vel.length() < CHARGE_STILL && !v.burning)
                .then(|| {
                    self.city
                        .chargers
                        .iter()
                        .enumerate()
                        .map(|(i, ch)| {
                            let (gap, to) = to_body(Vec3::from(ch.at), at, r, half, 0.95);
                            (i, gap, to)
                        })
                        .filter(|(_, gap, _)| *gap <= CHARGE_REACH)
                        .min_by(|a, b| a.1.total_cmp(&b.1))
                })
                .flatten();
            let was = self.vehs[slot].battery.post;
            let b = &mut self.vehs[slot].battery;
            b.post = near.map(|n| n.0);
            b.filling = near.is_some() && b.charge < 1.0;
            if b.filling {
                b.fill(secs, full_in);
            }
            let (filling, level) = (b.filling, b.charge);
            let every = if filling { CHARGE_SAY } else { CHARGE_SAY_FULL };
            if let Some((i, _, to)) = near
                && (was != Some(i) || self.tick % every == 0)
            {
                // (`ttl`: how long the page shows it without hearing again, s)
                let plug = Vec3::from(self.city.chargers[i].plug);
                let ttl = every as f32 * DT + 0.6;
                self.event(
                    "charge",
                    plug,
                    json!({"post": i, "veh": slot, "to": [to.x, to.y, to.z],
                           "level": (level * 100.0).round() / 100.0, "filling": filling,
                           "ttl": ttl}),
                );
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A game with player 0 in a fresh cyber truck at one end of a floor 3.3 km long, facing
    /// along it, settled; its slot. (`wrap` keeps it on the floor.)
    fn on_a_long_floor() -> (Game, usize) {
        on_a_long_floor_in("cyber")
    }

    /// `on_a_long_floor` in a fresh `model` (the roadster's made at the first step, D-145).
    pub(crate) fn on_a_long_floor_in(model: &'static str) -> (Game, usize) {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        g.join(tx);
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(60.0, 1.0, 1650.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(1000.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        // (a test's game makes a cybercab only when asked, D-148, at the first step with the
        // roadster; let go of, so the player drives it: fire2)
        g.cabs.on = model == crate::cab::MODEL;
        if !g.vehs.iter().any(|v| v.model == model) {
            g.step();
        }
        g.cabs.cabs.clear();
        let slot = g.vehs.iter().position(|v| v.model == model).expect("one");
        let group = g.vehs[slot].group;
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
        tune(&mut file);
        g.despawn_vehicle(slot);
        g.spawn_vehicle(
            model,
            file,
            group,
            Vec3::new(1000.0, 0.0, -1550.0),
            0.0,
            false,
            None,
        )
        .unwrap();
        for _ in 0..60 {
            g.step();
        }
        g.enter_running(0, slot).expect("in it");
        for _ in 0..30 {
            g.step();
        }
        (g, slot)
    }

    /// One step, and the truck kept on the floor: steered along its middle line (a driver's
    /// small hand on the wheel: left alone, flat out, it drifted 64.8 m to its left in 5.76 km
    /// and went over the edge), and once it is 1450 m along all of it (its body, its seats,
    /// its driver's) moved back 2900 m, going as it was. The metres it went this step.
    pub(crate) fn step(g: &mut Game, slot: usize) -> f32 {
        let c = g.vehs[slot].built.chassis;
        let (was, r) = pose(&g.world, c).unwrap_or((Vec3::ZERO, Quat::IDENTITY));
        let off = (was.x - 1000.0) * 0.01 + (r * Vec3::Z).x * 0.5;
        g.players[0].input.s = off.clamp(-0.2, 0.2);
        g.step();
        let now = pose(&g.world, c).map_or(Vec3::ZERO, |p| p.0);
        if now.z > 1450.0 {
            let v = &g.vehs[slot];
            let bodies: Vec<BodyId> = std::iter::once(c)
                .chain(v.built.panels.iter().map(|p| p.body))
                .chain(v.seat.as_ref().map(|s| s.body))
                .collect();
            for b in bodies {
                if let Ok(mut b) = g.world.body_mut(b) {
                    let p = b.position();
                    let _ = b.set_position(
                        RVec3::new(p.x, p.y, p.z - 2900.0),
                        oxijolt::Activation::Activate,
                    );
                }
            }
        }
        (now - was).with_y(0.0).length()
    }

    /// Vehicle `slot`'s speed along its nose, m/s.
    fn forward(g: &Game, slot: usize) -> f32 {
        let c = g.vehs[slot].built.chassis;
        pose(&g.world, c)
            .zip(g.world.body(c).ok())
            .map_or(0.0, |((_, r), b)| {
                Vec3::from(b.linear_velocity()).dot(r * Vec3::Z)
            })
    }

    fn at(g: &Game, slot: usize) -> Vec3 {
        pose(&g.world, g.vehs[slot].built.chassis).map_or(Vec3::NAN, |p| p.0)
    }

    /// What it takes to hold each speed on the flat (the throttle eased to it, 20 s; the
    /// motor's power over the last 5 s): what `LIMP_POWER` was chosen from. Run by hand.
    #[test]
    #[ignore]
    fn holding_a_speed() {
        for kmh in [15.0f32, 20.0, 25.0, 30.0, 40.0, 60.0, 100.0, 150.0] {
            let (mut g, slot) = on_a_long_floor();
            let (mut sum, mut n) = (0.0f32, 0);
            for i in 0..1200 {
                let err = kmh / 3.6 - forward(&g, slot);
                g.players[0].input.f = (err * 0.5).clamp(-0.05, 1.0);
                step(&mut g, slot);
                g.vehs[slot].battery.charge = 1.0;
                if i >= 900 {
                    let v = &g.vehs[slot];
                    let f = g.players[0].input.f.max(0.0);
                    sum += motor_power(&v.file, f, v.revs);
                    n += 1;
                }
            }
            println!(
                "HOLD {kmh} km/h: {:.1} km/h, the motor {:.1} kW ({:.1}% of its power)",
                forward(&g, slot) * 3.6,
                sum / n as f32 / 1000.0,
                sum / n as f32 / (10.0 * g.vehs[slot].file.engine.power)
            );
        }
    }

    /// In town, from a full battery until it limps: gently (W to 50 km/h, off the gas to 30,
    /// W to 50, off to 30, S to a stop, 4 s standing) and briskly (W to 90, S to 30 for a
    /// corner, W to 90, S to a stop, 2 s standing), over and over: minutes until the icon is
    /// red and until it limps, how far, what it drew and what braking gave back. Run by hand
    /// (simulated, the gentle one is long).
    #[test]
    #[ignore]
    fn the_battery_in_town() {
        for (name, top, low, brake_low, stand) in [
            ("briskly", 90.0f32, 30.0f32, true, 2.0f32),
            ("gently", 50.0, 30.0, false, 4.0),
        ] {
            let (mut g, slot) = on_a_long_floor();
            // (ticks, metres, the minutes and metres when the icon went red)
            let mut went = (0u32, 0.0f32, None::<(f32, f32)>);
            let run = |g: &mut Game,
                       went: &mut (u32, f32, Option<(f32, f32)>),
                       f: f32,
                       until: &dyn Fn(&Game) -> bool,
                       n: u32| {
                g.players[0].input.f = f;
                let mut k = 0;
                while !until(g) && (n == 0 || k < n) {
                    went.1 += step(g, slot);
                    went.0 += 1;
                    k += 1;
                    if went.2.is_none() && g.vehs[slot].battery.charge < LOW {
                        went.2 = Some((went.0 as f32 * DT / 60.0, went.1));
                    }
                }
            };
            let mut stops = 0;
            while !g.vehs[slot].battery.limp && went.0 < 60 * 3600 {
                for _ in 0..2 {
                    let up = |g: &Game| forward(g, slot) * 3.6 >= top || g.vehs[slot].battery.limp;
                    run(&mut g, &mut went, 1.0, &up, 0);
                    let off = if brake_low { -1.0 } else { 0.0 };
                    run(
                        &mut g,
                        &mut went,
                        off,
                        &|g| forward(g, slot) * 3.6 <= low,
                        0,
                    );
                }
                run(&mut g, &mut went, -1.0, &|g| forward(g, slot) <= 0.05, 0);
                run(&mut g, &mut went, 0.0, &|_| false, (stand / DT) as u32);
                stops += 1;
            }
            let (t, far, red) = went;
            let b = g.vehs[slot].battery;
            let red = red.unwrap_or((f32::NAN, f32::NAN));
            println!(
                "TOWN {name}, {CAPACITY} kWh: red after {:.2} min ({:.0} m), limping after {:.2} min, {stops} stops, {:.0} m; drawn {:.2} kWh, back {:.2}",
                red.0,
                red.1,
                t as f32 * DT / 60.0,
                far,
                b.drawn,
                b.back
            );
        }
    }

    /// A cyber truck set down new in a slot of its own at `at` facing `heading` degrees, the
    /// settled game's; its slot.
    fn set_down(g: &mut Game, at: Vec3, heading: f32) -> usize {
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path("cyber"))).unwrap();
        tune(&mut file);
        let slot = g.vehs.len();
        let floor = g.floor_at(at.x, at.z, at.y + 1.5);
        g.spawn_vehicle(
            "cyber",
            file,
            slot as u32 + 1,
            at.with_y(floor),
            heading,
            false,
            None,
        )
        .unwrap()
    }

    /// What a flat out run from a full battery measured: 0 to 100 km/h (s), the top (km/h), when
    /// the icon turned red, when it limped and when it was empty (s, km/h, m), the speed each second
    /// of 20 s more at nothing (km/h).
    pub(crate) struct FlatOut {
        pub to100: Option<f32>,
        pub top: f32,
        pub limp: (f32, f32, f32),
        pub after: Vec<f32>,
    }

    /// The owner: "let's use power fairly quickly"; then (2026-11-11) "and move the cybertruck to
    /// more like a 90sec battery (similar for roadster)". Flat out from a full battery (W held on a
    /// straight from a standstill): 0 to 100 km/h and the top as with no battery; when the icon turns
    /// red (`LOW`), when it limps (`LIMP`), when it is empty, how far it went; then W held 20 s
    /// more at nothing: it crawls on, never stranded.
    #[test]
    fn the_battery_flat_out() {
        let r = flat_out("cyber", true);
        let t100 = r.to100.expect("it reaches 100 km/h");
        assert!(t100 > 3.0 && t100 < 4.0, "0 to 100 km/h in {t100} s");
        assert!(r.top > 170.0, "{} km/h at the top", r.top);
        assert!(
            r.limp.0 > 80.0 && r.limp.0 < 100.0,
            "limping after {} s",
            r.limp.0
        );
        let last = *r.after.last().unwrap();
        assert!(last > 10.0 && last < 40.0, "it crawls at {last} km/h");
    }

    /// `the_battery_flat_out` for `model`, printed; with `to_empty` false it stops a second after it
    /// limps.
    pub(crate) fn flat_out(model: &'static str, to_empty: bool) -> FlatOut {
        let (mut g, slot) = on_a_long_floor_in(model);
        // (the battery alone: held flat out, its pack would catch fire at about a minute, fire2)
        g.fire.off = true;
        let capacity = super::capacity(&g.settings, model);
        g.players[0].input.f = 1.0;
        let (mut to100, mut top, mut far) = (None, 0.0f32, 0.0f32);
        let (mut red, mut limp, mut empty) = (None, None, None);
        let mut t = 0u32;
        while empty.is_none() && t < 8 * 3600 {
            far += step(&mut g, slot);
            t += 1;
            let kmh = forward(&g, slot) * 3.6;
            top = top.max(kmh);
            let b = g.vehs[slot].battery;
            if to100.is_none() && kmh >= 100.0 {
                to100 = Some(t as f32 * DT);
            }
            if red.is_none() && b.charge < LOW {
                red = Some((t as f32 * DT, kmh, far));
            }
            if limp.is_none() && b.limp {
                limp = Some((t as f32 * DT, kmh, far));
            }
            if b.charge <= 0.0
                || (!to_empty && limp.is_some_and(|l: (f32, f32, f32)| t as f32 * DT > l.0 + 1.0))
            {
                empty = Some((t as f32 * DT, kmh, far));
            }
            if t % 300 == 0 {
                let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
                println!(
                    "BATTERY flat out at {} s: {kmh:.1} km/h, {:.1}% left, {far:.0} m (at {:.1}, {:.1}, {:.1}, upright {:.2})",
                    t / 60,
                    b.charge * 100.0,
                    p.x,
                    p.y,
                    p.z,
                    (r * Vec3::Y).y
                );
            }
        }
        let mut after = Vec::new();
        for _ in 0..20 {
            for _ in 0..60 {
                step(&mut g, slot);
            }
            after.push((forward(&g, slot) * 3.6 * 10.0).round() / 10.0);
        }
        let b = g.vehs[slot].battery;
        let (red, limp, empty) = (red.unwrap(), limp.unwrap(), empty.unwrap());
        println!(
            "BATTERY {model} flat out, {capacity} kWh: 100 km/h in {:.2} s, the top {top:.1} km/h; red at {:.1} s ({:.1} km/h, {:.0} m); limping at {:.1} s ({:.1} km/h, {:.0} m); empty at {:.1} s ({:.1} km/h, {:.0} m); then W held, km/h each second {after:?}; drawn {:.2} kWh, back {:.2}",
            to100.unwrap_or(f32::NAN),
            red.0,
            red.1,
            red.2,
            limp.0,
            limp.1,
            limp.2,
            empty.0,
            empty.1,
            empty.2,
            b.drawn,
            b.back
        );
        FlatOut {
            to100,
            top,
            limp,
            after,
        }
    }

    /// In town at the limp, from a standstill at nothing: how fast it gets going and its most.
    #[test]
    fn the_battery_limps() {
        let (mut g, slot) = on_a_long_floor();
        g.vehs[slot].battery.charge = 0.0;
        g.vehs[slot].battery.limp = true;
        g.players[0].input.f = 1.0;
        let (mut to20, mut speeds) = (None, Vec::new());
        for i in 1..=1800 {
            g.step();
            let kmh = forward(&g, slot) * 3.6;
            if to20.is_none() && kmh >= 20.0 {
                to20 = Some(i as f32 * DT);
            }
            if i % 300 == 0 {
                speeds.push((kmh * 10.0).round() / 10.0);
            }
        }
        println!(
            "BATTERY limping ({LIMP_POWER} kW of its {} kW): 20 km/h in {:.1} s; km/h every 5 s {speeds:?}",
            g.vehs[slot].file.engine.power,
            to20.unwrap_or(f32::NAN)
        );
        let last = *speeds.last().unwrap();
        assert!(last > 10.0 && last < 40.0);
    }

    /// The charging posts (D-74): one at the car lot by the cyber truck's bay, one on the auto
    /// shop's forecourt (and the pit stop's two, D-167, measured in `tests/ev.rs`). The lot's
    /// truck, empty in its bay: full in `CHARGE_SECS` and a little,
    /// saying so for the page; at the shop's post the same; 4 m off one, nothing; in the repair
    /// bay, filled. A new one is full.
    #[test]
    fn the_battery_charges_at_the_posts() {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        g.join(tx);
        let posts = g.city.chargers.clone();
        let lot = g
            .lot_slots()
            .into_iter()
            .find(|&s| g.vehs[s].model == "cyber")
            .unwrap();
        for _ in 0..60 {
            g.step();
        }
        let new = g.vehs[lot].battery.charge;
        // how long from empty to full, and what the page was told
        let fill = |g: &mut Game, slot: usize| {
            g.vehs[slot].battery.charge = 0.0;
            g.vehs[slot].battery.limp = true;
            let (mut full, mut said, mut post) = (None, 0, None);
            let mut bytes = std::collections::BTreeSet::new();
            for t in 1..=3600 {
                g.events.clear();
                g.step();
                for e in g
                    .events
                    .iter()
                    .filter(|e| e["k"] == "charge" && e["veh"] == slot)
                {
                    said += 1;
                    post = e["post"].as_u64();
                }
                let b = g.vehs[slot].battery;
                bytes.insert(b.byte() >= 128);
                if full.is_none() && b.charge >= 1.0 {
                    full = Some(t as f32 * DT);
                    break;
                }
            }
            (full, said, post, g.vehs[slot].battery.limp, bytes)
        };
        let (pose_of, gap_of) = (
            |g: &Game, s: usize| pose(&g.world, g.vehs[s].built.chassis).unwrap(),
            |g: &Game, s: usize, p: usize| {
                let (at, r) = pose(&g.world, g.vehs[s].built.chassis).unwrap();
                let v = &g.vehs[s];
                let half = [v.file.chassis.size[0] / 2.0, v.file.chassis.size[2] / 2.0];
                to_body(Vec3::from(g.city.chargers[p].at), at, r, half, 0.95)
            },
        );
        let in_bay = fill(&mut g, lot);
        let lot_post = in_bay.2.expect("a post") as usize;
        let (gap, to) = gap_of(&g, lot, lot_post);
        let mid = pose_of(&g, lot).0;
        println!(
            "CHARGE: {} posts at {:?}; a new truck's charge {new}; the lot's truck in its bay, its body {gap:.2} m from post {lot_post} (its middle at {:.2}, {:.2}; the cable to {:.2}, {:.2}, {:.2}): empty to full in {:.2} s, told {} times, filling shown {:?}, limping after {}",
            posts.len(),
            posts.iter().map(|p| p.at).collect::<Vec<_>>(),
            mid.x,
            mid.z,
            to.x,
            to.y,
            to.z,
            in_bay.0.unwrap_or(f32::NAN),
            in_bay.1,
            in_bay.4,
            in_bay.3
        );
        // the shop's post: a truck parked beside it on the forecourt, its side 0.6 m off
        let shop_post = 1 - lot_post;
        let p = Vec3::from(posts[shop_post].at);
        let f = Vec3::new(posts[shop_post].face[0], 0.0, posts[shop_post].face[1]);
        let side = Vec3::new(-f.z, 0.0, f.x);
        let heading = side.x.atan2(side.z).to_degrees();
        let s = set_down(&mut g, p + f * 1.6 + side * 1.5, heading);
        for _ in 0..60 {
            g.step();
        }
        let (gap, _) = gap_of(&g, s, shop_post);
        let at_shop = fill(&mut g, s);
        println!(
            "CHARGE: at the shop's post (post {}), its body {gap:.2} m off: empty to full in {:.2} s, told {} times, at post {:?}",
            shop_post,
            at_shop.0.unwrap_or(f32::NAN),
            at_shop.1,
            at_shop.2
        );
        // 4 m off it: nothing
        g.despawn_vehicle(s);
        let s = set_down(&mut g, p + f * 5.0 + side * 1.5, heading);
        for _ in 0..60 {
            g.step();
        }
        let (gap, _) = gap_of(&g, s, shop_post);
        g.vehs[s].battery.charge = 0.5;
        for _ in 0..600 {
            g.step();
        }
        let off = g.vehs[s].battery.charge;
        println!("CHARGE: its body {gap:.2} m off the shop's post, 10 s: 0.5 to {off}");
        g.despawn_vehicle(s);
        // the repair bay: at 30%, standing in it
        let shop = g.city.shop.clone().expect("an auto shop");
        let bay = Vec3::new(
            (shop.repair[0] + shop.repair[2]) / 2.0,
            0.15,
            (shop.repair[1] + shop.repair[3]) / 2.0,
        );
        let s = set_down(&mut g, bay, 90.0);
        for _ in 0..30 {
            g.step();
        }
        g.vehs[s].battery.charge = 0.3;
        let mut fixed = None;
        for t in 1..=600 {
            g.events.clear();
            g.step();
            if fixed.is_none() && g.events.iter().any(|e| e["k"] == "repaired") {
                fixed = Some(t as f32 * DT);
            }
        }
        let after = g.vehs[s].battery.charge;
        println!(
            "CHARGE: in the repair bay at 0.3: made new at {:.2} s, its charge {after}",
            fixed.unwrap_or(f32::NAN)
        );
        // (the lot's and the shop's, and the pit stop's two since D-167: the town's last two)
        assert_eq!(posts.len(), 4);
        assert_eq!(new, 1.0);
        let t = in_bay.0.expect("the lot's truck fills");
        assert!((t - CHARGE_SECS).abs() < 1.0, "{t} s");
        assert!(in_bay.1 > 0 && in_bay.4.contains(&true) && !in_bay.3);
        let t = at_shop.0.expect("the shop's post fills it");
        assert!((t - CHARGE_SECS).abs() < 1.0 && at_shop.2 == Some(shop_post as u64));
        assert_eq!(off, 0.5);
        assert!(fixed.is_some() && after == 1.0);
    }

    /// The world's settings (D-75) size it and its posts now: W held 5 s from a standstill at
    /// the default size and at twice it (the share of full used); the lot's truck, empty in its
    /// bay, with a post set to fill it in 10 s.
    #[test]
    fn the_battery_s_settings() {
        use settings::{Change, K};
        let used = |size: Option<f32>| {
            let (mut g, slot) = on_a_long_floor();
            if let Some(s) = size {
                g.settings_cmd(Some(Change::Set(vec![(K::Battery, s)])));
            }
            g.players[0].input.f = 1.0;
            for _ in 0..300 {
                step(&mut g, slot);
            }
            1.0 - g.vehs[slot].battery.charge
        };
        let (at_default, at_twice) = (used(None), used(Some(2.0 * CAPACITY)));
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let lot = g
            .lot_slots()
            .into_iter()
            .find(|&s| g.vehs[s].model == "cyber")
            .unwrap();
        g.settings_cmd(Some(Change::Set(vec![(K::ChargeSecs, 10.0)])));
        for _ in 0..60 {
            g.step();
        }
        g.vehs[lot].battery.charge = 0.0;
        let mut full = None;
        for t in 1..=1200 {
            g.step();
            if g.vehs[lot].battery.charge >= 1.0 {
                full = Some(t as f32 * DT);
                break;
            }
        }
        println!(
            "SETTINGS battery: 5 s of W used {:.3} of a {CAPACITY} kWh battery, {:.3} of a {} kWh one; a post set to 10 s filled the lot's from empty in {:.2} s",
            at_default,
            at_twice,
            2.0 * CAPACITY,
            full.unwrap_or(f32::NAN)
        );
        assert!((at_twice / at_default - 0.5).abs() < 0.02);
        assert!(full.is_some_and(|t| (t - 10.0).abs() < 0.5));
    }

    /// The byte the snapshot carries (D-74).
    #[test]
    fn the_battery_byte() {
        let mut b = Battery::default();
        assert_eq!(b.byte(), 100);
        b.charge = 0.184;
        assert_eq!(b.byte(), 18);
        b.filling = true;
        assert_eq!(b.byte(), 128 + 18);
        b.charge = 0.0;
        b.filling = false;
        assert_eq!(b.byte(), 0);
        // (anything left is 1, so 0 is flat and only flat, D-96)
        b.charge = 0.002;
        assert_eq!(b.byte(), 1);
    }
}
