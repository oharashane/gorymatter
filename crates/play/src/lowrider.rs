//! The lowrider (D-141; the owner: "i want to make a low rider cadillac with pneumatics that can
//! bounce up and down like they do"). Its feel is its file's (`vehicles/lowrider.toml`): a ram under
//! each wheel's spring (`gmat::powered::Ram`, the file's `[hydraulics]`), pumped out by its pump and
//! let in by its dump valve, so the car is lifted through its springs by the rams' own force and a
//! ram driven out fast throws it up. Here are its switches, as a lowrider's switch box has them:
//!
//! - **L** all four, **F** the front, **B** the back, **Z** the left side, **X** the right side,
//!   while you drive it, the engine on or off (the pumps run off the batteries in the boot).
//! - Held, a switch pumps its corners up. Let go after `LATCH` or more, they stay up; let go sooner
//!   (a tap), they come straight back down: a quick tap at the front throws the nose up and drops
//!   it, a hop. A switch pressed and let go over corners that were up lets them down.
//! - The back and one side held up and the other front corner left down, the car stands on three
//!   wheels; the front tapped in time with its bounce, the nose hops higher each time.
//!
//! Its home is at the kerb of the cross street in front of the corner building (`city::homes`,
//! `HomeKind::Lowrider`), made at the first step after everything else, the lap boards included
//! (`make_lowrider`), so every body made before it is made as it was; `PLAY_NO_LOWRIDER=1` leaves
//! it out. It comes home as the showroom's cars do (`comeback::Kind::Car`).

use super::*;
use gmat::powered::Valve;

/// The model, and its paint: a deep candy teal (a hex paint, as the shop's, D-36).
pub(crate) const MODEL: &str = "lowrider";
pub(crate) const PAINT: &str = "#0d6a70";
/// Its white vinyl top and its chrome, drawn so whatever the paint.
const VINYL: &str = "#ece6d8";
const CHROME: &str = "#dfe3e8";
const WHITEWALL: &str = "#f1efe9";

/// The switches, as the page sends them: bits of `Input::hyd`.
pub(crate) const ALL: u8 = 1;
pub(crate) const FRONT: u8 = 2;
pub(crate) const BACK: u8 = 4;
pub(crate) const LEFT: u8 = 8;
pub(crate) const RIGHT: u8 = 16;
const SWITCHES: [u8; 5] = [ALL, FRONT, BACK, LEFT, RIGHT];

/// Held this many ticks or more (0.35 s), a switch let go leaves its corners up; a shorter tap lets
/// them straight back down.
pub(crate) const LATCH: u32 = 21;

/// The wheels a switch works (Jolt's: 0 the front left, 1 the front right, 2 the rear left, 3 the
/// rear right; +X is the car's left).
fn corners(bit: u8) -> &'static [usize] {
    match bit {
        ALL => &[0, 1, 2, 3],
        FRONT => &[0, 1],
        BACK => &[2, 3],
        LEFT => &[0, 2],
        RIGHT => &[1, 3],
        _ => &[],
    }
}

/// A lowrider's switch box: what was held last tick, how long each switch has been held, the
/// corners each found up when pressed, and the corners left up.
#[derive(Clone, Debug, Default)]
pub(crate) struct Switches {
    held: u8,
    since: [u32; 5],
    up_at_press: [[bool; 4]; 5],
    pub(crate) up: [bool; 4],
    /// For pictures and measures: switches held in place of the driver's.
    pub(crate) forced: Option<u8>,
    /// For pictures (`lowrider_demo`'s hops in time): the tick F is held to, the tick it was last
    /// pressed, the front bumper's height last tick and whether the front has landed since.
    demo: (u64, u64, f32, bool),
    /// What the pages were last told of its rams (`pump_sound`): how many were pumping, the tick
    /// of that message, and the last tick any ram went in.
    told: (u8, u64, u64),
}

