//! Falls (D-175; the owner, 2026-11-14: "oh players should die when jumping off of large heights
//! ... medium heights you fall and roll like coming off the motorbike"; large about 10 m and up, no
//! injury for a fall, medium about 4 m).
//!
//! - **What counts is how hard you meet what you land on**: your speed into its face along its
//!   normal, against how it moves (`landing`): the floor, a car's roof, a slope (a face whose normal
//!   is `FLOOR_FACE` up or more; a wall is D-97's), anything but flesh, which gives (a body, a
//!   zombie: as D-97's instagib passes over it).
//! - **The bars are the owner's heights at the players' own gravity** (`foot().gravity`, a world
//!   setting, 20 m/s² unless changed, D-28): a fall from `KILLS_FROM` lands at
//!   sqrt(2 g h) (20.0 m/s at 20 m/s²: D-97's instagib speed into a wall, the same speed into the
//!   floor) and kills (`landing_speed`); one from `ROLLS_FROM` (12.6 m/s) and up to it throws you
//!   down to tumble on as a bail does (D-171), and you get up when you come to rest; under it you
//!   land as before. A jump's own height counts with the drop: off a 9 m ledge at the top of a jump
//!   (it rises 1.16 m) you meet the ground from about 10 m.
//! - **Dead where you land** (`kill`, under "other"): your body falls where you met the ground, as
//!   any death's, moving as you moved. A body thrown (a roll, a bail, a crash) that comes down as
//!   hard dies the same (`thrown_landings`).

use super::*;

/// The owner's heights (m): from about 10 m a fall kills, from about 4 m you fall and roll.
pub(crate) const KILLS_FROM: f32 = 10.0;
pub(crate) const ROLLS_FROM: f32 = 4.0;
/// A face you land on is ground (counted here) if its normal is this much up (cos of 60°); a
/// steeper one is a wall (D-97's instagib's).
pub(crate) const FLOOR_FACE: f32 = 0.5;
/// Rolling: the turn a fall straight down gives (rad/s, forward, as a body folds over its knees),
/// and the share of a roll's speed across the ground turned into its tumble (as a ball rolls).
const FOLD: f32 = 3.0;
const TUMBLE: f32 = 0.6;
/// The bars are this share of those speeds: a fall counted in sixtieths of a second meets the
/// ground at the tick it reaches it, so from 10.0 m at 20 m/s² it lands at 20.0 m/s to the last
/// digit (60 ticks of 1/3 m/s), on the bar itself; 2% under, a fall from 10 m kills and one from
/// 9.5 m (19.3 m/s) does not, one from 4 m (12.7 m/s) rolls and one from 3.5 m (11.7) lands.
const BAR_SHARE: f32 = 0.98;
/// A thrown body stops from a fall within this many ticks (0.1 s): from 15 m it went from 16.0 m/s
/// down to 2.3 in five.
pub(crate) const STOP_TICKS: usize = 6;

/// The speed (m/s) a fall from `height` m lands at under `gravity` (m/s²): sqrt(2 g h).
pub(crate) fn landing_speed(gravity: f32, height: f32) -> f32 {
    (2.0 * gravity * height).max(0.0).sqrt()
}

/// What a landing does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Landing {
    /// As before: on your feet.
    Feet,
    /// Thrown down to tumble on, at this speed across the ground (m/s); how hard they met it (m/s).
    Roll(Vec3, f32),
    /// Dead where you land; how hard they met it (m/s).
    Dies(f32),
}

impl Game {
    /// The bars at the world's gravity for players (m/s): the speed into the ground that kills and
    /// the one that rolls you.
    pub(crate) fn fall_bars(&self) -> (f32, f32) {
        let g = self.settings.foot().gravity;
        (
            landing_speed(g, KILLS_FROM) * BAR_SHARE,
            landing_speed(g, ROLLS_FROM) * BAR_SHARE,
        )
    }

    /// How hard player `k`'s move this tick (`asked`, the velocity the walk gave it) met the ground:
    /// their speed into each face they touch after it whose normal is `FLOOR_FACE` up or more,
    /// against how that face moved (a car's roof), the most of them; nothing of flesh.
    pub(crate) fn landed_into(&self, k: usize, asked: Vec3) -> f32 {
        let Some(c) = self.players[k]
            .character
            .and_then(|c| self.world.character(c).ok())
        else {
            return 0.0;
        };
        c.active_contacts()
            .into_iter()
            .filter(|t| t.body.is_none_or(|b| !self.is_flesh(b)))
            .map(|t| {
                let n = Vec3::from(t.contact_normal).normalize_or_zero();
                let v = asked - Vec3::from(t.linear_velocity);
                (n, v)
            })
            .filter(|(n, _)| n.y >= FLOOR_FACE)
            .map(|(n, v)| -v.dot(n))
            .fold(0.0, f32::max)
    }

