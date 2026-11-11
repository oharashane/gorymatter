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
}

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
    /// valves set from them (before the step, `Built::tend_motors` drives the rams).
    pub(crate) fn lowrider_tick(&mut self) {
        for slot in 0..self.vehs.len() {
            if self.vehs[slot].built.rams.is_empty() {
                continue;
            }
            let driver = self.vehs[slot]
                .driver
                .and_then(|id| self.players.iter().find(|p| p.id == id))
                .map_or(0, |p| p.input.hyd);
            let held = self.vehs[slot].hyd.forced.unwrap_or(driver);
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
    /// all four pumped up and let down, three hops at the front, then the back and the right side up
    /// so it stands on three wheels, driven slowly so, and let down.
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
        let held = demo_switches(secs);
        self.vehs[slot].hyd.forced = Some(held);
        // (driven slowly on three wheels, then stopped)
        if (12.0..16.0).contains(&secs) || (16.0..18.0).contains(&secs) {
            let speed = pose(&self.world, self.vehs[slot].built.chassis)
                .zip(self.world.body(self.vehs[slot].built.chassis).ok())
                .map_or(0.0, |((_, r), b)| {
                    Vec3::from(b.linear_velocity()).dot(r * Vec3::Z)
                });
            let want = if secs < 16.0 { 8.0 / 3.6 } else { 0.0 };
            let input = Input {
                f: ((want - speed) * 1.5).clamp(-1.0, 0.5),
                ..Input::default()
            };
            let (mut shifted, mut grind) = (None, false);
            self.drive_with(None, slot, input, &mut shifted, &mut grind);
        }
    }
}

/// The demo's switches at `secs` after it was set down (`lowrider_demo`).
pub(crate) fn demo_switches(secs: f32) -> u8 {
    let within = |a: f32, b: f32| (a..b).contains(&secs);
    if within(1.0, 2.0) {
        // all four up and held there
        ALL
    } else if within(3.5, 3.6) {
        // a tap: down
        ALL
    } else if within(5.0, 5.18) || within(6.0, 6.18) || within(7.0, 7.18) {
        // three hops at the front
        FRONT
    } else if within(9.0, 10.0) {
        // the back and the right side up: the left front wheel off the road, on the side a camera
        // in the street sees
        BACK | RIGHT
    } else if within(18.5, 18.6) {
        // a tap of each: down
        BACK | RIGHT
    } else {
        0
    }
}