/// While its rams pump, the pages are told again this often (ticks): its motors' speed.
const PUMP_TELL: u64 = 6;
/// A ram moving faster than this (m/s) out is pumping, in, dumping.
const MOVING: f32 = 0.02;
/// A dump heard again only after this many ticks with no ram going in: the rams stop and go
/// again as the car bounces on its springs while they dump.
const DUMP_QUIET: u64 = 20;

impl Switches {
    /// One tick with `held` pressed: each corner's valve.
    pub(crate) fn tick(&mut self, held: u8) -> [Valve; 4] {
        for (s, &bit) in SWITCHES.iter().enumerate() {
            let (now, was) = (held & bit != 0, self.held & bit != 0);
            if now && !was {
                self.since[s] = 0;
                for &c in corners(bit) {
                    self.up_at_press[s][c] = self.up[c];
                }
            }
            if now {
                self.since[s] += 1;
            } else if was {
                let long = self.since[s] >= LATCH;
                for &c in corners(bit) {
                    self.up[c] = long && !self.up_at_press[s][c];
                }
            }
        }
        self.held = held;
        let mut valves = [Valve::Dump; 4];
        for (c, v) in valves.iter_mut().enumerate() {
            let pumped = SWITCHES
                .iter()
                .any(|&bit| held & bit != 0 && corners(bit).contains(&c));
            *v = if pumped {
                Valve::Pump
            } else if self.up[c] {
                Valve::Hold
            } else {
                Valve::Dump
            };
        }
        valves
    }
}

impl Game {
    /// Each lowrider's switches as its driver holds them (or as a picture forces them), its rams'
    /// valves set from them (before the step, `Built::tend_motors` drives the rams); and what its
    /// rams did over the last step heard (`pump_sound`).
    pub(crate) fn lowrider_tick(&mut self) {
        for slot in 0..self.vehs.len() {
            if self.vehs[slot].built.rams.is_empty() {
                continue;
            }
            self.pump_sound(slot);
            let driver = self.vehs[slot]
                .driver
                .and_then(|id| self.players.iter().find(|p| p.id == id))
                .map_or(0, |p| p.input.hyd);
            let mut held = self.vehs[slot].hyd.forced.unwrap_or(driver);
            // (L is the plow's on a car with a plow and the hydraulics kit both, D-158)
            if crate::plow::has_plow(&self.vehs[slot]) {
                held &= !ALL;
            }
            let valves = self.vehs[slot].hyd.tick(held);
            for (i, v) in valves.iter().enumerate() {
                if let Some(r) = self.vehs[slot].built.rams.get_mut(i) {
                    r.valve = *v;
                }
            }
            if held != 0 {
                self.wake_vehicle(slot);
            }
        }
    }

    /// Lowrider `slot`'s pumps and dump valves heard (D-141's addition: "i want a pump sound"), by
    /// what its rams did over the last step: a `pump` event when the number pumping (a ram moving
    /// out) changes and every `PUMP_TELL` ticks while any does, with its motors' speed (the fastest,
    /// 0 to 1), which the pages hear as the pumps' whine, louder with more of them; a `dump` event
    /// when rams start going in after `DUMP_QUIET` ticks with none, a dump valve's clunk and the
    /// oil's hiss, louder for more valves opened on oil. Each is heard by the zombies as a knock (`hear::reach_of`).
    fn pump_sound(&mut self, slot: usize) {
        let rams = &self.vehs[slot].built.rams;
        let pumping = rams.iter().filter(|r| r.rate > MOVING).count() as u8;
        let dumping = rams.iter().filter(|r| r.rate < -MOVING).count() as u8;
        // (how many dump valves opened on oil: each ram out with its valve open, some of which
        // start going in a tick or two after the first)
        let opened = rams
            .iter()
            .filter(|r| r.valve == Valve::Dump && r.out > 0.001)
            .count() as u8;
        let spin = rams
            .iter()
            .filter(|r| r.rate > MOVING)
            .map(|r| r.spin)
            .fold(0.0f32, f32::max);
        let (was_pump, at_tick, dumped_at) = self.vehs[slot].hyd.told;
        let tell_pump = pumping != was_pump || (pumping > 0 && self.tick >= at_tick + PUMP_TELL);
        let tell_dump = dumping > 0 && self.tick > dumped_at + DUMP_QUIET;
        if dumping > 0 {
            self.vehs[slot].hyd.told.2 = self.tick;
        }
        if !tell_pump && !tell_dump {
            return;
        }
        let at = pose(&self.world, self.vehs[slot].built.chassis).map_or(Vec3::ZERO, |p| p.0);
        if tell_pump {
            let spin = (spin * 100.0).round() / 100.0;
            self.event("pump", at, json!({"veh": slot, "n": pumping, "spin": spin}));
            self.vehs[slot].hyd.told.0 = pumping;
            self.vehs[slot].hyd.told.1 = self.tick;
        }
        if tell_dump {
            self.event("dump", at, json!({"veh": slot, "n": opened.max(dumping)}));
        }
    }

