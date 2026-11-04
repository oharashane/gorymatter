//! The sword's swing leads (D-78; the owner, 2026-11-04: "i also think sword swing should swing
//! more, like if you move the mouse in infinity symbol it will swing the sword to the side like
//! jedi from star wars ... swinging should be more exaggerated and pronounced, not
//! delayed/trailing").
//!
//! The blade's guard is as before: out of the hand, low and to the right, toward the spot `aim`
//! m ahead on your line of sight. Turning, the whole of it, hand and blade, swings about a pivot
//! under your eye (`PIVOT`) toward where your view is turning, by `GAIN` s times how fast it
//! turns (rad/s), eased toward `MOST_YAW` and `MOST_PITCH` (a `tanh`, so it never stops dead);
//! stop, and it is back at the guard as soon as the turn's speed has gone (`EASE`). The page
//! works the swing out each frame from your mouse and draws your blade from it at once; it sends
//! the two angles with each input (`sway`), and the server puts the blade where they say, the
//! same `pose`, so what it cuts is where you saw it.

use super::*;

/// How much it swings for how fast you turn: radians off the guard per radian a second. (The
/// page works the swing out; these are its numbers, held equal to its `LEAD` by a test.)
#[cfg(test)]
pub(crate) const GAIN: f32 = 0.55;
/// The most it swings off the guard, to the side and up or down (rad): 115 and 57 degrees.
pub(crate) const MOST_YAW: f32 = 2.0;
pub(crate) const MOST_PITCH: f32 = 1.0;
/// The turn's speed is eased over this long (s), against the mouse's jitter.
#[cfg(test)]
pub(crate) const EASE: f32 = 0.05;
/// What it swings about, and the hand at the guard, in the view's frame (x right, y up, -z
/// ahead; m from the eye).
pub(crate) const PIVOT: Vec3 = Vec3::new(0.0, -0.35, 0.0);
pub(crate) const HAND: Vec3 = Vec3::new(0.25, -0.25, -0.3);

/// How far it swings for a turn at `rate` rad/s (the same sign: turning left, it swings left).
#[cfg(test)]
pub(crate) fn lead(rate: f32, most: f32) -> f32 {
    most * (GAIN * rate / most).tanh()
}

/// The swing the page works out from the look, frame by frame (here for the tests: the page's
/// `swingUpdate` is the same).
#[cfg(test)]
#[derive(Default)]
pub(crate) struct Lead {
    last: Option<(f32, f32)>,
    rate: (f32, f32),
}

#[cfg(test)]
impl Lead {
    /// The look now, `dt` s after the last: the swing (yaw and pitch off the guard, rad).
    pub(crate) fn step(&mut self, yaw: f32, pitch: f32, dt: f32) -> [f32; 2] {
        if let Some((y, p)) = self.last {
            let k = 1.0 - (-dt / EASE).exp();
            let dt = dt.max(1e-3);
            self.rate.0 += ((yaw - y) / dt - self.rate.0) * k;
            self.rate.1 += ((pitch - p) / dt - self.rate.1) * k;
        }
        self.last = Some((yaw, pitch));
        [lead(self.rate.0, MOST_YAW), lead(self.rate.1, MOST_PITCH)]
    }
}

/// The swing's turn: up or down by `sway[1]` about the view's x, then to the side by `sway[0]`
/// about its y (positive: left, and up).
fn turn(sway: [f32; 2]) -> Quat {
    Quat::from_rotation_y(sway[0]) * Quat::from_rotation_x(sway[1])
}

/// The hand and the blade's way, in the view's frame, swung by `sway` from the guard pointing
/// at the spot `aim` m ahead.
pub(crate) fn pose(sway: [f32; 2], aim: f32) -> (Vec3, Vec3) {
    let guard = (Vec3::new(0.0, 0.0, -aim) - HAND).normalize();
    let q = turn(sway);
    (PIVOT + q * (HAND - PIVOT), q * guard)
}

/// A vector in the view's frame, in the world's, for one looking along `look`.
pub(crate) fn to_world(v: Vec3, look: Vec3) -> Vec3 {
    let right = look.cross(Vec3::Y).normalize_or_zero();
    let up = right.cross(look);
    right * v.x + up * v.y - look * v.z
}

