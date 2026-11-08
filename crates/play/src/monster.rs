//! The monster truck's drawing (D-132; the owner said "sure" to a monster truck, D-124, and the
//! plan has it: "Tyres about 1.7 m, long springs, light body up high; drives over cars and
//! flattens their roofs"). Its body is `vehicles/monster.toml`; what it is drawn with that its
//! physics does not have (`dress`): its tube frame over the frame's one box (which is not drawn),
//! the coil-overs from the frame toward each wheel, and its tail lamps on the tailgate. Its home is
//! on the race track's grass by the grid (`city::HomeKind::Monster`), made after the track
//! (`Game::make_track_homes`); a fresh one comes home as the showroom's do (`comeback`).

use super::*;

/// Its body's paint (a hex paint, as the shop's, D-36).
pub(crate) const PAINT: &str = "#7b3fd0";

/// The frame's tubes' radius (m).
const TUBE_R: f32 = 0.05;

pub(crate) fn dress(model: &str, part: &str, centre: Vec3, veh: usize) -> Option<Vec<Vis>> {
    if model != "monster" {
        return None;
    }
    let tube = |a: [f32; 3], b: [f32; 3], r: f32, colour: Value| {
        let (a, b) = (Vec3::from(a), Vec3::from(b));
        let d = b - a;
        Vis {
            kind: "cyl",
            dims: [d.length() / 2.0, r, 0.0],
            at: (a + b) / 2.0 - centre,
            rot: Quat::from_rotation_arc(Vec3::Y, d.normalize()),
            colour,
        }
    };
    let boxed = |at: [f32; 3], size: [f32; 3], colour: Value| Vis {
        kind: "box",
        dims: [size[0] / 2.0, size[1] / 2.0, size[2] / 2.0],
        at: Vec3::from(at) - centre,
        rot: Quat::IDENTITY,
        colour,
    };
    Some(match part {
        // the frame: two rails the length of it, cross tubes, and a coil-over from the rail out
        // toward each wheel's hub (drawn on the frame, so it does not follow the wheel's travel)
        "chassis" => {
            let black = json!({"p": 6});
            let mut v = Vec::new();
            for x in [0.55f32, -0.55] {
                v.push(tube([x, 0.0, -2.55], [x, 0.0, 2.55], TUBE_R, black.clone()));
                v.push(tube(
                    [x, 0.15, -1.9],
                    [x, 0.15, 1.9],
                    TUBE_R * 0.8,
                    black.clone(),
                ));
            }
            for z in [-2.5f32, -1.7, -0.6, 0.6, 1.7, 2.5] {
                v.push(tube([-0.55, 0.0, z], [0.55, 0.0, z], TUBE_R, black.clone()));
            }
            for (x, z) in [(1.0f32, 1.7f32), (-1.0, 1.7), (1.0, -1.7), (-1.0, -1.7)] {
                let side = x.signum();
                v.push(tube(
                    [side * 0.55, 0.15, z],
                    [x, -0.25, z],
                    0.07,
                    json!({"p": 9}),
                ));
            }
            v
        }
        "tailgate" => [0.9f32, -0.9]
            .iter()
            .map(|&x| {
                boxed(
                    [x, 1.6, -2.628],
                    [0.26, 0.14, 0.012],
                    json!({"lamp": "tail", "veh": veh}),
                )
            })
            .collect(),
        _ => return None,
    })
}