    /// The lowrider at its home, at the first step after everything else, the lap boards included
    /// (see the module's note); none with `PLAY_NO_LOWRIDER=1`.
    pub(crate) fn make_lowrider(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if std::env::var_os("PLAY_NO_LOWRIDER").is_some() {
            return Ok(());
        }
        for i in 0..self.city.homes.len() {
            if self.city.homes[i].kind == city::HomeKind::Lowrider {
                self.make_home_car(i)?;
            }
        }
        Ok(())
    }

    /// The lowrider's slot, if one stands at its home.
    #[cfg(test)]
    pub(crate) fn lowrider_slot(&self) -> Option<usize> {
        let i = self
            .city
            .homes
            .iter()
            .position(|h| h.kind == city::HomeKind::Lowrider)?;
        self.home_cars.get(i).copied().flatten()
    }
}

/// What a lowrider's part is drawn in, whatever its paint: its top white vinyl, its bumpers and
/// grille chrome.
pub(crate) fn colour(model: &str, part: &str) -> Option<Value> {
    if model != MODEL {
        return None;
    }
    match part {
        "roof" => Some(json!({ "hex": VINYL })),
        "front_bumper" | "rear_bumper" | "grille" => Some(json!({ "hex": CHROME })),
        _ => None,
    }
}