/// The swing as the server takes it from the page: each angle within its most (a number that is
/// not one, none).
pub(crate) fn clamped(sway: [f32; 2]) -> [f32; 2] {
    let c = |v: f32, most: f32| {
        if v.is_finite() {
            v.clamp(-most, most)
        } else {
            0.0
        }
    };
    [c(sway[0], MOST_YAW), c(sway[1], MOST_PITCH)]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The look turned at `rate` rad/s to the side (and `prate` up) for `secs`, then held for
    /// as long: the swing each 1/60 s.
    fn turned(rate: f32, prate: f32, secs: f32) -> Vec<[f32; 2]> {
        let mut l = Lead::default();
        let (mut yaw, mut pitch) = (0.0, 0.0);
        let n = (secs / DT).round() as usize;
        (0..2 * n)
            .map(|i| {
                if i < n {
                    yaw += rate * DT;
                    pitch += prate * DT;
                }
                l.step(yaw, pitch, DT)
            })
            .collect()
    }

    /// D-78: turning, the blade swings ahead of the turn, more the faster; let be, it is back
    /// at the guard within a fifth of a second.
    #[test]
    fn the_swing_leads_the_turn() {
        for rate in [-3.0f32, -1.0, 1.0, 3.0] {
            let s = turned(rate, 0.0, 0.5);
            let (turning, held) = (s[29][0], s[29 + 12][0]);
            println!(
                "SWING turning {rate} rad/s: {:.0} degrees off the guard after 0.5 s; 0.2 s after it stopped {:.1}",
                turning.to_degrees(),
                held.to_degrees()
            );
            assert!(turning.signum() == rate.signum() && turning.abs() > 0.4 * rate.abs());
            assert!(held.abs() < 0.05);
        }
        // the hand and blade at the guard, unswung: as the server held them before
        let (hand, dir) = pose([0.0, 0.0], 1.0);
        assert!((hand - HAND).length() < 1e-6);
        assert!((dir - (Vec3::new(0.0, 0.0, -1.0) - HAND).normalize()).length() < 1e-6);
        // swung a quarter turn to the left, the blade points to the left
        let (hand, dir) = pose([std::f32::consts::FRAC_PI_2, 0.0], 1.0);
        println!("SWING a quarter turn left: the hand at {hand:.2}, the blade along {dir:.2}");
        assert!(dir.x < -0.8 && hand.x < 0.0);
    }

    /// D-78: however fast the turn, the swing stays within its most, to the side and up.
    #[test]
    fn the_swing_is_clamped() {
        for (rate, prate) in [(10.0f32, 0.0f32), (40.0, 0.0), (-40.0, -40.0), (1e6, 1e6)] {
            let s = turned(rate, prate, 0.3);
            let most = s.iter().fold([0.0f32; 2], |m, v| {
                [m[0].max(v[0].abs()), m[1].max(v[1].abs())]
            });
            println!(
                "SWING turning {rate} and {prate} rad/s: at most {:.1} and {:.1} degrees",
                most[0].to_degrees(),
                most[1].to_degrees()
            );
            assert!(most[0] <= MOST_YAW && most[1] <= MOST_PITCH);
        }
        assert_eq!(clamped([9.0, -9.0]), [MOST_YAW, -MOST_PITCH]);
        assert_eq!(clamped([f32::NAN, 0.5]), [0.0, 0.5]);
    }

    /// The page's swing has these numbers, and swings about the same pivot from the same hand.
    #[test]
    fn the_pages_swing_is_this_one() {
        let page = std::fs::read_to_string(repo_root().join("crates/play/web/index.html"))
            .expect("the page");
        let lead = format!(
            "const LEAD = {{ gain: {GAIN}, mostY: {MOST_YAW:.1}, mostP: {MOST_PITCH:.1}, ease: {EASE} }};"
        );
        assert!(page.contains(&lead), "the page's {lead}");
        assert!(page.contains("SWING_PIVOT = new T.Vector3(0, -0.35, 0)"));
        assert!(page.contains("WAND_LIT_P = new T.Vector3(0.25, -0.25, -0.3)"));
        assert_eq!(
            (PIVOT, HAND),
            (Vec3::new(0.0, -0.35, 0.0), Vec3::new(0.25, -0.25, -0.3))
        );
    }

    /// One player at (0, 200) with the sword lit (and `others` more, on foot at the spawn).
    fn lit_sword(others: usize) -> Game {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        for _ in 0..=others {
            let (tx, rx) = mpsc::channel();
            std::mem::forget(rx);
            g.join(tx);
        }
        g.players[0].slot = 2;
        g.players[0].wand = Some(Tool::Sword);
        crate::guns::tests::put(&mut g, Vec3::new(0.0, 0.0, 200.0));
        g.players[0].input.grab = true;
        for _ in 0..30 {
            g.step();
        }
        g
    }

    /// The look in a figure-eight at `f` Hz (yaw 0.6 sin 2 pi f t, pitch 0.25 sin 4 pi f t,
    /// about `yaw0`) for `cycles`, the page's swing worked out each 1/60 s and sent with the
    /// look every other tick, as the page sends its input; each tick's blade tip on the server,
    /// the most the swing went off the guard, and the events.
    fn eight(g: &mut Game, f: f32, cycles: f32, yaw0: f32) -> (Vec<Vec3>, [f32; 2], Vec<Value>) {
        let mut lead = Lead::default();
        let (mut tips, mut most, mut events) = (Vec::new(), [0.0f32; 2], Vec::new());
        let tau = std::f32::consts::TAU;
        for t in 0..(cycles / f / DT) as usize {
            let s = t as f32 * DT;
            let (yaw, pitch) = (
                yaw0 + 0.6 * (tau * f * s).sin(),
                0.25 * (2.0 * tau * f * s).sin(),
            );
            let sway = lead.step(yaw, pitch, DT);
            most = [most[0].max(sway[0].abs()), most[1].max(sway[1].abs())];
            if t % 2 == 0 {
                let i = &mut g.players[0].input;
                i.yaw = yaw;
                i.pitch = pitch;
                i.sway = sway;
            }
            g.events.clear();
            g.step();
            events.extend(g.events.iter().cloned());
            if let Some(b) = &g.players[0].blade {
                tips.push(*b.last().expect("a tip"));
            }
        }
        (tips, most, events)
    }

    /// D-78: what the new swing does to the blade's tip on the server, for figure-eights of the
    /// look slow, medium and fast: how far it swings off the guard, and the tip's speed (over
    /// two ticks, as the input comes).
    #[test]
    fn figure_eights_measured() {
        let mut g = lit_sword(0);
        for (name, f) in [("slow", 0.3f32), ("medium", 0.7), ("fast", 1.2)] {
            let (tips, most, _) = eight(&mut g, f, 3.0, 0.0);
            let mut v: Vec<f32> = tips
                .windows(3)
                .map(|w| w[0].distance(w[2]) / (2.0 * DT))
                .collect();
            v.sort_by(f32::total_cmp);
            println!(
                "SWING {name} figure-eight ({f} Hz): swung at most {:.0} degrees to the side and {:.0} up or down; the tip at {:.1} m/s (median), {:.1} (90th), {:.1} (most)",
                most[0].to_degrees(),
                most[1].to_degrees(),
                v[v.len() / 2],
                v[v.len() * 9 / 10],
                v[v.len() - 1]
            );
            assert!(most[0] <= MOST_YAW && most[1] <= MOST_PITCH && v.len() > 100);
        }
    }

    /// D-78 with D-83: a figure-eight about another player 1.5 m before you still strokes them
    /// with the server's blade, at the speed it moves through them.
    #[test]
    fn a_figure_eight_strokes_a_player() {
        let mut g = lit_sword(1);
        let cid = g.players[1].character.expect("on foot");
        let y = g.floor_at(0.0, 198.5, 2.5) + 0.05;
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(RVec3::new(0.0, y, 198.5))
            .unwrap();
        g.events.clear();
        for _ in 0..10 {
            g.step();
        }
        // (the lit blade standing in them as they are set down strikes them too, D-84)
        let early: Vec<Value> = g.events.clone();
        let (_, _, events) = eight(&mut g, 0.7, 2.0, 0.0);
        let strokes: Vec<f64> = early
            .iter()
            .chain(&events)
            .filter(|e| e["k"] == "blade_hit")
            .filter_map(|e| e["v"].as_f64())
            .collect();
        println!(
            "SWING a medium figure-eight about a player 1.5 m off: strokes at {strokes:.1?} m/s; they are {}",
            if matches!(g.players[1].mode, Mode::Dead { .. }) {
                "dead"
            } else {
                "alive"
            }
        );
        assert!(!strokes.is_empty());
    }
}
