//! Driving an electric vehicle (D-52, the owner: "no gears, just pure electric power"): the
//! cyber truck's motor is geared straight to its wheels. W is the gas and S the brake, as in
//! every car (D-42); the paddles pick the way it goes, up for drive and down for reverse, and
//! nothing between (D-167, the owner, 2026-11-14: "i don't think electric cars should have
//! neutral, just drive and reverse"; D-96 had given it one). Reverse is taken, as every car's
//! is, only below `REVERSE_BELOW`; asked for faster it stays in drive until it is that slow.
//! It is started and switched off as every car is (D-96).
//! There is no gearbox, no clutch, no idle and no red line, so nothing here strains or blows
//! from the revs (D-47 and D-49 are for engines). Off the gas it regenerates: the motor brakes
//! it gently, all four wheels evenly as every car's engine braking does (D-26), and holds it
//! once it has stopped. Switched off, its motor holds it where it stands, in drive or in
//! reverse. Left by its driver with its motor running while it rolls (Q; the owner, 2026-11-14:
//! "i think ditching a car with q should leave it in drive, and so should keep driving (although
//! no further gas push)"), it rolls on in the way it was left in, its motor neither pushing nor
//! braking it (`Left::Rolling`), until friction and the slope have it under `COAST_UNTIL`; from
//! then on (`Left::Held`) its motor holds it where it stopped as it holds one switched off, on a
//! slope too, until someone drives it. Left rolling down a slope it rolls on down. A tow truck's
//! lift lets its motor go of its wheels too (`Game::tow_hooked`), so that it rolls behind the
//! truck as an engine car out of gear does.
//!
//! Every vehicle whose file's engine is electric is driven here: the cyber truck, the roadster
//! and the police roadster (D-145), the cybercabs (D-148) and anything the factory built with
//! its electric power unit (D-149), the pit garage's ready track cars among them (D-156). The
//! e-bike is not: it has no key and no gears at all (`ebike.rs`, D-119).

use super::*;

/// Off the gas in drive or reverse the motor brakes the vehicle at this much, m/s² (mild: a
/// gear down at speed brakes a sedan harder).
pub(crate) const REGEN: f32 = 1.5;
/// In reverse the motor gives no more above this speed, km/h, easing off over the last
/// `REVERSE_EASE` (a motor's controller holds reverse slow; with its full torque backwards the
/// truck backed at 51.2 km/h after 2 s).
pub(crate) const REVERSE_TOP: f32 = 30.0;
pub(crate) const REVERSE_EASE: f32 = 5.0;

/// An electric left rolling by its driver, its motor running, has stopped under this speed
/// (m/s, about 1 km/h, the speed D-96's rolls were timed to): from then on its motor holds it.
pub(crate) const COAST_UNTIL: f32 = 0.3;

/// How an electric whose motor runs was left by its driver (D-167).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Left {
    /// Not left: someone drives it, it drives itself, or its motor is off.
    No,
    /// Left rolling: it rolls on, its motor neither pushing nor braking it.
    Rolling,
    /// It has stopped since: its motor holds it there, as it holds one switched off.
    Held,
}

/// The way an electric vehicle goes for a gear asked of it: reverse (-1) for reverse, drive (1)
/// for anything else. It has no neutral (D-167).
pub(crate) fn way(gear: i32) -> i32 {
    if gear < 0 { -1 } else { 1 }
}

