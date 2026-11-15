//! The pit garage's cars standing ready (D-156; the owner, 2026-11-11: "let's have a few more
//! prebuilt options available in the pit garage - 2 track cars, 2 motorcycles, 2 rally cars ... red
//! and blue each, if someone takes them the new ones are orange and green, then back to red and
//! blue, alternating").
//!
//! Six vehicles stand in a row in the pit garage's west bay (`city::Pits::garage`'s first, beside
//! the middle bay's terminal and its pad), noses out to the pit boxes and the pit lane before
//! them (the garage inside the track's gates since D-140's fifth addition): from the west wall the two motorbikes, the two rally cars, the two track cars, each pair
//! red then blue, in the shop's red and blue. Each spot is a home (`comeback::Kind::Ready`): the one
//! standing there driven or pushed more than `comeback::AWAY` m off it, or burning, for `AFTER` s,
//! a fresh one comes there, parked, in its spot's next paint: the red spot's orange, then red
//! again; the blue spot's green, then blue. The rest is the homes' rule (`comeback.rs`): not into
//! anything standing there, at most `comeback::MOST` of a spot's in the world, the oldest nobody is
//! in taken away only with nobody near it. They are cars standing ready, not orders: nothing is
//! built or delivered.
//!
//! The track cars stand ready as the owner ordered his own at the factory (D-156's addition, the
//! owner, 2026-11-12: "it was absolutely amazing ... i think we need the cars prebuilt by the track
//! to have some of these specs, at least the track car"): `track_spec`, the factory's own numbers
//! (`factory::Spec::apply`) on their files, kept through a rebuild and an eraser as a factory car's
//! are, their paints their spots'. The rally cars and the motorbikes are as their files have them.
//!
//! They are made at the first step after everything else, the court house's walls included
//! (`make_ready`), so every body made before is made as it was; `PLAY_NO_READY=1` leaves them out,
//! for a scene whose dice they turn.

use super::*;
use crate::comeback::Kind;

/// Taken this long (s), a fresh one comes to its spot: a short wait, the homes' minute shortened.
pub(crate) const AFTER: f32 = 10.0;
/// The shop's red, blue, orange and green (the page's `SHOP_PAINTS`).
pub(crate) const RED: &str = "#b3261e";
pub(crate) const BLUE: &str = "#1f5fbf";
pub(crate) const ORANGE: &str = "#e8731c";
pub(crate) const GREEN: &str = "#2f8f3a";
/// The row from the west bay's west wall: each spot's model, its middle's distance from the wall
/// (m; a metre between their outlines), and its paints in turn.
pub(crate) const SPOTS: [(&str, f32, [&str; 2]); 6] = [
    ("motorbike", 1.35, [RED, ORANGE]),
    ("motorbike", 3.05, [BLUE, GREEN]),
    ("rally", 5.25, [RED, ORANGE]),
    ("rally", 7.95, [BLUE, GREEN]),
    ("trackcar", 10.7, [RED, ORANGE]),
    ("trackcar", 13.5, [BLUE, GREEN]),
];
/// Each one's middle this far in from the bay's open front (m): its nose a metre or more inside.
const IN_FROM_FRONT: f32 = 3.0;

/// The track cars' numbers (D-156's addition): the owner's own order at the factory, word for word
/// as the server logged it, "a track car with a race engine, stiff springs, lowered 5 cm, soft
/// tyres, its electric motor fitted", named by the factory console's own ids.
pub(crate) fn track_spec() -> crate::factory::Spec {
    crate::factory::Spec::named(Some("race"), None, Some("stiff")).with(
        Some("low"),
        Some("soft"),
        Some("electric"),
    )
}

/// The factory's numbers a car standing at its place is made with (D-156's second addition, the
/// owner, 2026-11-13: "i think the rally cars and bikes (maybe all of them) and the beamer should
/// get the sticky tires, maybe not the stiff ride / oh and the roadster should get sticky tires and
/// stiff ride"): sticky tyres (the factory's soft) on the rally car, the motorbike, the e-bike and
/// the sports saloon (his "beamer", D-117, D-131), and on the roadster stiff springs with them;
/// none on any other. Made at its bay, its home, its rack or its pit garage spot (`lot_vehicle`,
/// `rack_bike`, `make_ready`), and kept through a rebuild; the dealership's builds and the
/// factory's orders are as they were. This is the one place these are chosen.
pub(crate) fn standing_spec(model: &str) -> Option<crate::factory::Spec> {
    let factory = |springs: Option<&str>, tyres: Option<&str>| {
        crate::factory::Spec::named(None, None, springs).with(None, tyres, None)
    };
    match model {
        "rally" | "motorbike" | "ebike" | "saloon" => Some(factory(None, Some("soft"))),
        "roadster" => Some(factory(Some("stiff"), Some("soft"))),
        _ => None,
    }
}

/// The numbers a pit garage spot's model stands ready with: the track car's, `track_spec`; the
/// others their `standing_spec`.
pub(crate) fn spec_of(model: &str) -> Option<crate::factory::Spec> {
    match model {
        "trackcar" => Some(track_spec()),
        m => standing_spec(m),
    }
}