    /// What player `k`'s landing this tick does (D-175), `asked` the velocity the walk gave their
    /// move: dead at `KILLS_FROM`'s speed into the ground or more, thrown down to roll at
    /// `ROLLS_FROM`'s, else on their feet. `kept` is what the world let them keep of it (their way
    /// across the ground, for the roll).
    pub(crate) fn landing(&self, k: usize, asked: Vec3, kept: Vec3) -> Landing {
        // (the world's `fall_damage` off, triage, D-214: on your feet from any height, as before
        // D-175)
        if !self.settings.on(settings::K::FallDamage) {
            return Landing::Feet;
        }
        let into = self.landed_into(k, asked);
        let (kills, rolls) = self.fall_bars();
        if into >= kills {
            Landing::Dies(into)
        } else if into >= rolls {
            Landing::Roll(kept.with_y(0.0), into)
        } else {
            Landing::Feet
        }
    }

    /// Player `k` landed hard enough to die (D-175): dead where they met the ground, under "other".
    pub(crate) fn fall_dies(&mut self, k: usize, into: f32) {
        println!(
            "play: player {} hit the ground at {:.1} m/s and died",
            self.players[k].id, into
        );
        if let Err(e) = self.kill(k, stats::Cause::Other) {
            eprintln!("play: a fall: {e}");
        }
    }

    /// Player `k` landed hard enough to fall and roll (D-175): thrown down as a bail throws you
    /// (D-171), a body of their own (the seat body's size, 75 kg) where they stand, going on across
    /// the ground as they went (`across`) and tumbling with it (or folding forward, straight down),
    /// drawn curled for everyone; on their feet again when it comes to rest (`check_thrown`).
    pub(crate) fn fall_rolls(&mut self, k: usize, across: Vec3, into: f32) {
        let Some(cid) = self.players[k].character else {
            return;
        };
        let Ok(c) = self.world.character(cid) else {
            return;
        };
        let feet = Vec3::from(c.position());
        let yaw = self.players[k].input.yaw;
        let facing = Quat::from_rotation_y(yaw + std::f32::consts::PI);
        let fwd = Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
        let half = Vec3::from(DRIVER_HALF);
        let at = feet + Vec3::Y * (half.y + 0.02);
        let spin = if across.length() > 1.0 {
            Vec3::Y.cross(across) * (TUMBLE / half.y)
        } else {
            Vec3::Y.cross(fwd) * FOLD
        };
        let Ok(shape) = Shape::new_box(half.into()) else {
            return;
        };
        let Ok(body) = self.world.create_body(
            &shape,
            &BodySettings::new_dynamic()
                .position(v3(at))
                .rotation(facing.into())
                .linear_velocity(across.into())
                .angular_velocity(spin.into())
                .mass(DRIVER_MASS)
                .friction(0.6)
                .allow_sleeping(false)
                .motion_quality(MotionQuality::LinearCast),
        ) else {
            return;
        };
        let _ = self.world.remove_character(cid);
        let id = self.players[k].id;
        let obj = self.add_obj(
            Some(body),
            None,
            vec![Vis {
                kind: "box",
                dims: DRIVER_HALF,
                at: Vec3::ZERO,
                rot: Quat::IDENTITY,
                // (not drawn: the camera rides it, your body is drawn on it)
                colour: json!({"p": 11 + (id % 6) as u8, "hidden": true}),
            }],
        );
        self.objs[obj].mat = "flesh";
        println!(
            "play: player {id} hit the ground at {:.1} m/s and rolled, {:.1} m/s across it",
            into,
            across.length()
        );
        self.event("thrown", at, json!({}));
        let p = &mut self.players[k];
        p.character = None;
        p.held = None;
        p.grip = None;
        p.line = None;
        p.eye = Some(obj);
        p.thrown_from = None;
        p.bailed = true;
        p.flying = false;
        p.mode = Mode::Thrown {
            obj,
            body,
            still: 0.0,
            t: 0.0,
        };
    }

