//! Pictures of a spider's moves (D-209): `PLAY_MOVES_DEMO=scene,secs`, `secs` s after the first
//! player is in (the page that films it), a scene on a floor far east of the town, said where each
//! second (`moves demo: T s: spider at (x, y, z)`) for the film's camera. Scenes: `crate` (a crate in
//! the way of a spider hunting someone), `block` (a block too heavy to lift), `zombie` (a zombie in
//! its way), and berserk at someone standing: `rip`, `throw`, `slam`, `lasso` (a zombie beside it),
//! `swipe` (a car's door lying by it), `car` (an empty mini by them: the car from above), `flip`
//! (an empty mini, or `PLAY_MOVES_CAR=sedan`, its side 2 m from them: the car flipped), `menu`
//! (the menu's own choices, combos and all).

use super::*;
use crate::moves::Kind;

/// The scene's floor: its middle's top.
const AT: Vec3 = Vec3::new(1000.0, 0.0, -300.0);

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct MovesDemo {
    first_in: Option<u64>,
    made: bool,
    from: u64,
    victim: Option<u32>,
    victim_z: f32,
}

/// The scene asked for and when.
fn asked() -> Option<(String, f32)> {
    static A: std::sync::OnceLock<Option<(String, f32)>> = std::sync::OnceLock::new();
    A.get_or_init(|| {
        let v = std::env::var("PLAY_MOVES_DEMO").ok()?;
        let mut it = v.split(',');
        let scene = it.next()?.trim().to_string();
        let secs = it
            .next()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(20.0);
        Some((scene, secs))
    })
    .clone()
}

impl Game {
    /// Each tick: the moves' scene, if one is asked for (`PLAY_MOVES_DEMO`).
    pub(crate) fn moves_demo(&mut self) {
        let Some((scene, secs)) = asked() else {
            return;
        };
        if self.players.is_empty() {
            return;
        }
        let first = *self.moves_demo.first_in.get_or_insert(self.tick);
        if !self.moves_demo.made {
            if ((self.tick - first) as f32) < secs / DT {
                return;
            }
            self.moves_demo.made = true;
            self.moves_demo.from = self.tick;
            self.moves_demo_set(&scene);
            return;
        }
        let t = (self.tick - self.moves_demo.from) as f32 * DT;
        // (the one it is after, at the floor's middle once they are in)
        if let Some(id) = self.moves_demo.victim
            && let Some(k) = self.players.iter().position(|p| p.id == id)
            && t < 0.6
            && let Some(c) = self.players[k].character
        {
            if let Ok(mut ch) = self.world.character_mut(c) {
                let _ = ch.set_position(RVec3::new(
                    AT.x,
                    AT.y + 0.05,
                    AT.z + self.moves_demo.victim_z,
                ));
            }
            self.players[k].vel = Vec3::ZERO;
        }
        // (the flip begun once they stand by the car, as play's `a_spider_flips_a_car_onto_its_side`
        // begins it: the berserk menu's own approach seldom reached its stand, D-209's third addition)
        if scene == "flip"
            && std::env::var("PLAY_MOVES_ROUND").is_err()
            && self.tick - self.moves_demo.from == (0.8 / DT) as u64
            && let Some(id) = self.moves_demo.victim
            && !self.spiders.is_empty()
        {
            self.begin_move(0, Kind::Flip, crate::moves::Prey::Player(id), None);
        }
        if self.tick % 30 == 0 && !self.spiders.is_empty() {
            let p = self.spiders[0].spider.torso_state(&self.world).0;
            let act = self.spiders[0]
                .moves
                .act
                .as_ref()
                .map_or("none".to_string(), |a| {
                    format!("{} {:?}", a.kind.word(), a.phase)
                });
            println!(
                "moves demo: {t:.1} s: spider at ({:.2}, {:.2}, {:.2}), move {act}",
                p.x, p.y, p.z
            );
        }
    }