impl Game {
    /// One tick of electric vehicle `slot` driven by player `k`, or with nobody in it (`None`:
    /// nothing pressed, D-96).
    pub(crate) fn drive_electric(
        &mut self,
        k: Option<usize>,
        slot: usize,
        input: Input,
        shifted: &mut Option<(i32, bool)>,
    ) {
        let f = input.f.clamp(-1.0, 1.0);
        // (switched off, W does nothing: it must be started as any car, D-96)
        let running = self.vehs[slot].ign.running();
        let (gas, pedal) = (if running { f.max(0.0) } else { 0.0 }, (-f).max(0.0));
        // (stopped in the auto shop's repair bay, it is held there while it is fixed, D-36)
        let held = self.repairing.contains_key(&slot) && gas <= 0.0;
        // (its battery's size, the world's setting, D-74; the roadster's its own, D-145)
        let capacity = battery::capacity(&self.settings, self.vehs[slot].model);
        let (ups, downs) = match k {
            Some(k) => presses(&mut self.players[k], input),
            None => (0, 0),
        };
        // (nobody in it and its end up on a tow truck's lift: its motor lets go of its wheels,
        // which roll behind the truck, D-147; it has no neutral to be put in, D-167)
        let towed = k.is_none() && self.tow_hooked(slot);
        let v = &mut self.vehs[slot];
        let speed = pose(&self.world, v.built.chassis)
            .zip(
                self.world
                    .body(v.built.chassis)
                    .ok()
                    .map(|b| Vec3::from(b.linear_velocity())),
            )
            .map(|((_, r), vel)| vel.dot(r * Vec3::Z))
            .unwrap_or(0.0);
        // left rolling by its driver with its motor running (D-167, `Game::left_rolling`): it
        // rolls on, the motor let go of its wheels as on the lift, until it has stopped, and is
        // held there; until someone drives it, a driver of its own presses a pedal, or its
        // motor stops
        if k.is_some() || !running || input.f != 0.0 || input.hb {
            v.left = Left::No;
        } else if v.left == Left::Rolling && speed.abs() < COAST_UNTIL {
            v.left = Left::Held;
        }
        let free = towed || v.left == Left::Rolling;
        let held_left = v.left == Left::Held;
        // the paddles: up, drive (at once, whatever it is doing: the motor turns either way);
        // down, reverse, once it is slow enough, in drive until then. Nothing between (D-167:
        // "just drive and reverse"), so whatever else left it at neither is in drive
        if ups > 0 {
            v.want = 1;
        }
        if downs > 0 {
            v.want = -1;
        }
        if v.want == 0 {
            v.want = way(v.gear);
        }
        let was = v.gear;
        if v.want > 0 || speed.abs() < REVERSE_BELOW {
            v.gear = v.want;
        }
        v.gear = way(v.gear);
        if v.gear != was {
            *shifted = Some((v.gear, v.gear > was));
        }
        // geared straight to the wheels: the clutch always in (out with the motor off, as
        // nothing turns it, and on a tow truck's lift, `free`), and nothing to strain
        let (gear, id) = (v.gear, v.built.vehicle);
        let clutch = if running && !free { 1.0 } else { 0.0 };
        let motor = match id {
            Ride::Car(c) => {
                let _ = self
                    .world
                    .vehicle_mut(c)
                    .map(|mut c| c.set_gear(gear, clutch));
                self.world.vehicle(c).map_or(0.0, |c| c.engine_rpm())
            }
            Ride::Bike(c) => {
                let _ = self
                    .world
                    .vehicle_mut(c)
                    .map(|mut c| c.set_gear(gear, clutch));
                self.world.vehicle(c).map_or(0.0, |c| c.engine_rpm())
            }
            Ride::Tracked(c) => {
                let _ = self
                    .world
                    .vehicle_mut(c)
                    .map(|mut c| c.set_gear(gear, clutch));
                self.world.vehicle(c).map_or(0.0, |c| c.engine_rpm())
            }
        };
        v.revs = if running { motor } else { 0.0 };
        v.strain = 0.0;
        // a blown one drives no more (`engine`, D-30); reverse held slow
        let slow = if gear < 0 {
            ((REVERSE_TOP + speed * 3.6) / REVERSE_EASE).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let forward = if held || free {
            0.0
        } else {
            gas * v.engine * slow
        };
        // its battery (D-74): low, the motor limps
        let forward = battery::throttle(&v.file, &v.battery, forward, motor);
        // (a robot at the wheel, the race's or a cab's, eases off before its motor overheats,
        // fire4; a player is given no such help)
        let forward = if k.is_none() {
            battery::robot_eases(&v.battery, forward)
        } else {
            forward
        };
        // (its current heats the motor and the pack, fire2's `Battery::warm`)
        if running && !free {
            v.battery.load += forward.clamp(0.0, 1.0).powi(2) * DT;
        }
        // off the gas, the motor's regeneration: the brakes' share that slows it by `REGEN`;
        // switched off, the motor held still holds the truck as a dead engine in gear holds a
        // car (D-96), always: it is never out of gear (D-167); on a tow truck's lift it rolls
        let w = &v.file.wheels;
        let mass = v.file.chassis.mass + v.file.panels.iter().map(|p| p.mass).sum::<f32>();
        let all_brakes = (2.0 + 2.0 * w.rear_brake) * w.brake;
        let still = || {
            let ratio = v.file.gearbox.ratios[0] * v.file.gearbox.final_ratio;
            ignition::hold(
                v.file.engine.torque,
                0.0,
                v.file.engine.rpm[1],
                ratio,
                v.file.wheel_count() as f32,
                w.brake,
            )
        };
        let regen = if free {
            0.0
        } else if running && gas == 0.0 && v.engine > 0.0 {
            // (left by its driver and stopped since: held as one switched off is, D-167)
            let regen = (REGEN * mass * w.radius / all_brakes).min(1.0);
            if held_left { regen.max(still()) } else { regen }
        } else if !running {
            still()
        } else {
            0.0
        };
        let brake = pedal.max(regen);
        // what the motor gives is drawn from the battery; braking (S or off the gas), it brakes
        // by `REGEN` and gives some of that back (`battery::REGEN_BACK`)
        let braking = if running && !free && brake > 0.0 && v.engine > 0.0 {
            REGEN * mass * speed.abs()
        } else {
            0.0
        };
        let out = battery::motor_power(&v.file, forward, motor);
        v.battery.tick(out, braking, capacity);
        // the wheel eased and lighter at speed, as every car's (D-22)
        let target = input.s.clamp(-1.0, 1.0) / (1.0 + speed.abs() / STEER_FADE);
        let most = DT / STEER_TIME;
        v.steer += (target - v.steer).clamp(-most, most);
        let drive = DriverInput {
            forward,
            right: v.steer,
            brake,
            hand_brake: if input.hb || held { 1.0 } else { 0.0 },
        };
        v.built.set_input(&mut self.world, drive);
    }

    /// Vehicle `slot`'s driver has just left it (Q, or thrown from its seat): an electric whose
    /// motor runs, not driving itself, rolls on from here with no gas and no motor braking
    /// (`Left::Rolling`, D-167; the owner: "ditching a car with q should leave it in drive, and
    /// so should keep driving (although no further gas push)") until it has stopped, and is held
    /// there (one left standing, at once).
    pub(crate) fn left_rolling(&mut self, slot: usize) {
        let v = &mut self.vehs[slot];
        v.left = if v.file.engine.electric
            && v.ign.running()
            && v.auto_seat != crate::autodrive::AutoSeat::On
        {
            Left::Rolling
        } else {
            Left::No
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A game with player 0 in a fresh `model` at one end of a floor 3 km long, facing along
    /// it, settled; its slot.
    fn on_the_floor(model: &'static str) -> (Game, usize) {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        g.join(tx);
        // (these measure the motor, not its battery: the largest the setting allows, which
        // flat out lasts minutes, D-74)
        g.settings_cmd(Some(settings::Change::Set(vec![(
            settings::K::Battery,
            50.0,
        )])));
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(60.0, 1.0, 1500.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(1000.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        let slot = g.vehs.iter().position(|v| v.model == model).expect("one");
        let group = g.vehs[slot].group;
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
        tune(&mut file);
        g.despawn_vehicle(slot);
        g.spawn_vehicle(
            model,
            file,
            group,
            Vec3::new(1000.0, 0.0, -1450.0),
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

    /// The owner: "no gears, just pure electric power", about 180 km/h at the top; then (D-74)
    /// "the cyber truck actually might need to accelerate faster 0-60 in 3s?". From a
    /// standstill on a full battery, W held 60 s: seconds to 60 mph, 100 and 150 km/h, and the
    /// speed then; S held from 100 km/h to a stop: seconds and metres.
    #[test]
    fn the_cyber_truck_pulls_away_and_stops() {
        let (mut g, slot) = on_the_floor("cyber");
        // (the motor's pull alone: W held, its motor overheats and catches at about 20 s, fire4)
        g.fire.off = true;
        g.players[0].input.f = 1.0;
        let (mut to100, mut to150, mut most_rpm) = (None, None, 0.0f32);
        let mut to60mph = None;
        for i in 1..=3600 {
            g.step();
            let kmh = forward(&g, slot) * 3.6;
            most_rpm = most_rpm.max(g.vehs[slot].revs);
            if to60mph.is_none() && kmh >= MPH60 {
                to60mph = Some(i as f32 * DT);
            }
            if to100.is_none() && kmh >= 100.0 {
                to100 = Some(i as f32 * DT);
            }
            if to150.is_none() && kmh >= 150.0 {
                to150 = Some(i as f32 * DT);
            }
        }
        let top = forward(&g, slot) * 3.6;
        // braking from 100 km/h: up to it again on a fresh floor, then S
        drop(g);
        let (mut g, slot) = on_the_floor("cyber");
        g.players[0].input.f = 1.0;
        while forward(&g, slot) * 3.6 < 100.0 {
            g.step();
        }
        let (from, start) = (forward(&g, slot) * 3.6, at(&g, slot));
        g.players[0].input.f = -1.0;
        let mut ticks = 0;
        while forward(&g, slot) > 0.05 && ticks < 900 {
            g.step();
            ticks += 1;
        }
        let metres = (at(&g, slot) - start).with_y(0.0).length();
        let secs = ticks as f32 * DT;
        println!(
            "CYBER: W from a standstill: 60 mph in {:.2} s, 100 km/h in {:.2} s, 150 in {:.2} s, {top:.1} km/h after 60 s (the motor at most {most_rpm:.0} rpm); S from {from:.1} km/h: stopped in {secs:.2} s, {metres:.1} m",
            to60mph.unwrap_or(f32::NAN),
            to100.unwrap_or(f32::NAN),
            to150.unwrap_or(f32::NAN)
        );
        let t = to60mph.expect("it reaches 60 mph");
        assert!(t > 2.8 && t < 3.6, "0 to 60 mph in {t} s");
        assert!(top > 170.0 && top < 190.0, "{top} km/h at the top");
        assert!(
            metres < 60.0 && secs < 5.0,
            "100 to 0 in {metres} m, {secs} s"
        );
        assert!(!g.vehs[slot].burning);
    }

    /// D-47 and D-49 are an engine's: an electric motor never blows from its revs. W held in
    /// drive from a standstill, against the hand brake, in reverse, with S, and with the
    /// paddles mashed both ways (a press every few ticks) at speed and standing: the strain
    /// stays 0 and it never blows; whatever is pressed, it is only ever in drive or reverse
    /// (D-167: no neutral between them).
    #[test]
    fn the_cyber_truck_never_blows_from_revs() {
        let (mut g, slot) = on_the_floor("cyber");
        // (the revs alone: W held this long, its motor overheats and catches at about 20 s, fire4)
        g.fire.off = true;
        let mut gears = std::collections::BTreeSet::new();
        let mut most_strain = 0.0f32;
        let mut run = |g: &mut Game, f: f32, hb: bool, mash: u32, secs: f32| {
            g.players[0].input.f = f;
            g.players[0].input.hb = hb;
            for i in 0..(secs / DT) as u32 {
                if mash > 0 && i % mash == 0 {
                    if (i / mash) % 2 == 0 {
                        g.players[0].input.downs += 2;
                    } else {
                        g.players[0].input.ups += 1;
                    }
                }
                g.step();
                gears.insert(g.vehs[slot].gear);
                most_strain = most_strain.max(g.vehs[slot].strain);
                assert!(!g.vehs[slot].burning, "it blew");
                assert!(g.players[0].mode == Mode::Drive { veh: slot }, "thrown out");
            }
        };
        run(&mut g, 1.0, false, 0, 15.0); // W held in drive, to well over 100 km/h
        let fast = forward(&g, slot) * 3.6;
        run(&mut g, 1.0, false, 5, 10.0); // the paddles mashed at speed, W held
        run(&mut g, -1.0, false, 0, 6.0); // S to a stop
        let parked = at(&g, slot);
        run(&mut g, 1.0, true, 0, 10.0); // W against the hand brake (the rear wheels')
        let crept = (at(&g, slot) - parked).with_y(0.0).length();
        run(&mut g, -1.0, false, 0, 6.0);
        // (one paddle down is reverse: nothing between, D-167)
        g.players[0].input.downs += 1;
        run(&mut g, 1.0, false, 0, 6.0); // reverse, W held
        let backing = forward(&g, slot) * 3.6;
        run(&mut g, -1.0, false, 0, 3.0);
        run(&mut g, 1.0, false, 3, 10.0); // the paddles mashed at a standstill, W held
        run(&mut g, 0.0, false, 0, 3.0);
        println!(
            "CYBER: W held 15 s in drive ({fast:.0} km/h), 10 s more with the paddles mashed, 10 s against the hand brake (it went {crept:.1} m), 6 s in reverse ({backing:.1} km/h), 10 s mashed standing: the most strain {most_strain}, gears {gears:?}, burning {}",
            g.vehs[slot].burning
        );
        assert_eq!(most_strain, 0.0);
        // (drive and reverse and nothing else, D-167)
        assert!(gears.iter().all(|&n| n == 1 || n == -1), "{gears:?}");
        assert!(gears.contains(&-1), "reverse was taken");
        assert!(backing < -REVERSE_TOP + 1.0 && backing > -REVERSE_TOP - 2.0);
    }

    /// The owner: "jeep and cyber truck should be 4wd". Pulling away at full throttle, each
    /// wheel's push on the road over the first second (its tyre's impulse along its way) and
    /// the torque that is at the wheel (push times radius); the sedan, rear-driven, beside it.
    #[test]
    fn the_cyber_truck_drives_all_four_wheels() {
        let mut out = Vec::new();
        for model in ["cyber", "sedan"] {
            let (mut g, slot) = on_the_floor(model);
            g.players[0].input.f = 1.0;
            let mut push = [0.0f32; 4];
            for _ in 0..60 {
                g.step();
                let Ride::Car(id) = g.vehs[slot].built.vehicle else {
                    panic!("a car");
                };
                let c = g.world.vehicle(id).unwrap();
                for (k, p) in push.iter_mut().enumerate() {
                    *p += c.wheel(k as u32).map_or(0.0, |w| w.longitudinal_lambda);
                }
            }
            let r = g.vehs[slot].file.wheels.radius;
            // (mean newtons over the second; N·m at the wheel)
            let torque = push.map(|p| p * r);
            println!(
                "4WD {model}: each wheel's push over the first second, front left, front right, rear left, rear right: {:.0?} N, {:.0?} N·m at the wheel; {:.1} km/h after it",
                push,
                torque,
                forward(&g, slot) * 3.6
            );
            out.push(push);
        }
        let (cyber, sedan) = (out[0], out[1]);
        let most = cyber.iter().copied().fold(0.0f32, f32::max);
        assert!(
            cyber.iter().all(|&p| p > 0.5 * most),
            "every wheel pulls: {cyber:?}"
        );
        assert!(sedan[0].abs() < 0.1 * sedan[2] && sedan[1].abs() < 0.1 * sedan[3]);
    }

    /// Off the gas it slows itself (mild regeneration, `REGEN`), and stops and stays stopped;
    /// the paddles: down at speed waits in drive (it has no neutral, D-167), down slow is
    /// reverse, W backs it, one up is drive again.
    #[test]
    fn the_cyber_truck_regenerates_and_reverses() {
        let (mut g, slot) = on_the_floor("cyber");
        g.players[0].input.f = 1.0;
        while forward(&g, slot) * 3.6 < 60.0 {
            g.step();
        }
        g.players[0].input.f = 0.0;
        let from = forward(&g, slot);
        for _ in 0..60 {
            g.step();
        }
        let lost = from - forward(&g, slot);
        // a paddle down at speed: reverse is asked for and it waits, in drive, until S has it
        // slow (D-167: nothing between drive and reverse); a second changes nothing
        g.players[0].input.downs += 1;
        for _ in 0..30 {
            g.step();
        }
        let asked = g.vehs[slot].gear;
        g.players[0].input.downs += 1;
        for _ in 0..30 {
            g.step();
        }
        let waited = g.vehs[slot].gear;
        let mut ticks = 120;
        g.players[0].input.f = -1.0;
        while forward(&g, slot) > 0.01 && ticks < 3600 {
            g.step();
            ticks += 1;
        }
        g.players[0].input.f = 0.0;
        let stopped_in = ticks as f32 * DT;
        let gear_slow = g.vehs[slot].gear;
        for _ in 0..120 {
            g.step();
        }
        let crept = forward(&g, slot);
        g.players[0].input.f = 1.0;
        for _ in 0..120 {
            g.step();
        }
        let backing = forward(&g, slot) * 3.6;
        g.players[0].input.f = 0.0;
        // (one paddle up is drive, D-167)
        g.players[0].input.ups += 1;
        g.step();
        let gear_up = g.vehs[slot].gear;
        g.players[0].input.f = 1.0;
        for _ in 0..120 {
            g.step();
        }
        let going = forward(&g, slot) * 3.6;
        println!(
            "CYBER: off the gas at {:.1} km/h, 1 s later {:.1} km/h ({:.2} m/s²); a paddle down at speed, gear {asked}, a second, gear {waited}; S to a stop {stopped_in:.1} s after the gas came off, then gear {gear_slow}, 2 s later moving {crept:.3} m/s; 2 s of W: {backing:.1} km/h; one paddle up, gear {gear_up}, 2 s of W: {going:.1} km/h",
            from * 3.6,
            (from - lost) * 3.6,
            lost
        );
        assert!(
            lost > 0.5 * REGEN && lost < 2.0 * REGEN,
            "regeneration {lost} m/s²"
        );
        assert_eq!(asked, 1, "a paddle down at speed: still in drive (D-167)");
        assert_eq!(waited, 1, "reverse waits at speed, in drive");
        assert_eq!(gear_slow, -1, "and goes in slow");
        assert!(crept.abs() < 0.05, "held where it stopped");
        assert!(backing < -5.0, "W backs it in reverse");
        assert_eq!(gear_up, 1);
        assert!(going > 5.0);
    }

    /// The crash yard's wall at 50 km/h, someone in it: a steel unibody does not crumple or
    /// shed a piece. How it stops: the hardest it slows (g, over three ticks), how fast it
    /// comes back off the wall, whether its driver is thrown, whether it blows up (a car
    /// rammed at more than 100 km/h does, D-30; at 130 km/h then, it does too).
    #[test]
    fn the_cyber_truck_into_a_wall() {
        for (model, kmh) in [("cyber", 50.0f32), ("sedan", 50.0), ("cyber", 130.0)] {
            let mut g = Game::new(1987, &repo_root()).expect("a game");
            let (tx, rx) = mpsc::channel();
            std::mem::forget(rx);
            g.join(tx);
            let lot = g.city.lot.clone().expect("the car lot");
            let slot = g
                .lot_slots()
                .into_iter()
                .find(|&s| g.vehs[s].model == model)
                .unwrap();
            let w = lot.wall;
            let face = w[0];
            let z = (w[1] + w[3]) / 2.0;
            // (set going 1.2 m short of the wall: its nose 2.84 m ahead of its middle, the
            // sedan's bumper 2.24)
            let nose = if model == "cyber" { 2.84 } else { 2.24 };
            let start = Vec3::new(face - nose - 1.2, 0.0, z);
            let floor = g.floor_at(start.x, start.z, 2.0);
            let group = g.vehs[slot].group;
            let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
            tune(&mut file);
            g.despawn_vehicle(slot);
            g.spawn_vehicle(model, file, group, start.with_y(floor), 90.0, false, None)
                .unwrap();
            for _ in 0..60 {
                g.step();
            }
            g.enter_running(0, slot).expect("in it");
            for _ in 0..30 {
                g.step();
            }
            let bodies: Vec<BodyId> = std::iter::once(g.vehs[slot].built.chassis)
                .chain(g.vehs[slot].built.panels.iter().map(|p| p.body))
                .chain(g.vehs[slot].seat.as_ref().map(|s| s.body))
                .collect();
            for &b in &bodies {
                if let Ok(mut b) = g.world.body_mut(b) {
                    b.activate();
                    let _ = b.set_linear_velocity((Vec3::X * kmh / 3.6).into());
                }
            }
            let (mut hardest, mut back, mut hit) = (0.0f32, 0.0f32, f32::NAN);
            let mut speeds = VecDeque::new();
            let (mut thrown, mut blew) = (false, false);
            let (mut met, mut stopped) = (None, None);
            for t in 0..180 {
                let before = forward(&g, slot);
                g.step();
                let now = forward(&g, slot);
                if hit.is_nan() && before - now > 2.0 {
                    hit = before * 3.6;
                    met = Some(t);
                }
                if stopped.is_none() && met.is_some() && now < 0.1 {
                    stopped = met.map(|m| t - m + 1);
                }
                speeds.push_back(now);
                if speeds.len() > 4 {
                    speeds.pop_front();
                    hardest = hardest.max((speeds[0] - speeds[3]) / (3.0 * DT) / 9.81);
                }
                back = back.min(now);
                thrown |= matches!(g.players[0].mode, Mode::Thrown { .. });
                blew |= g.vehs[slot].burning;
            }
            let lost: Vec<&str> = g.vehs[slot]
                .built
                .panels
                .iter()
                .filter(|p| p.weld.is_none())
                .map(|p| p.id.as_str())
                .collect();
            let dead = matches!(g.players[0].mode, Mode::Dead { .. });
            println!(
                "WALL {model}: into the crash yard's wall at {kmh} km/h (moving {hit:.1} km/h as it met it): stopped in {} ticks, the hardest {hardest:.0} g over three ticks, back off it at {:.1} km/h; pieces off {lost:?}; driver thrown {thrown}, dead {dead}; blew up {blew}",
                stopped.map_or("no".into(), |n| n.to_string()),
                -back * 3.6
            );
            if model != "cyber" {
                continue;
            }
            assert!(lost.is_empty(), "nothing comes off: {lost:?}");
            if kmh < 100.0 {
                assert!(!blew);
            } else {
                assert!(blew, "rammed at {kmh} km/h it blows, as every car does");
            }
        }
    }

    /// 60 mph, km/h.
    const MPH60: f32 = 96.56;

    /// Its motor's strength (the owner, 2026-11-03: "the cyber truck actually might need to
    /// accelerate faster 0-60 in 3s?"): from a standstill at full throttle on a floor of its
    /// own, as the game tunes it, with each torque (N·m at the motor) and power (kW): seconds
    /// to 60 mph and to 100 km/h, km/h after 40 s, and the most any wheel's rim ran ahead of
    /// the ground (m/s). Run by hand (D-74).
    #[test]
    #[ignore]
    fn the_cyber_truck_s_motor_options() {
        // (with `tc`, the throttle eased by a slip controller: the most a driven wheel's rim
        // runs ahead of the ground over the speed (3 m/s at least) held near its first number,
        // its second the throttle taken off a unit of slip over it)
        for (torque, power, tc) in [
            (1250.0f32, 520.0f32, None),
            (1250.0, 700.0, None),
            (1500.0, 650.0, None),
            (1600.0, 700.0, None),
            (1800.0, 750.0, None),
            (2000.0, 800.0, None),
            (2200.0, 850.0, None),
            (2500.0, 900.0, None),
            (1800.0, 750.0, Some((0.08f32, 5.0f32))),
            (2000.0, 800.0, Some((0.08, 5.0))),
            (2000.0, 800.0, Some((0.12, 5.0))),
            (2000.0, 800.0, Some((0.08, 10.0))),
            (2500.0, 900.0, Some((0.08, 5.0))),
            (2500.0, 900.0, Some((0.12, 10.0))),
        ] {
            let mut file = vehicle::load(&repo_root().join(vehicle::model_path("cyber"))).unwrap();
            tune(&mut file);
            file.engine.torque = torque;
            file.engine.power = power;
            let mut world = vehicle::new_world(1).unwrap();
            world
                .create_body(
                    &Shape::new_box(oxijolt::Vec3::new(60.0, 1.0, 1500.0)).unwrap(),
                    &BodySettings::new_static()
                        .position(RVec3::new(0.0, -1.0, 0.0))
                        .friction(0.9),
                )
                .unwrap();
            let mut rec = Recorder::new(DT, 0.002);
            let mut b = vehicle::spawn(
                &mut world,
                &mut rec,
                &file,
                1,
                Vec3::new(0.0, 0.0, -1450.0),
                0.0,
                false,
            )
            .unwrap();
            let Ride::Car(id) = b.vehicle else {
                panic!("a car");
            };
            let _ = world.vehicle_mut(id).map(|mut c| c.set_gear(1, 1.0));
            for _ in 0..60 {
                let _ = world.step(DT);
            }
            let (mut t60, mut t100, mut worst) = (f32::NAN, f32::NAN, 0.0f32);
            for i in 0..2400 {
                let v = Vec3::from(world.body(b.chassis).unwrap().linear_velocity()).z;
                let slip = {
                    let c = world.vehicle(id).unwrap();
                    (0..4)
                        .map(|k| {
                            let w = c.wheel(k).unwrap();
                            (w.angular_velocity * file.wheels.radius - v) / v.abs().max(3.0)
                        })
                        .fold(0.0f32, f32::max)
                };
                let forward = tc.map_or(1.0, |(aim, k): (f32, f32)| {
                    (1.0 - (slip - aim) * k).clamp(0.2, 1.0)
                });
                b.set_input(
                    &mut world,
                    DriverInput {
                        forward,
                        ..DriverInput::default()
                    },
                );
                let _ = world.step(DT);
                let v = Vec3::from(world.body(b.chassis).unwrap().linear_velocity()).z;
                let c = world.vehicle(id).unwrap();
                for k in 0..4 {
                    let w = c.wheel(k).unwrap();
                    worst = worst.max(w.angular_velocity * file.wheels.radius - v);
                }
                if t60.is_nan() && v * 3.6 >= MPH60 {
                    t60 = (i + 1) as f32 * DT;
                }
                if t100.is_nan() && v * 3.6 >= 100.0 {
                    t100 = (i + 1) as f32 * DT;
                }
            }
            let v = Vec3::from(world.body(b.chassis).unwrap().linear_velocity()).z;
            println!(
                "MOTOR {torque} N·m, {power} kW, slip held {tc:?}: 60 mph in {t60:.2} s, 100 km/h in {t100:.2} s, {:.1} km/h after 40 s, a rim at most {worst:.1} m/s ahead of the ground",
                v * 3.6
            );
        }
    }

    /// Why its wheels are heavier than a car's (`wheels.inertia`): from a standstill at full
    /// throttle in drive on a floor of its own, as the game tunes it, with its own wheels and
    /// with a car's (Jolt's 0.9 kg·m²): seconds to 100 km/h, and the most any wheel's rim ran
    /// ahead of the ground (m/s).
    #[test]
    fn the_cyber_truck_s_big_wheels() {
        let launch = |inertia: Option<f32>| {
            let mut file = vehicle::load(&repo_root().join(vehicle::model_path("cyber"))).unwrap();
            tune(&mut file);
            if let Some(i) = inertia {
                file.wheels.inertia = i;
            }
            let mut world = vehicle::new_world(1).unwrap();
            world
                .create_body(
                    &Shape::new_box(oxijolt::Vec3::new(60.0, 1.0, 500.0)).unwrap(),
                    &BodySettings::new_static()
                        .position(RVec3::new(0.0, -1.0, 0.0))
                        .friction(0.9),
                )
                .unwrap();
            let mut rec = Recorder::new(DT, 0.002);
            let mut b = vehicle::spawn(
                &mut world,
                &mut rec,
                &file,
                1,
                Vec3::new(0.0, 0.0, -450.0),
                0.0,
                false,
            )
            .unwrap();
            let Ride::Car(id) = b.vehicle else {
                panic!("a car");
            };
            let _ = world.vehicle_mut(id).map(|mut c| c.set_gear(1, 1.0));
            for _ in 0..60 {
                let _ = world.step(DT);
            }
            let (mut t100, mut worst) = (f32::NAN, 0.0f32);
            for i in 0..600 {
                b.set_input(
                    &mut world,
                    DriverInput {
                        forward: 1.0,
                        ..DriverInput::default()
                    },
                );
                let _ = world.step(DT);
                let v = Vec3::from(world.body(b.chassis).unwrap().linear_velocity()).z;
                let c = world.vehicle(id).unwrap();
                for k in 0..4 {
                    let w = c.wheel(k).unwrap();
                    worst = worst.max(w.angular_velocity * file.wheels.radius - v);
                }
                if t100.is_nan() && v * 3.6 >= 100.0 {
                    t100 = (i + 1) as f32 * DT;
                }
            }
            (t100, worst)
        };
        let (own, car) = (launch(None), launch(Some(0.9)));
        println!(
            "WHEELS: its own (5 kg·m²): 100 km/h in {:.2} s, a rim at most {:.1} m/s ahead of the ground; a car's (0.9): {:.2} s, {:.1} m/s",
            own.0, own.1, car.0, car.1
        );
        assert!(own.0 < car.0 && own.1 < car.1 * 0.5);
    }

    /// Shot (D-30): its body is all chassis, so a round anywhere on it counts as one in a car's
    /// nose; at the twelfth it blows up as any car does, and the blast kills someone standing
    /// beside it (D-49). Eleven, it stands.
    #[test]
    fn the_cyber_truck_blows_up_as_any_car() {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        for _ in 0..2 {
            let (tx, rx) = mpsc::channel();
            std::mem::forget(rx);
            g.join(tx);
        }
        let slot = g
            .lot_slots()
            .into_iter()
            .find(|&s| g.vehs[s].model == "cyber")
            .unwrap();
        for _ in 0..60 {
            g.step();
        }
        let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        // the second player beside its door, 3 m from its middle
        let by = p + r * Vec3::new(3.0, 0.0, 0.0);
        let floor = g.floor_at(by.x, by.z, by.y + 1.5);
        let cid = g.players[1].character.unwrap();
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(v3(by.with_y(floor + 0.05)))
            .unwrap();
        for _ in 0..10 {
            g.step();
        }
        let shooter = g.players[0].id;
        let body = g.vehs[slot].built.chassis;
        let at = p + r * Vec3::new(1.0, 1.0, -1.5);
        for _ in 0..11 {
            g.shot_hit(body, at, r * -Vec3::X, shooter);
        }
        g.step();
        let after_11 = g.vehs[slot].burning;
        g.shot_hit(body, at, r * -Vec3::X, shooter);
        g.step();
        let after_12 = g.vehs[slot].burning;
        let dead = matches!(g.players[1].mode, Mode::Dead { .. });
        let kept = g.vehs[slot]
            .built
            .panels
            .iter()
            .filter(|p| p.weld.is_some())
            .count();
        println!(
            "CYBER: 11 rounds into its side, burning {after_11}; the 12th, burning {after_12}, someone 3 m off dead {dead}, its engine {}, {kept} of its {} panels (the seats, the doors, their windows) still on",
            g.vehs[slot].engine,
            g.vehs[slot].built.panels.len()
        );
        assert!(!after_11 && after_12 && dead && g.vehs[slot].engine == 0.0);
    }
}