    /// Each tick after the step (D-175): a thrown player's body (a roll, a bail, a crash's) that came
    /// down this hard into the ground dies as a fall does: it was going down at `KILLS_FROM`'s
    /// landing speed at the world's gravity or more within the last `STOP_TICKS` and has stopped
    /// (lost most of it) now.
    pub(crate) fn thrown_landings(&mut self) {
        // (a body falls at the world's gravity, not the players' own: from 10 m it lands at 14.0
        // m/s, so its bar is the same height's at that gravity)
        let kills = landing_speed(GRAVITY, KILLS_FROM) * BAR_SHARE;
        // (the world's `fall_damage` off, triage, D-214: no thrown body dies of its landing)
        if !self.settings.on(settings::K::FallDamage) {
            for p in &mut self.players {
                p.fell.clear();
            }
            return;
        }
        let mut dead = Vec::new();
        for k in 0..self.players.len() {
            let Mode::Thrown { body, .. } = self.players[k].mode else {
                self.players[k].fell.clear();
                continue;
            };
            let vy = self
                .world
                .body(body)
                .map_or(0.0, |b| Vec3::from(b.linear_velocity()).y);
            let fell = &mut self.players[k].fell;
            let was = fell.iter().copied().fold(0.0, f32::min);
            fell.push_back(vy);
            if fell.len() > STOP_TICKS {
                fell.pop_front();
            }
            if was <= -kills && vy - was >= 0.8 * kills {
                fell.clear();
                dead.push((k, -was));
            }
        }
        for (k, into) in dead {
            println!(
                "play: player {}'s thrown body hit the ground at {into:.1} m/s",
                self.players[k].id
            );
            self.kill_aboard(k, stats::Cause::Other);
        }
    }
}

/// The falls' pictures' scene (`fall_demo`): its player and pillar, and when it began.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct FallDemo {
    id: u32,
    from: u64,
    way: Vec3,
    first_in: Option<u64>,
    made: bool,
}

impl Game {
    /// For pictures (D-175), `PLAY_FALL_DEMO=secs,height`: `secs` s after the first player is in (the
    /// page that films it), a pillar 2 m square and `height` m tall on the race track's straight, a
    /// player of the server's own ("fall") on top, who runs off its edge along the straight 1 s on.
    /// Says where.
    pub(crate) fn fall_demo(&mut self) {
        static ASKED: std::sync::OnceLock<Option<(f32, f32)>> = std::sync::OnceLock::new();
        let Some((secs, height)) = *ASKED.get_or_init(|| {
            let v = std::env::var("PLAY_FALL_DEMO").ok()?;
            let f: Vec<f32> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
            Some((*f.first()?, *f.get(1)?))
        }) else {
            return;
        };
        if self.players.is_empty() {
            return;
        }
        let first = *self.fall_demo.first_in.get_or_insert(self.tick);
        if !self.fall_demo.made {
            if ((self.tick - first) as f32) < secs / DT {
                return;
            }
            self.fall_demo.made = true;
            let Some(tr) = self.city.track.as_ref() else {
                println!("play: the fall demo found no place");
                return;
            };
            let mid = (tr.line[0] + tr.line[1]) / 2.0;
            let way = tr.forward.with_y(0.0).normalize_or_zero();
            let at = mid - way * 60.0;
            let floor = self.floor_at(at.x, at.z, 3.0);
            let Ok(shape) = Shape::new_box(oxijolt::Vec3::new(1.0, height / 2.0, 1.0)) else {
                return;
            };
            let Ok(pillar) = self.world.create_body(
                &shape,
                &BodySettings::new_static()
                    .position(v3(at.with_y(floor + height / 2.0)))
                    .friction(0.8),
            ) else {
                return;
            };
            self.add_obj(
                Some(pillar),
                None,
                vec![Vis {
                    kind: "box",
                    dims: [1.0, height / 2.0, 1.0],
                    at: Vec3::ZERO,
                    rot: Quat::IDENTITY,
                    colour: json!({"s": "concrete"}),
                }],
            );
            let (tx, rx) = mpsc::channel();
            drop(rx);
            let id = self.join(tx);
            self.set_name(id, "fall", None);
            if let Some(k) = self.players.iter().position(|p| p.id == id)
                && let Some(c) = self.players[k].character
                && let Ok(mut ch) = self.world.character_mut(c)
            {
                let _ = ch.set_position(v3((at - way * 0.6).with_y(floor + height + 0.05)));
                self.players[k].input.yaw = (-way.x).atan2(-way.z);
            }
            self.fall_demo.id = id;
            self.fall_demo.from = self.tick;
            self.fall_demo.way = way;
            println!(
                "play: fall demo: player {id} on a pillar {height} m tall at ({:.2}, {:.2}, {:.2}) running along ({:.3}, {:.3})",
                at.x,
                floor + height,
                at.z,
                way.x,
                way.z
            );
            return;
        }
        let d = self.fall_demo;
        let Some(k) = self.players.iter().position(|p| p.id == d.id) else {
            return;
        };
        let t = (self.tick - d.from) as f32 * DT;
        let p = &mut self.players[k];
        p.input.yaw = (-d.way.x).atan2(-d.way.z);
        p.input.f = if (1.0..2.2).contains(&t) { 1.0 } else { 0.0 };
        p.input.run = true;
    }
}