    /// The scene made: the floor, the one it is after standing at its middle, the spider and what
    /// the scene puts in its way.
    fn moves_demo_set(&mut self, scene: &str) {
        let half = Vec3::new(60.0, 1.0, 60.0);
        let Ok(shape) = Shape::new_box(half.into()) else {
            return;
        };
        let Ok(floor) = self.world.create_body(
            &shape,
            &BodySettings::new_static()
                .position(RVec3::new(AT.x, AT.y - 1.0, AT.z))
                .friction(0.9),
        ) else {
            return;
        };
        self.add_obj(
            Some(floor),
            None,
            vec![Vis {
                kind: "box",
                dims: [half.x, half.y, half.z],
                at: Vec3::ZERO,
                rot: Quat::IDENTITY,
                colour: json!({"p": 2}),
            }],
        );
        // (by day)
        self.flip_sun(0);
        let (tx, rx) = mpsc::channel();
        drop(rx);
        let id = self.join(tx);
        self.set_name(id, "victim", None);
        self.moves_demo.victim = Some(id);
        // (in the zombie's scene further on, so the zombie is still in the spider's way)
        self.moves_demo.victim_z = if scene == "zombie" { 3.0 } else { 0.0 };
        let berserk = !matches!(scene, "crate" | "block" | "zombie");
        let from = if berserk { -9.0 } else { -16.0 };
        // (the flip's spider set down 6 m off the car's other side, the move begun at once;
        // `PLAY_MOVES_ROUND=1` beyond them as the others are, to come by the menu and go round the car)
        let (start, yaw) = if scene == "flip" && std::env::var("PLAY_MOVES_ROUND").is_err() {
            (AT + Vec3::new(-8.6, 0.0, 0.0), std::f32::consts::FRAC_PI_2)
        } else {
            (AT + Vec3::new(0.0, 0.0, from), 0.0)
        };
        if self.spawn_spider(start, yaw).is_err() {
            return;
        }
        let i = self.spiders.len() - 1;
        let only = match scene {
            "rip" => Some(Kind::Rip),
            "throw" => Some(Kind::Throw),
            "slam" => Some(Kind::Slam),
            "lasso" => Some(Kind::Lasso),
            "swipe" => Some(Kind::Swipe),
            "car" => Some(Kind::Smash),
            "flip" => Some(Kind::Flip),
            _ => None,
        };
        if berserk {
            self.spiders[i].berserk_at = Some(self.tick);
            self.spiders[i].moves.only = only;
        }
        let wood = |g: &mut Game, at: Vec3, half: Vec3, mass: f32| {
            let Ok(shape) = Shape::new_box(half.into()) else {
                return;
            };
            if let Ok(b) = g.world.create_body(
                &shape,
                &BodySettings::new_dynamic()
                    .position(RVec3::new(at.x, at.y + half.y, at.z))
                    .mass(mass)
                    .friction(0.6),
            ) {
                let o = g.add_obj(
                    Some(b),
                    None,
                    vec![Vis {
                        kind: "box",
                        dims: [half.x, half.y, half.z],
                        at: Vec3::ZERO,
                        rot: Quat::IDENTITY,
                        colour: json!({"p": 6}),
                    }],
                );
                g.objs[o].mat = "wood";
            }
        };
        if matches!(scene, "crate" | "block" | "zombie") {
            self.moves_alley(AT, -24.0, 4.0, 3.4);
        }
        match scene {
            "crate" => wood(
                self,
                AT + Vec3::new(0.0, 0.0, -10.0),
                Vec3::splat(0.35),
                40.0,
            ),
            "block" => wood(
                self,
                AT + Vec3::new(0.0, 0.0, -10.0),
                Vec3::new(0.6, 0.5, 0.6),
                1500.0,
            ),
            "zombie" => {
                let _ = self.demo_zombie(AT + Vec3::new(0.0, 0.0, -12.0), std::f32::consts::PI);
            }
            "lasso" => {
                let _ = self.demo_zombie(AT + Vec3::new(2.5, 0.0, -7.0), 0.0);
            }
            "car" => {
                if let Some(old) = self.vehs.iter().position(|v| v.model == "mini")
                    && let Ok(mut file) =
                        vehicle::load(&repo_root().join(vehicle::model_path("mini")))
                {
                    let group = self.vehs[old].group;
                    crate::tune(&mut file);
                    self.despawn_vehicle(old);
                    let _ = self.spawn_vehicle(
                        "mini",
                        file,
                        group,
                        AT + Vec3::new(3.5, 0.6, -3.0),
                        0.0,
                        false,
                        None,
                    );
                }
            }
            // (an empty car, a mini or `PLAY_MOVES_CAR`, its side 2 m from them: the car flipped)
            "flip" => {
                let model = std::env::var("PLAY_MOVES_CAR").unwrap_or_else(|_| "mini".into());
                let model: &'static str = if model == "sedan" { "sedan" } else { "mini" };
                if let Some(old) = self.vehs.iter().position(|v| v.model == model)
                    && let Ok(mut file) =
                        vehicle::load(&repo_root().join(vehicle::model_path(model)))
                {
                    let group = self.vehs[old].group;
                    crate::tune(&mut file);
                    self.despawn_vehicle(old);
                    let _ = self.spawn_vehicle(
                        model,
                        file,
                        group,
                        AT + Vec3::new(-2.0, 0.6, 0.0),
                        0.0,
                        false,
                        None,
                    );
                }
            }
            "swipe" | "menu" => {
                if scene == "menu" {
                    let _ = self.demo_zombie(AT + Vec3::new(2.5, 0.0, -7.0), 0.0);
                }
                self.demo_door(AT + Vec3::new(6.0, 0.6, -9.0));
            }
            _ => {}
        }
        println!(
            "moves demo: {scene}: spider at ({:.2}, {:.2}, {:.2}), victim {id}",
            start.x, 0.7, start.z
        );
    }