/// What `part` of the lowrider (its middle `centre` against the chassis's) is drawn with beyond its
/// box: its wheels' whitewalls, chrome dishes and spinners; the grille's bars; its tail lamps
/// standing tall at the tail's ends; the chrome strip along its sides.
pub(crate) fn dress(model: &str, part: &str, centre: Vec3, veh: usize) -> Option<Vec<Vis>> {
    if model != MODEL {
        return None;
    }
    let boxed = |at: [f32; 3], size: [f32; 3], colour: Value| Vis {
        kind: "box",
        dims: [size[0] / 2.0, size[1] / 2.0, size[2] / 2.0],
        at: Vec3::from(at) - centre,
        rot: Quat::IDENTITY,
        colour,
    };
    let hex = |h: &str| json!({ "hex": h });
    let lamp = |kind: &str| json!({"lamp": kind, "veh": veh});
    // a disc on a wheel's face, `out` from its middle along its axle (its own frame: the axle
    // along y)
    let disc = |out: f32, r: f32, thick: f32, colour: &str| Vis {
        kind: "cyl",
        dims: [thick / 2.0, r, 0.0],
        at: Vec3::new(0.0, out, 0.0),
        rot: Quat::IDENTITY,
        colour: hex(colour),
    };
    // a chrome strip along a side panel at x, from z0 to z1
    let strip = |x: f32, z0: f32, z1: f32| {
        boxed(
            [x + 0.032 * x.signum(), 0.33, (z0 + z1) / 2.0],
            [0.008, 0.025, (z1 - z0).abs()],
            hex(CHROME),
        )
    };
    let w = 0.185 / 2.0;
    Some(match part {
        "wheel" => [1.0f32, -1.0]
            .iter()
            .flat_map(|&s| {
                [
                    disc(s * (w + 0.002), 0.245, 0.004, WHITEWALL),
                    disc(s * (w + 0.004), 0.19, 0.006, CHROME),
                    disc(s * (w + 0.02), 0.05, 0.035, CHROME),
                ]
            })
            .collect(),
        // the grille's bars, an egg crate: four across, five up
        "grille" => {
            let mut v: Vec<Vis> = [0.18, 0.26, 0.34, 0.42, 0.5]
                .iter()
                .map(|&y| boxed([0.0, y - 0.05, 2.647], [1.06, 0.012, 0.01], hex("#9aa0a8")))
                .collect();
            v.extend(
                [-0.42, -0.21, 0.0, 0.21, 0.42]
                    .iter()
                    .map(|&x| boxed([x, 0.32, 2.648], [0.012, 0.38, 0.01], hex("#9aa0a8"))),
            );
            v
        }
        // tall tail lamps at the tail's ends, under the boot's corners
        "tail" => vec![
            boxed([0.84, 0.3, -2.945], [0.16, 0.36, 0.02], lamp("tail")),
            boxed([-0.84, 0.3, -2.945], [0.16, 0.36, 0.02], lamp("tail")),
        ],
        "door_l" => vec![strip(0.98, -0.55, 0.85)],
        "door_r" => vec![strip(-0.98, -0.55, 0.85)],
        "side_l" => vec![strip(0.98, -1.33, -0.55)],
        "side_r" => vec![strip(-0.98, -1.33, -0.55)],
        "quarter_l" => vec![strip(0.98, -2.92, -1.33)],
        "quarter_r" => vec![strip(-0.98, -2.92, -1.33)],
        "wing_l" => vec![strip(0.98, 0.85, 2.62)],
        "wing_r" => vec![strip(-0.98, 0.85, 2.62)],
        _ => return None,
    })
}

impl Game {
    /// For pictures, `PLAY_LOWRIDER_DEMO=at[,again]` (D-141): at `at` s (and every `again` s) the
    /// lowrider is set down at its home, its engine on, and its switches worked as a driver would:
    /// all four pumped up and let down, three hops at the front held 0.1, 0.2 and 0.3 s, hops in time
    /// with its bounce (`demo_in_time`), then the back and the right side up so it stands on three
    /// wheels, driven slowly so, and let down.
    pub(crate) fn lowrider_demo(&mut self) {
        let Ok(v) = std::env::var("PLAY_LOWRIDER_DEMO") else {
            return;
        };
        let n: Vec<f32> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
        let Some(&at) = n.first() else {
            return;
        };
        let again = n.get(1).copied().unwrap_or(0.0);
        let Some(i) = self
            .city
            .homes
            .iter()
            .position(|h| h.kind == city::HomeKind::Lowrider)
        else {
            return;
        };
        let Some(slot) = self.home_cars.get(i).copied().flatten() else {
            return;
        };
        let t0 = (at / DT).round() as u64;
        if self.tick < t0 {
            return;
        }
        let every = (again / DT).round() as u64;
        let k = if every > 0 {
            (self.tick - t0) % every
        } else {
            self.tick - t0
        };
        if k == 0 {
            let h = self.city.homes[i].clone();
            let Ok(mut file) = vehicle::load(&self.root.join(vehicle::model_path(MODEL))) else {
                return;
            };
            tune(&mut file);
            let group = self.vehs[slot].group;
            self.despawn_vehicle(slot);
            let at = Vec3::from(h.at);
            let at = at.with_y(self.floor_at(at.x, at.z, 3.0));
            if self
                .spawn_vehicle(MODEL, file, group, at, h.heading, false, Some(PAINT.into()))
                .is_err()
            {
                return;
            }
            self.rouse(slot);
            self.vehs[slot].ign.run = ignition::Run::On;
            println!("play: the lowrider demo: set down at home");
        }
        let secs = k as f32 * DT;
        let mut held = demo_switches(secs);
        // (hops in time: F held 0.3 s each time the nose, back on the road, stops going down)
        if (RHYTHM.0..RHYTHM.1).contains(&secs) {
            held |= self.demo_in_time(slot, secs);
        }
        self.vehs[slot].hyd.forced = Some(held);
        // (driven slowly on three wheels, then stopped)
        if (DRIVE.0..DRIVE.1 + 2.0).contains(&secs) {
            let speed = pose(&self.world, self.vehs[slot].built.chassis)
                .zip(self.world.body(self.vehs[slot].built.chassis).ok())
                .map_or(0.0, |((_, r), b)| {
                    Vec3::from(b.linear_velocity()).dot(r * Vec3::Z)
                });
            let want = if secs < DRIVE.1 { 8.0 / 3.6 } else { 0.0 };
            let input = Input {
                f: ((want - speed) * 1.5).clamp(-1.0, 0.5),
                ..Input::default()
            };
            let (mut shifted, mut grind) = (None, false);
            self.drive_with(None, slot, input, &mut shifted, &mut grind);
        }
    }
}