impl Game {
    /// For pictures, `PLAY_MONSTER_DEMO=at,kmh[,ahead]`: `at` s after the server starts, a sedan is
    /// parked broadside `ahead` m (16 unless given) in front of the town's monster truck at its
    /// home, and the truck is driven straight on at `kmh` by nobody's hands for 14 s: its key on, in
    /// first, the gas by how far its speed is off, through the game's own drive (`drive_with`), as a
    /// driver would. Called each tick after `engines_before`.
    pub(crate) fn monster_demo(&mut self) {
        let Ok(v) = std::env::var("PLAY_MONSTER_DEMO") else {
            return;
        };
        let n: Vec<f32> = v
            .split(',')
            .filter_map(|s| s.trim().parse::<f32>().ok())
            .collect();
        let (Some(&at), Some(&kmh)) = (n.first(), n.get(1)) else {
            return;
        };
        let ahead = n.get(2).copied().unwrap_or(16.0);
        let Some(i) = self
            .city
            .homes
            .iter()
            .position(|h| h.kind == city::HomeKind::Monster)
        else {
            return;
        };
        let Some(slot) = self.home_cars.get(i).copied().flatten() else {
            return;
        };
        let t0 = (at / DT).round() as u64;
        if self.tick < t0 || self.tick > t0 + (14.0 / DT) as u64 {
            return;
        }
        if self.tick == t0 {
            let h = self.city.homes[i].clone();
            let fwd = Vec3::new(
                h.heading.to_radians().sin(),
                0.0,
                h.heading.to_radians().cos(),
            );
            let spot = Vec3::from(h.at) + fwd * ahead;
            let floor = self.floor_at(spot.x, spot.z, 3.0);
            let mut file = match vehicle::load(&self.root.join(vehicle::model_path("sedan"))) {
                Ok(f) => f,
                Err(e) => {
                    eprintln!("play: the monster demo's sedan: {}", e.join("; "));
                    return;
                }
            };
            tune(&mut file);
            let group = self.vehs.len() as u32 + 1;
            if let Err(e) = self.spawn_vehicle(
                "sedan",
                file,
                group,
                spot.with_y(floor),
                h.heading + 90.0,
                false,
                None,
            ) {
                eprintln!("play: the monster demo's sedan: {e}");
                return;
            }
            self.vehs[slot].ign.run = ignition::Run::On;
            println!(
                "play: the monster demo: a sedan broadside {ahead} m ahead of the monster truck, driven at {kmh} km/h"
            );
        }
        let speed = pose(&self.world, self.vehs[slot].built.chassis)
            .zip(self.world.body(self.vehs[slot].built.chassis).ok())
            .map_or(0.0, |((_, r), b)| {
                Vec3::from(b.linear_velocity()).dot(r * Vec3::Z)
            });
        let input = Input {
            f: ((kmh / 3.6 - speed) * 2.0).clamp(-1.0, 1.0),
            ..Input::default()
        };
        let (mut shifted, mut grind) = (None, false);
        self.drive_with(None, slot, input, &mut shifted, &mut grind);
    }
}

impl Game {
    /// For pictures, `PLAY_MONSTER_LAUNCH=at[,again]` (D-137): at `at` s (and every `again` s) the
    /// monster truck is set down at its home, and from a second later driven as a driver holding W
    /// in first for 4 s, then S for 3 s: its wheelie from a standstill.
    pub(crate) fn monster_launch_demo(&mut self) {
        let Ok(v) = std::env::var("PLAY_MONSTER_LAUNCH") else {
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
            .position(|h| h.kind == city::HomeKind::Monster)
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
            let Ok(mut file) = vehicle::load(&self.root.join(vehicle::model_path("monster")))
            else {
                return;
            };
            tune(&mut file);
            let group = self.vehs[slot].group;
            self.despawn_vehicle(slot);
            let at = Vec3::from(h.at);
            let at = at.with_y(self.floor_at(at.x, at.z, 3.0));
            if self
                .spawn_vehicle(
                    "monster",
                    file,
                    group,
                    at,
                    h.heading,
                    false,
                    Some(PAINT.into()),
                )
                .is_err()
            {
                return;
            }
            self.vehs[slot].ign.run = ignition::Run::On;
            println!("play: the monster launch: set down at home");
        }
        let secs = k as f32 * DT;
        if !(1.0..8.0).contains(&secs) {
            return;
        }
        let input = Input {
            f: if secs < 5.0 { 1.0 } else { -1.0 },
            ..Input::default()
        };
        let (mut shifted, mut grind) = (None, false);
        self.drive_with(None, slot, input, &mut shifted, &mut grind);
    }
}
