//! A spider gets from the floor onto a wall, and from a wall onto a ceiling (D-187; the owner,
//! 2026-11-15: "i can imagine spider going from floor to wall would be tricky, i guess learning could
//! work, or scripted programming").
//!
//! D-182's climbing walk holds the spider on a wall it is already on; walking at a wall's foot with
//! its feet stuck it reared up once and fell back. This is a scripted physical controller in its
//! place, on the poise (`poise`: its feet held where they stick, its body moved by its legs' motors
//! alone, nothing put anywhere), `lab::spider_climb`'s mount (D-187's addition: shared with the
//! climb's training environment, where it is the reference a learned correction is trained on):
//!
//! - **Front feet up**: at the wall's foot (its middle within `FOOT_FROM` m of the face) its front
//!   pair are swung up onto the face over what it stands on, to either side, and stick there.
//! - **Pitch up**: its body's aim turns up toward the face, about its own across, half way and then
//!   to lying on the face (its back the face's way out, its front the way up), and rises up the face
//!   (its abdomen clear of what it stood on); its legs' torques do it against its weight, its front
//!   feet holding on and its back feet pushing.
//! - **Back feet follow**: as it goes every other foot farther than it would stand under its aim
//!   is stepped there, one at a time.
//! - **On**: lying on the face, five feet or more stuck to it: its climbing walk takes over
//!   (D-182). Not on within `WALL_MOST` s, it lets go.
//!
//! A wall to a ceiling is the same with the face it climbs as its floor and the ceiling as its wall.

use super::*;
use lab::spider_climb as sc;

pub(crate) use lab::spider_climb::{FOOT_FROM, Mount, WALL_MOST};

impl Game {
    /// The face ahead of spider `i` (within `reach` m along its front, steeper than 0.7 against what
    /// it stands on): a point of it and its way out.
    pub(crate) fn face_ahead(&self, i: usize, reach: f32) -> Option<(Vec3, Vec3)> {
        let s = &self.spiders[i];
        sc::face_ahead(&self.world, &s.spider, &s.climb, reach)
    }

    /// Spider `i` begins to get onto the face at `face` (its way out `n`) from what it stands on: poised,
    /// its front pair swung up onto the face.
    pub(crate) fn mount_begin(&mut self, i: usize, face: Vec3, n: Vec3) {
        let tick = self.tick;
        let s = &mut self.spiders[i];
        let (m, p) = sc::mount_begin(&self.world, &s.spider, &s.climb, face, n, tick);
        s.climb.held = Some(true);
        s.poise = Some(p);
        s.mount = Some(m);
    }

    /// One tick of spider `i` getting onto a face (D-187): its phase's aim, its feet following, and
    /// whether it is on (then its climbing walk takes over) or has given up.
    pub(crate) fn mount_tick(&mut self, i: usize) {
        let tick = self.tick;
        let s = &mut self.spiders[i];
        let (Some(m), Some(p)) = (s.mount.as_mut(), s.poise.as_mut()) else {
            return;
        };
        let n = m.n;
        match sc::mount_tick(&self.world, &s.spider, &s.climb, m, p, tick) {
            sc::Mounted::Going => {}
            sc::Mounted::On { secs, up } => {
                // on: its climbing walk from here, the face kept as the way it wants
                s.climb.seen = Some((n, tick));
                s.mount = None;
                self.poise_end(i);
                let s = &mut self.spiders[i];
                s.climb.held = Some(true);
                s.mounted += 1;
                println!("play: a spider got onto a wall in {secs:.1} s, its middle {up:.2} m up");
            }
            sc::Mounted::GaveUp => {
                println!("play: a spider could not get onto a wall in {WALL_MOST:.0} s");
                s.mount = None;
                s.mount_failed += 1;
                self.poise_end(i);
            }
        }
    }
}