/// The demo's hops in time (s after it was set down), and its drive on three wheels.
const RHYTHM: (f32, f32) = (9.5, 15.0);
const DRIVE: (f32, f32) = (18.0, 22.0);

impl Game {
    /// The demo's F in time with the bounce: pressed 0.3 s at `RHYTHM`'s start and again each time
    /// the nose, landed, stops going down, never sooner than 0.5 s after the last press.
    fn demo_in_time(&mut self, slot: usize, secs: f32) -> u8 {
        let nose = {
            let v = &self.vehs[slot];
            let at = v
                .file
                .panels
                .iter()
                .find(|p| p.id == "front_bumper")
                .map_or(Vec3::ZERO, |p| Vec3::from(p.at));
            pose(&self.world, v.built.chassis).map_or(0.0, |(p, r)| (p + r * at).y)
        };
        let touching = match self.vehs[slot].built.vehicle {
            Ride::Car(id) => self
                .world
                .vehicle(id)
                .is_ok_and(|c| (0..2).all(|i| c.wheel(i).is_some_and(|w| w.contact.is_some()))),
            _ => false,
        };
        let (until, last, was, landed) = self.vehs[slot].hyd.demo;
        let tick = self.tick;
        let first = secs < RHYTHM.0 + DT;
        let landed = (landed || (touching && tick > last + 12)) && !first;
        let press = first || (landed && nose >= was && tick > last + 30);
        let d = &mut self.vehs[slot].hyd.demo;
        if press {
            *d = (tick + 18, tick, nose, false);
        } else {
            *d = (until, last, nose, landed);
        }
        if tick < self.vehs[slot].hyd.demo.0 {
            FRONT
        } else {
            0
        }
    }
}

/// The demo's switches at `secs` after it was set down (`lowrider_demo`), but its hops in time.
pub(crate) fn demo_switches(secs: f32) -> u8 {
    let within = |a: f32, b: f32| (a..b).contains(&secs);
    if within(1.0, 2.0) {
        // all four up and held there
        ALL
    } else if within(3.5, 3.6) {
        // a tap: down
        ALL
    } else if within(5.0, 5.1) || within(6.5, 6.7) || within(8.0, 8.3) {
        // three hops at the front, each held longer: 0.1, 0.2 and 0.3 s
        FRONT
    } else if within(16.0, 17.0) {
        // the back and the right side up: the left front wheel off the road, on the side a camera
        // in the street sees
        BACK | RIGHT
    } else if within(24.5, 24.6) {
        // a tap of each: down
        BACK | RIGHT
    } else {
        0
    }
}
