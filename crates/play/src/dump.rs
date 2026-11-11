//! The dump truck at work (D-133; the owner said "sure" to it, D-124; the sandbox plan's words: "A
//! tipping bed you raise with a key; loads rubble and bodies, dumps them. A hinge with a motor under
//! the bed; the load rides on friction"). Its body is `vehicles/dump.toml`.
//!
//! - **The bed** hangs on a hinge at its back edge whose motor tips it (a `gmat::powered`
//!   hinge, the hoist): L while you drive it raises it to its hinge's far stop, and L again, at any
//!   point on the way, brings it back down, at the speed and with the torque its world settings
//!   give (`dump_tip`, `dump_hoist`). It turns at that speed and eases onto the angle; held there,
//!   a load heavier than its torque holds pushes it down, and one too heavy to lift is not lifted.
//!   L is the key the police car's siren has (D-29), a key of the vehicle you drive: no other key
//!   is taken, and E stays use (D-115).
//! - **The tailgate** is hinged at the floor's back edge, on a hinge whose motor is its latch: while
//!   the bed is down it holds it shut against its stop; once the bed has risen past `LATCH_FREE` it
//!   lets it go, so it falls open and what slides back goes out over it; down again (under
//!   `LATCH_SHUT`, asked to stay down) it swings it shut.
//! - **What it carries** rides on it by contact and friction alone and slides out when it tips
//!   far enough (D-03): nothing here touches the load. The bed's panels meet flesh as any body
//!   does (`carries`), not as D-93 has a vehicle meet it (as if five times heavier): lying in the
//!   bed the dead weigh on it what they weigh. `DUMP_BED_SCALED=1` puts D-93's scale back, for a
//!   comparison.
//!
//! Its home is the freight yard (`city::HomeKind::Dump`), between the two sheds by the north gate;
//! it is made at the first step after the race track, last of all but the helicopter (`make_dump`,
//! D-134), and comes home as
//! the plow does (`comeback::Kind::Car`).

use super::*;

/// The model's name, as its file and the game call it.
pub(crate) const MODEL: &str = "dump";
/// The bed's panel (its hinge has the hoist), and the tailgate's (its hinge has the latch).
pub(crate) const BED: &str = "bed_floor";
pub(crate) const TAILGATE: &str = "tailgate";
/// The panels of the bed (on its floor, and with it), which carry what is put in it.
pub(crate) const BED_PANELS: [&str; 7] = [
    "bed_floor",
    "bed_sill_l",
    "bed_sill_r",
    "bed_l",
    "bed_r",
    "bed_front",
    "tailgate",
];
/// The tailgate's latch lets go once the bed has risen past this (degrees), and shuts it again
/// once the bed, asked down, is under `LATCH_SHUT`.
pub(crate) const LATCH_FREE: f32 = 2.0;
pub(crate) const LATCH_SHUT: f32 = 1.0;
/// Its paint: a works orange on its cab, its bonnet and its bed (a hex paint, as the shop's, D-36).
pub(crate) const PAINT: &str = "#cf7a22";
/// The hoist as its file gives it (`vehicles/dump.toml`): how fast it tips the bed (degrees a
/// second) and the most it turns it or holds it with (kN·m): the world settings' defaults.
pub(crate) const TIP_SPEED: f32 = 5.0;
pub(crate) const HOIST: f32 = 150.0;

/// Whether panel `id` of a `model` carries what is put in it (the dump truck's bed): it meets
/// flesh as any body does, not as D-93's vehicle does.
pub(crate) fn carries(model: &str, id: &str) -> bool {
    // (and the trash truck's scoop, hopper and body, D-143)
    ((model == MODEL && BED_PANELS.contains(&id)) || crate::trash::carries(model, id))
        && !std::env::var("DUMP_BED_SCALED").is_ok_and(|v| v == "1")
}

impl Game {
    /// The dump truck at its home in the freight yard (D-133), at the first step after the race
    /// track, last of all but the helicopter (D-134): a body added to a finished place moves every
    /// body made after it along
    /// (AGENTS.md). `PLAY_NO_DUMP=1` leaves it out, for a scene whose dice it turns.
    pub(crate) fn make_dump(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if std::env::var_os("PLAY_NO_DUMP").is_some() {
            return Ok(());
        }
        for i in 0..self.city.homes.len() {
            if self.city.homes[i].kind == city::HomeKind::Dump {
                self.make_home_car(i)?;
            }
        }
        Ok(())
    }

