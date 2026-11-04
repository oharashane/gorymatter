//! The gravity wand and the sword on the beam cars (D-43). A beam car is not Jolt's (D-39), so
//! Jolt's rays never meet it: the wand and the blade look for it along their lines themselves
//! (`BeamBody::ray`). The wand holds it by the rules it holds a Jolt car by (its mass under
//! `BEAM_MOST`, its pull at most `BEAM_FORCE`, the same servo and fling), its pull spread over
//! the points round where it caught; the blade cuts into the beams its sweep passes through.

use glam::Vec3;
use serde_json::json;

use crate::beamcar::BeamCar;
use crate::settings::K;
use crate::{
    BEAM_FASTEST, BEAM_GAIN, BEAM_MOST, BEAM_NEAR, BEAM_REEL, BEAM_SNAG, BEAM_SPIN_KEEP,
    BLADE_CUTS, BLADE_KNOCK, DT, FLING_MOST, GRAVITY, GRIP_REACH, Game, HIT_AGAIN, STRIKE_AGAIN,
};

/// The nearest beam car a ray from `from` along `d` meets: which, how far along it (m), and
/// where.
pub(crate) fn nearest_beam(beams: &[BeamCar], from: Vec3, d: Vec3) -> Option<(usize, f32, Vec3)> {
    let len = d.length();
    beams
        .iter()
        .enumerate()
        .filter_map(|(c, car)| car.body.ray(from, d).map(|(s, at)| (c, s * len, at)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

impl Game {
    /// The gravity wand takes beam car `car`, caught at `at`, `dist` m away: if it is no heavier
    /// than a Jolt car it would take, held there by its points round `at`.
    pub(crate) fn grab_beam(&mut self, k: usize, car: usize, at: Vec3, dist: f32) {
        let body = &self.beams[car].body;
        if body.mass() > BEAM_MOST {
            return;
        }
        let Some(grip) = body.grip(at, GRIP_REACH) else {
            return;
        };
        self.players[k].grip = Some((car, grip));
        self.players[k].hold = dist.clamp(BEAM_NEAR, self.settings.get(K::BeamReach));
    }

    /// The wand's hold on a beam car, as on a Jolt car: the point it caught pulled toward the
    /// hold point (reeled by the wheel) with its whole mass, at most `BEAM_FORCE` N, through
    /// the coming tick's substeps; its spin calmed as a rigid car's is; let go when it snags.
    pub(crate) fn hold_beam(&mut self, k: usize, eye: Vec3, look: Vec3) {
        let Some((car, grip)) = self.players[k].grip.clone() else {
            return;
        };
        let Some(c) = self.beams.get(car) else {
            self.players[k].grip = None;
            return;
        };
        let reel = std::mem::take(&mut self.players[k].input.reel);
        let reach = self.settings.get(K::BeamReach);
        let hold = (self.players[k].hold + reel * BEAM_REEL).clamp(BEAM_NEAR, reach);
        self.players[k].hold = hold;
        let target = eye + look * hold;
        let (mass, centre) = (c.body.mass(), c.body.centre());
        let force = self.settings.beam_force();
        if centre.distance(target) > BEAM_SNAG + hold {
            self.players[k].grip = None;
            return;
        }
        let (point, vel) = c.body.grip_at(&grip);
        let want = ((target - point) * BEAM_GAIN).clamp_length_max(BEAM_FASTEST);
        let impulse =
            ((want - vel) * mass + Vec3::Y * GRAVITY * mass * DT).clamp_length_max(force * DT);
        let body = &mut self.beams[car].body;
        body.pull(&grip, impulse / DT);
        body.calm_spin(1.0 - BEAM_SPIN_KEEP);
    }

    /// The wand flings beam car `car` along `look`, charged as it flings a Jolt car: an
    /// impulse on its whole mass.
    pub(crate) fn fling_beam(&mut self, car: usize, look: Vec3, charge: f32) {
        let Some(c) = self.beams.get_mut(car) else {
            return;
        };
        let charge = if charge.is_finite() {
            charge.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let k = 0.6 + 1.4 * charge;
        let (vel, mass) = (c.body.mean_velocity(), c.body.mass());
        let fling = self.settings.get(K::Fling);
        let impulse = ((look * fling * k - vel) * mass).clamp_length_max(FLING_MOST * k);
        c.body.push_all(impulse);
        let at = c.body.centre();
        self.event("throw", at, json!({"hard": true, "beam": true}));
    }

    /// The blade swept through `sheet` (triangles) this tick, its points each from and to as
    /// in `sweeps`, its tip going `along`: every beam of a beam car it passed through cut into
    /// (`BLADE_CUTS`), each at most once in `STRIKE_AGAIN` ticks. Beams cut through tear as a
    /// panel torn off does, heard at most once in `HIT_AGAIN` ticks (a wave cuts for several
    /// ticks running). Only cut into, or only touched (a sweep meeting its faces, as the
    /// blade's rays meet a Jolt car's), the car is struck and knocked as a rigid car's chassis
    /// is, at most once in `STRIKE_AGAIN` ticks and not just after a tear.
    pub(crate) fn slash_beams(
        &mut self,
        k: usize,
        sheet: &[[Vec3; 3]],
        sweeps: &[(Vec3, Vec3)],
        along: Vec3,
        by: u32,
    ) {
        let tick = self.tick;
        self.players[k]
            .nicked
            .retain(|&(_, _, t)| tick < t + STRIKE_AGAIN);
        self.players[k]
            .heard
            .retain(|&(_, t, _)| tick < t + STRIKE_AGAIN);
        for car in 0..self.beams.len() {
            // (not the car you ride in, D-82)
            if self.own_beam(k) == Some(car) {
                continue;
            }
            let nicked = &self.players[k].nicked;
            let crossed: Vec<usize> = self.beams[car]
                .body
                .crossing(sheet)
                .into_iter()
                .filter(|&b| !nicked.iter().any(|&(c, n, _)| c == car && n == b))
                .collect();
            let touched = sweeps
                .iter()
                .find_map(|&(a, b)| self.beams[car].body.ray(a, b - a).map(|h| h.1));
            if crossed.is_empty() && touched.is_none() {
                continue;
            }
            let body = &mut self.beams[car].body;
            let at = if crossed.is_empty() {
                touched.unwrap_or_default()
            } else {
                crossed.iter().map(|&b| body.beam_middle(b)).sum::<Vec3>() / crossed.len() as f32
            };
            let mut cut = 0;
            for &b in &crossed {
                if body.nick(b, BLADE_CUTS) {
                    cut += 1;
                }
                self.players[k].nicked.push((car, b, tick));
            }
            let heard = &self.players[k].heard;
            let torn = heard
                .iter()
                .any(|&(c, t, tear)| c == car && tear && tick < t + HIT_AGAIN);
            let sounded = heard.iter().any(|&(c, _, _)| c == car);
            if cut > 0 && !torn {
                self.players[k].heard.push((car, tick, true));
                println!(
                    "play: the sword cut {cut} beams of a {} (car {car}), {} into",
                    self.beams[car].model,
                    crossed.len() - cut
                );
                self.event(
                    "tear",
                    at,
                    json!({"panel": "beams", "beams": cut, "sword": true, "by": by}),
                );
            } else if cut == 0 && !sounded {
                self.players[k].heard.push((car, tick, false));
                self.event("strike", at, json!({"by": by}));
                let body = &mut self.beams[car].body;
                let mass = body.mass();
                body.push_all((along * mass * 8.0).clamp_length_max(BLADE_KNOCK));
            }
        }
    }
}