impl Game {
    /// Where the spots are: each one's ground point (its middle, on the floor) and heading
    /// (degrees: north, out of the bay), none without the pits.
    pub(crate) fn ready_spots(&self) -> Vec<(&'static str, Vec3, [&'static str; 2])> {
        let Some(bay) = self.city.pits.as_ref().and_then(|p| p.garage.first()) else {
            return Vec::new();
        };
        SPOTS
            .iter()
            .map(|&(model, x, paints)| {
                let at = Vec3::new(bay[0] + x, 0.0, bay[3] - IN_FROM_FRONT);
                (model, at.with_y(self.floor_at(at.x, at.z, 2.0)), paints)
            })
            .collect()
    }

    /// The six in their spots, each spot watched from now (`comeback::Kind::Ready`).
    pub(crate) fn make_ready(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if std::env::var_os("PLAY_NO_READY").is_some()
            || std::env::var_os("PLAY_NO_TRACK").is_some()
        {
            return Ok(());
        }
        for (model, at, paints) in self.ready_spots() {
            let bay = city::Bay {
                model,
                name: model,
                at: [at.x, at.y, at.z],
                heading: 0.0,
                spot: [at.x, at.y, at.z],
                lines: None,
            };
            let spec = spec_of(model);
            let slot =
                self.lot_vehicle_spec(&bay, self.vehs.len(), Some(paints[0].into()), spec)?;
            self.watch_home(Kind::Ready, vec![slot], at, 0.0);
            if let Some(c) = self.comebacks.last_mut() {
                c.paints = paints.iter().map(|p| p.to_string()).collect();
                c.spec = spec;
            }
        }
        println!(
            "play: the pit garage's ready cars: {} in their spots",
            SPOTS.len()
        );
        Ok(())
    }
    /// For pictures, `PLAY_READY_DEMO=secs`: that many seconds in, the red rally car rolled out of
    /// its spot north onto the apron (in neutral, its hand brake let off, its bodies sent along at
    /// 3.5 m/s for two thirds of a second, its hand brake on again 2.5 s later), so a fresh one comes
    /// in its next paint `AFTER` s after it is out.
    pub(crate) fn ready_demo(&mut self) {
        let Some(at_s) = std::env::var("PLAY_READY_DEMO")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
        else {
            return;
        };
        let at = (at_s / DT) as u64;
        if !(at..=at + 150).contains(&self.tick) {
            return;
        }
        let Some(slot) = self
            .comebacks
            .iter()
            .filter(|c| c.kind == Kind::Ready)
            .map(|c| c.home[0])
            .chain(
                self.comebacks
                    .iter()
                    .flat_map(|c| c.taken.iter().map(|g| g[0])),
            )
            .find(|&s| self.vehs[s].model == "rally" && self.vehs[s].paint.as_deref() == Some(RED))
        else {
            return;
        };
        if self.tick == at {
            self.rouse(slot);
            if let Ride::Car(id) = self.vehs[slot].built.vehicle {
                if let Ok(mut c) = self.world.vehicle_mut(id) {
                    c.set_gear(0, 1.0);
                }
            }
            self.vehs[slot].gear = 0;
            self.vehs[slot].want = 0;
            println!("play: the ready demo: the red rally car rolled out of its spot");
        }
        let hold = self.tick == at + 150;
        let built = &mut self.vehs[slot].built;
        built.set_input(
            &mut self.world,
            DriverInput {
                hand_brake: if hold { 1.0 } else { 0.0 },
                ..DriverInput::default()
            },
        );
        if self.tick >= at + 40 {
            return;
        }
        let bodies: Vec<BodyId> = std::iter::once(built.chassis)
            .chain(
                built
                    .panels
                    .iter()
                    .filter(|p| p.weld.is_some())
                    .map(|p| p.body),
            )
            .collect();
        for b in bodies {
            if let Ok(mut b) = self.world.body_mut(b) {
                b.activate();
                let _ = b.set_linear_velocity(oxijolt::Vec3::new(0.0, 0.0, 3.5));
            }
        }
    }

    /// For pictures, `PLAY_TRACKSPEC_DEMO=secs`: that many seconds in, the red ready track car set
    /// on the race track's middle line 150 m before the start line, its motor on, and driven round
    /// by a script as the measures' laps are (the wheel at the middle line ahead, the gas full but
    /// for the corner speed `PLAY_TRACKSPEC_DEMO_G` g of pull round the bend ahead allows, met by
    /// braking at 7 m/s², eased while it slips past 6 degrees). Its spot is left taken, so a fresh
    /// orange one comes to it.
    pub(crate) fn trackspec_demo(&mut self) {
        let Some(at_s) = std::env::var("PLAY_TRACKSPEC_DEMO")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
        else {
            return;
        };
        let at = (at_s / DT) as u64;
        if self.tick < at {
            return;
        }
        let pull = std::env::var("PLAY_TRACKSPEC_DEMO_G")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(1.2);
        static LINE: std::sync::OnceLock<(Vec<Vec3>, Vec<f32>)> = std::sync::OnceLock::new();
        let c = &self.city;
        let (line, corner) = LINE.get_or_init(|| {
            let h0 = c.half + city::HW_VERGE;
            let ring = city::ring(h0, city::TRACK_IN + city::TRACK_WIDTH / 2.0, 1.0, 1.0);
            let pts: Vec<Vec3> = ring
                .iter()
                .map(|(a, _, _)| *a + Vec3::Y * c.track_y(*a))
                .collect();
            let n = pts.len();
            let corner = (0..n)
                .map(|i| {
                    let (a, b, d) = (
                        pts[(i + n - 12) % n].with_y(0.0),
                        pts[i].with_y(0.0),
                        pts[(i + 12) % n].with_y(0.0),
                    );
                    let cross = (b - a).cross(d - a).y.abs();
                    let r = if cross < 1e-3 {
                        f32::INFINITY
                    } else {
                        a.distance(b) * b.distance(d) * d.distance(a) / (2.0 * cross)
                    };
                    (pull * 9.81 * r).sqrt()
                })
                .collect();
            (pts, corner)
        });
        let n = line.len();
        if n < 30 {
            return;
        }
        let nearest = |p: Vec3| {
            (0..n)
                .min_by(|&a, &b| {
                    (line[a] - p)
                        .with_y(0.0)
                        .length()
                        .total_cmp(&(line[b] - p).with_y(0.0).length())
                })
                .unwrap_or(0)
        };
        if self.tick == at {
            let Some(slot) = self
                .comebacks
                .iter()
                .filter(|c| c.kind == Kind::Ready)
                .map(|c| c.home[0])
                .find(|&s| {
                    self.vehs[s].model == "trackcar" && self.vehs[s].paint.as_deref() == Some(RED)
                })
            else {
                return;
            };
            let Some(tr) = self.city.track.as_ref() else {
                return;
            };
            let mid = (tr.line[0] + tr.line[1]) / 2.0;
            let i0 = (nearest(mid) + n - 150) % n;
            let (p, q) = (line[i0], line[(i0 + 5) % n]);
            let way = (q - p).with_y(0.0).normalize();
            let bay = city::Bay {
                model: "trackcar",
                name: "trackcar",
                at: [p.x, p.y, p.z],
                heading: way.x.atan2(way.z).to_degrees(),
                spot: [p.x, p.y, p.z],
                lines: None,
            };
            self.despawn_vehicle(slot);
            if self
                .lot_vehicle_spec(&bay, slot, Some(RED.into()), Some(track_spec()))
                .is_err()
            {
                return;
            }
            self.rouse(slot);
            self.vehs[slot].ign.parked = false;
            self.vehs[slot].ign.run = ignition::Run::On;
            println!("play: the track spec demo: the red track car on the track");
        }
        // the red track car on the track, driven by the script
        let Some(slot) = (0..self.vehs.len()).find(|&s| {
            self.vehs[s].model == "trackcar"
                && self.vehs[s].paint.as_deref() == Some(RED)
                && self.vehs[s].driver.is_none()
                && pose(&self.world, self.vehs[s].built.chassis)
                    .is_some_and(|(p, _)| (line[nearest(p)] - p).with_y(0.0).length() < 20.0)
        }) else {
            return;
        };
        let ch = self.vehs[slot].built.chassis;
        let Some((p, r)) = pose(&self.world, ch) else {
            return;
        };
        let vel = self
            .world
            .body(ch)
            .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
        let nose = (r * Vec3::Z).with_y(0.0).normalize_or_zero();
        let v = vel.dot(r * Vec3::Z);
        let near = nearest(p);
        let ahead = line[(near + 8 + (v.max(0.0) * 0.5) as usize) % n];
        let want = (ahead - p).with_y(0.0).normalize_or_zero();
        let err = nose.cross(want).y.atan2(nose.dot(want));
        const BRAKE: f32 = 7.0;
        let reach = (v * v / (2.0 * BRAKE) + 30.0) as usize;
        let allowed = (0..reach)
            .map(|k| {
                let c = corner[(near + k) % n];
                (c * c + 2.0 * BRAKE * k as f32).sqrt()
            })
            .fold(f32::INFINITY, f32::min);
        let flat = vel.with_y(0.0);
        let beta = if flat.length() > 2.0 {
            let mut b = flat.x.atan2(flat.z) - nose.x.atan2(nose.z);
            while b > std::f32::consts::PI {
                b -= std::f32::consts::TAU;
            }
            while b < -std::f32::consts::PI {
                b += std::f32::consts::TAU;
            }
            b.to_degrees()
        } else {
            0.0
        };
        let mut f = if v > allowed + 1.0 {
            -1.0
        } else if v > allowed - 1.0 {
            0.2
        } else {
            1.0
        };
        if f > 0.0 && beta.abs() > 6.0 {
            f = 0.3;
        }
        self.auto_command(
            slot,
            crate::autodrive::Command {
                f,
                s: (-err / 0.35).clamp(-1.0, 1.0),
                hb: false,
                gear: (self.vehs[slot].gear < 1).then_some(1),
                crank: false,
            },
        );
    }
}