    /// Two walls 2.5 m tall along the line through `at` from `z0` to `z1` (m along it), `gap` m
    /// apart: an alley a spider must come down.
    pub(crate) fn moves_alley(&mut self, at: Vec3, z0: f32, z1: f32, gap: f32) {
        for side in [-1.0f32, 1.0] {
            let half = Vec3::new(0.2, 1.25, (z1 - z0) / 2.0);
            let c = at + Vec3::new(side * (gap / 2.0 + 0.2), 1.25, (z0 + z1) / 2.0);
            let Ok(shape) = Shape::new_box(half.into()) else {
                return;
            };
            let Ok(b) = self.world.create_body(
                &shape,
                &BodySettings::new_static().position(RVec3::new(c.x, c.y, c.z)),
            ) else {
                return;
            };
            self.add_obj(
                Some(b),
                None,
                vec![Vis {
                    kind: "box",
                    dims: [half.x, half.y, half.z],
                    at: Vec3::ZERO,
                    rot: Quat::IDENTITY,
                    colour: json!({"p": 4}),
                }],
            );
        }
    }

    /// A sedan at `at` with its left front door torn off and lying beside it (a weapon to hand).
    fn demo_door(&mut self, at: Vec3) {
        let Some(old) = self.vehs.iter().position(|v| v.model == "sedan") else {
            return;
        };
        let group = self.vehs[old].group;
        let Ok(mut file) = vehicle::load(&repo_root().join(vehicle::model_path("sedan"))) else {
            return;
        };
        crate::tune(&mut file);
        self.despawn_vehicle(old);
        let Ok(slot) = self.spawn_vehicle("sedan", file, group, at, 0.0, false, None) else {
            return;
        };
        let Some((c, _)) = pose(&self.world, self.vehs[slot].built.chassis) else {
            return;
        };
        if let Some(k) = self.car_door(slot, c - Vec3::X * 2.0) {
            self.vehs[slot].built.panels[k].detach(&mut self.world);
        }
    }

    /// A zombie of the first kind set down at `feet` facing `yaw` for a scene.
    fn demo_zombie(&mut self, feet: Vec3, yaw: f32) -> Result<(), Box<dyn std::error::Error>> {
        let kit = self.kits.first_mut().ok_or("no zombie kit")?;
        let walk = kit.next_walk % kit.walks.len().max(1);
        kit.next_walk += 1;
        self.spawn_zombie_as(0, walk, Variant::default(), false, feet, yaw)
    }
}
