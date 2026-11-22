//! A spider moving its body by its legs with its feet held where they stand (D-187; the owner,
//! 2026-11-15: "it should break the glass with its legs and actually reach its pinchers into the car
//! to get the player, i just want to make sure we're keep aiming for that kind of realistic
//! physicality, not just the typical programmatic shortcuts done with video games").
//!
//! The walk (`lab::spider_gait`) moves the body by stepping; a poise moves it by its legs alone:
//! each foot is held at a point of what it stands on (stuck there by `spider::stick_feet`, D-182) or
//! swung along a path to a new one, and every tick each leg's three hinges are aimed (`foot_angles`)
//! to put its foot there with the body where it means to be next: a body pose eased toward a goal no
//! faster than `Poise::speed`. Nothing moves the body but the legs' motors pushing on what the feet
//! hold (AGENTS rule 1: a controller that picks joint targets is physics); where a leg cannot reach,
//! its hinges stop at their travel and the body goes no further. A leg may also be told to pull its
//! foot toward a point of its own frame while the foot stays stuck where it is (`Poise::pull`): its
//! motors then pull on what it holds as hard as they are (a roof's edge, `rage`'s rip).
//!
//! The poise itself is `lab::spider_climb`'s (D-187's addition), shared with the climb's training
//! environment as `lab::spider::drive` is; these are the game's handles on it for spider `i`.
//!
//! Moves that use it: reaching the head in through an opening at whoever sits in a car (`rage`),
//! the roof pulled off on purpose (`rip`), and getting from the floor onto a wall (`wall`).

use super::*;
use lab::spider_climb as sc;

#[cfg(test)]
pub(crate) use lab::spider_climb::Foot;
pub(crate) use lab::spider_climb::{Poise, Restep, jaws};

impl Game {
    /// A point `at` of body `on` (the world's when none) in the world now.
    pub(crate) fn point_of(&self, on: Option<BodyId>, at: Vec3) -> Vec3 {
        sc::point_of(&self.world, on, at)
    }

    /// What `p` stands on within `below` m under it (a ray down), as a hold: a moving body and the
    /// point in its frame, or the world's statics and the point; none when nothing is there. The
    /// spider's own bodies are passed over.
    pub(crate) fn hold_under(
        &self,
        i: usize,
        p: Vec3,
        below: f32,
    ) -> Option<(Option<BodyId>, Vec3)> {
        sc::hold_under(&self.world, &self.spiders[i].spider, p, below)
    }

    /// A hold at world point `at` of `body`: in its frame if it moves, else the world's.
    pub(crate) fn hold_on(&self, body: BodyId, at: Vec3) -> (Option<BodyId>, Vec3) {
        sc::hold_on(&self.world, body, at)
    }

    /// Spider `i` poised where it stands: each foot stuck now held where it is stuck, each other foot
    /// swung down onto what is under it (or held where it is, over nothing within 1.5 m), the body
    /// aiming at its pose now. Its feet stick from now (`climb.held`).
    pub(crate) fn poise_begin(&mut self, i: usize) {
        let p = sc::poise_begin(&self.world, &self.spiders[i].spider, &self.spiders[i].climb);
        let s = &mut self.spiders[i];
        s.climb.held = Some(true);
        s.poise = Some(p);
    }

    /// Spider `i` no longer poised: its walk takes its legs again from the angles the poise last
    /// set, eased over `spider::UNPOISE` s; its feet stick as its brain says.
    pub(crate) fn poise_end(&mut self, i: usize) {
        let s = &mut self.spiders[i];
        if let Some(p) = s.poise.take() {
            s.unpoise = Some((p.q, 1.0));
        }
        s.climb.held = None;
    }

    /// Spider `i`'s leg `leg` swung to point `to` of `on` (the world's when none), lifted `lift` m
    /// on the way, over `dur` s; it is held there once it lands.
    pub(crate) fn poise_step(
        &mut self,
        i: usize,
        leg: usize,
        on: Option<BodyId>,
        to: Vec3,
        lift: f32,
        dur: f32,
    ) {
        let s = &mut self.spiders[i];
        if let Some(p) = s.poise.as_mut() {
            sc::poise_step(&self.world, &s.spider, p, leg, on, to, lift, dur);
        }
    }

    /// Where spider `i`'s leg `leg` would stand with its body at `at` turned `rot`: its build's rest
    /// foot there, its reach drawn in to `out`, brought down onto what is under it (`hold_under`); on
    /// the world's statics only, drawn in further (to half its reach at most) while something that
    /// moves (a car) is over that place, so the leg is not set down on it or under it.
    pub(crate) fn stance_under(
        &self,
        i: usize,
        leg: usize,
        at: Vec3,
        rot: Quat,
        out: f32,
    ) -> Option<(Option<BodyId>, Vec3)> {
        sc::stance_under(&self.world, &self.spiders[i].spider, leg, at, rot, out)
    }

    /// One tick of spider `i` poised: its body's aim eased toward its goal, each swinging foot along
    /// its path (held once it lands), and every hinge aimed to put each foot where it is held, swung
    /// or pulled with the body where it aims (`foot_angles`).
    pub(crate) fn poise_tick(&mut self, i: usize) {
        let s = &mut self.spiders[i];
        let Some(p) = s.poise.as_mut() else {
            return;
        };
        let q = sc::poise_tick(&self.world, &s.spider, p);
        s.spider.set_angles(&mut self.world, &q);
    }

    /// Spider `i`'s leg `leg` raised off what it stands on to `to` in its own frame, over `dur` s,
    /// from where its foot is now, drawn in level toward its hip by `draw` of the way first; it
    /// sticks to nothing while raised.
    pub(crate) fn poise_raise(&mut self, i: usize, leg: usize, to: Vec3, dur: f32, draw: f32) {
        let s = &mut self.spiders[i];
        if let Some(p) = s.poise.as_mut() {
            sc::poise_raise(&self.world, &s.spider, p, leg, to, dur, draw);
        }
    }

    /// Spider `i`'s leg `leg`'s foot now in the frame of the body it aims at (for a pull to start
    /// from where the foot is).
    pub(crate) fn foot_local(&self, i: usize, leg: usize) -> Vec3 {
        let s = &self.spiders[i];
        sc::foot_local(&self.world, &s.spider, s.poise.as_ref(), leg)
    }
}