    /// Whether dump truck `slot`'s bed is asked up (raised or on its way up).
    pub(crate) fn bed_up(&mut self, slot: usize) -> bool {
        self.vehs[slot]
            .built
            .powered(BED)
            .and_then(|b| b.target())
            .is_some_and(|t| t > 0.0)
    }

    /// The angle dump truck `slot`'s bed stands at (degrees), if it still hangs on its hinge.
    pub(crate) fn bed_angle(&mut self, slot: usize) -> Option<f32> {
        let world = &self.world;
        self.vehs[slot]
            .built
            .powered(BED)
            .and_then(|b| b.angle(world))
            .map(f32::to_degrees)
    }

    /// Dump truck `slot`'s bed asked up to its hinge's far stop, or down onto its near one.
    pub(crate) fn dump_bed(&mut self, slot: usize, up: bool) {
        let most = self.vehs[slot]
            .file
            .panels
            .iter()
            .find(|p| p.id == BED)
            .and_then(|p| p.hinge.as_ref())
            .map_or(0.0, |h| h.limits[1].to_radians());
        let Some(bed) = self.vehs[slot].built.powered(BED) else {
            return;
        };
        bed.aim(if up { most } else { 0.0 });
        self.wake_vehicle(slot);
    }

    /// L while driving dump truck `slot` (player `k`): its bed up if it was asked down, down if up.
    pub(crate) fn dump_key(&mut self, k: usize, slot: usize) {
        let up = !self.bed_up(slot);
        self.dump_bed(slot, up);
        let at = self.bed_angle(slot).unwrap_or(f32::NAN);
        println!(
            "play: player {} {} a dump truck's bed (at {at:.1}°)",
            self.players[k].id,
            if up { "raised" } else { "lowered" },
        );
    }

    /// Each tick, every dump truck: its hoist's speed and torque as the world's settings have them,
    /// and its tailgate's latch let go as the bed rises and shut once it is down.
    pub(crate) fn dump_tick(&mut self) {
        let speed = self.settings.get(settings::K::DumpTip);
        let torque = self.settings.get(settings::K::DumpHoist) * 1000.0;
        for slot in 0..self.vehs.len() {
            if self.vehs[slot].model != MODEL {
                continue;
            }
            let world = &self.world;
            let built = &mut self.vehs[slot].built;
            let (angle, down) = match built.powered(BED) {
                Some(b) => {
                    b.motor.speed = speed;
                    b.motor.torque = torque;
                    (
                        b.angle(world).unwrap_or(0.0).to_degrees(),
                        b.target().is_some_and(|t| t <= 0.0),
                    )
                }
                // (the bed torn off: the tailgate goes with it)
                None => continue,
            };
            let Some(gate) = built.powered(TAILGATE) else {
                continue;
            };
            if angle > LATCH_FREE && gate.target().is_some() {
                gate.free();
            } else if down && angle < LATCH_SHUT && gate.target().is_none() {
                gate.aim(0.0);
            }
        }
    }
}

impl Game {
    /// For pictures, `PLAY_DUMP_DEMO=x,z,heading,load,tip,lower[,again[,n]]` (seconds by the
    /// server's clock, `again` 0 for one round): at `load` the dump truck is set down parked at
    /// (x, z) facing `heading` (degrees), and a second later `n` zombies (8 by default) are dropped
    /// dead in its bed, as `PLAY_FADE_DEMO` drops them (their motors stopped, no brains); at `tip` its bed is asked
    /// up as L asks it, at `lower` down; 6 s after that the dead it tipped out fade (D-130's
    /// addition). Every `again` s the same, so a page that joins late sees a whole round.
    pub(crate) fn dump_demo(&mut self) {
        static DEMO: std::sync::OnceLock<Option<[f32; 8]>> = std::sync::OnceLock::new();
        let Some([x, z, heading, load, tip, lower, again, n]) = *DEMO.get_or_init(|| {
            let v = std::env::var("PLAY_DUMP_DEMO").ok()?;
            let f: Vec<f32> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
            match f[..] {
                [x, z, h, l, t, w] => Some([x, z, h, l, t, w, 0.0, 8.0]),
                [x, z, h, l, t, w, a] => Some([x, z, h, l, t, w, a, 8.0]),
                [x, z, h, l, t, w, a, n] => Some([x, z, h, l, t, w, a, n]),
                _ => {
                    eprintln!(
                        "play: PLAY_DUMP_DEMO is x,z,heading,load,tip,lower[,again[,n]], not {v:?}"
                    );
                    None
                }
            }
        }) else {
            return;
        };
        let ticks = |s: f32| (s / DT).round() as u64;
        let tick = self.tick;
        let at = |s: f32| match ticks(again) {
            0 => tick == ticks(s),
            every => tick >= ticks(s) && (tick - ticks(s)) % every == 0,
        };
        let Some(slot) = self.vehs.iter().position(|v| v.model == MODEL) else {
            return;
        };
        if at(load) {
            let Ok(mut file) = vehicle::load(&self.root.join(vehicle::model_path(MODEL))) else {
                return;
            };
            tune(&mut file);
            let group = self.vehs[slot].group;
            self.despawn_vehicle(slot);
            let place = Vec3::new(x, 0.0, z);
            let place = place.with_y(self.floor_at(x, z, 3.0));
            if self
                .spawn_vehicle(
                    MODEL,
                    file,
                    group,
                    place,
                    heading,
                    false,
                    crate::fastcars::paint_of(MODEL),
                )
                .is_err()
            {
                return;
            }
            println!("play: PLAY_DUMP_DEMO: the dump truck at ({x:.0}, {z:.0})");
        }
        // (a second later, on its springs, the dead dropped in)
        if at(load + 1.0) {
            let (p, r) = match self.vehs[slot]
                .built
                .panels
                .iter()
                .find(|q| q.id == BED)
                .and_then(|q| pose(&self.world, q.body))
            {
                Some(q) => q,
                None => return,
            };
            let n = n.max(0.0) as usize;
            let along = n.div_ceil(2).max(1);
            for i in 0..n {
                let (row, col) = (i / 2, i % 2);
                let lx = if col == 0 { 0.5 } else { -0.5 };
                let lz = 1.3 - 2.9 * (row as f32 + 0.5) / along as f32;
                let feet = p + r * Vec3::new(lx, 0.08, lz);
                if let Err(e) = self.spawn_zombie_of(0, feet, i as f32 * 0.9) {
                    eprintln!("play: PLAY_DUMP_DEMO: {e}");
                    continue;
                }
                let zi = self.zombies.len() - 1;
                if let Ok(mut rag) = self.world.ragdoll_mut(self.zombies[zi].body.id) {
                    rag.stop_motors();
                }
                self.zombies[zi].brain = None;
                self.zombies[zi].settle = 0;
            }
            println!("play: PLAY_DUMP_DEMO: {n} dropped dead in its bed");
        }
        if at(tip) {
            self.dump_bed(slot, true);
            println!("play: PLAY_DUMP_DEMO: its bed up");
        }
        if at(lower) {
            self.dump_bed(slot, false);
            println!("play: PLAY_DUMP_DEMO: its bed down");
        }
        if at(lower + 6.0) {
            let mut bodies: Vec<h::Body> = std::mem::take(&mut self.pieces);
            let mut i = 0;
            while i < self.zombies.len() {
                if self.zombies[i].brain.is_none() {
                    bodies.push(self.zombies.remove(i).body);
                } else {
                    i += 1;
                }
            }
            let n = bodies.len();
            for b in bodies {
                self.fade_body(b);
            }
            println!("play: PLAY_DUMP_DEMO: {n} bodies fading");
        }
    }
}

/// What the dump truck is drawn with that its physics does not have (`dress`): its tail lamps on
/// the back bumper's ends, its exhaust stack up behind the cab on the right, and the amber marker
/// lamps along its roof's front edge.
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
    let lamp = |kind: &str| json!({"lamp": kind, "veh": veh});
    Some(match part {
        "rear_bumper" => vec![
            boxed([0.95, -0.1, -3.682], [0.22, 0.1, 0.02], lamp("tail")),
            boxed([-0.95, -0.1, -3.682], [0.22, 0.1, 0.02], lamp("tail")),
        ],
        "cab_back" => vec![Vis {
            kind: "cyl",
            dims: [0.75, 0.065, 0.0],
            at: Vec3::new(-0.92, 1.3, -0.06) - centre,
            rot: Quat::IDENTITY,
            colour: json!({"p": 9}),
        }],
        "roof" => (0..5)
            .map(|i| {
                let x = -0.5 + 0.25 * i as f32;
                boxed(
                    [x, 1.705, 1.4],
                    [0.09, 0.04, 0.05],
                    json!({"hex": "#e8a030"}),
                )
            })
            .collect(),
        _ => return None,
    })
}
