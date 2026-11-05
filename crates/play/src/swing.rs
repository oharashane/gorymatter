//! The sword's swing follows the mouse's path (D-90; the owner, 2026-11-04: "the light saber is
//! too chaotic, i like the faster exagerated movement, but not the randomness, it should still
//! follow the mouse path, i should be able to make circles with my mouse and have it swing in
//! circles (like spinning it above your head like a helicopter)"). Before, it led the turn
//! (D-78): it swung by how fast the look turned, a rate taken frame by frame from a hand on a
//! mouse, which wavers, so the blade jumped about; and what a figure-eight's rate draws is a U.
//!
//! The blade's guard is as before: out of the hand, low and to the right, toward the spot `aim`
//! m ahead on your line of sight. The page keeps the path your mouse draws (its counts in the
//! look's radians, on past where the look stops at straight up or down) and a centre that
//! follows it: slowly (`SLOW` s) while the mouse moves faster than `MOVING` rad/s, quickly
//! (`FAST`) once it is slower than `STILL`, and never more than `MOST / GAIN` behind. The swing
//! is `GAIN` times the path's way off that centre, as an angle and a way on the screen: hand and
//! blade together turn about a pivot under your eye (`PIVOT`) by it, toward where the path is
//! off its centre. A circle of the mouse is a circle of the blade about where you look, an eight
//! an eight; looking up, a big circle swings it round your head; let be, it is back at its guard
//! in about half a second. The page works it out each frame and draws your blade from it at
//! once; it sends the two numbers with each input (`sway`), and the server puts the blade where
//! they say, the same `pose`, so what it cuts is where you saw it.

use super::*;

/// How far the blade swings for the mouse's path off its centre (rad of swing per rad of path).
/// (The page works the swing out; these are its numbers, held equal to its `LEAD` by a test.)
#[cfg(test)]
pub(crate) const GAIN: f32 = 3.0;
/// How long the centre takes to follow the path (s) while the mouse moves, and once it rests.
#[cfg(test)]
pub(crate) const SLOW: f32 = 1.0;
#[cfg(test)]
pub(crate) const FAST: f32 = 0.12;
/// The mouse's pace along its path (rad/s) under which it rests, and over which it moves; the
/// pace is eased over `PACE` s.
#[cfg(test)]
pub(crate) const STILL: f32 = 0.5;
#[cfg(test)]
pub(crate) const MOVING: f32 = 1.5;
#[cfg(test)]
pub(crate) const PACE: f32 = 0.08;
/// The most it swings off the guard, any way (rad): 115 degrees.
pub(crate) const MOST: f32 = 2.0;
/// What it swings about, and the hand at the guard, in the view's frame (x right, y up, -z
/// ahead; m from the eye).
pub(crate) const PIVOT: Vec3 = Vec3::new(0.0, -0.35, 0.0);
pub(crate) const HAND: Vec3 = Vec3::new(0.25, -0.25, -0.3);

/// The swing the page works out from the mouse's path, frame by frame (here for the tests: the
/// page's `swingUpdate` is the same).
#[cfg(test)]
#[derive(Default)]
pub(crate) struct Follow {
    centre: Option<[f32; 2]>,
    last: [f32; 2],
    pace: f32,
}

#[cfg(test)]
impl Follow {
    /// The mouse's path now (to the left and up, rad), `dt` s after the last: the swing (to
    /// the left and up off the guard, rad).
    pub(crate) fn step(&mut self, m: [f32; 2], dt: f32) -> [f32; 2] {
        let mut c = match self.centre {
            Some(c) => c,
            None => {
                self.last = m;
                m
            }
        };
        let speed = (m[0] - self.last[0]).hypot(m[1] - self.last[1]) / dt.max(1e-3);
        self.last = m;
        self.pace += (speed - self.pace) * (1.0 - (-dt / PACE).exp());
        let x = ((self.pace - STILL) / (MOVING - STILL)).clamp(0.0, 1.0);
        let w = x * x * (3.0 - 2.0 * x);
        let k = 1.0 - (-dt * ((1.0 - w) / FAST + w / SLOW)).exp();
        c = [c[0] + (m[0] - c[0]) * k, c[1] + (m[1] - c[1]) * k];
        let (mut dx, mut dy) = (m[0] - c[0], m[1] - c[1]);
        let (n, lim) = (dx.hypot(dy), MOST / GAIN);
        if n > lim {
            dx *= lim / n;
            dy *= lim / n;
            c = [m[0] - dx, m[1] - dy];
        }
        self.centre = Some(c);
        [GAIN * dx, GAIN * dy]
    }
}

/// The swing's turn: by the angle `|sway|` about the line on the screen square to `sway`, so the
/// blade goes `sway[0]` to the left and `sway[1]` up, and the same angle any way round.
fn turn(sway: [f32; 2]) -> Quat {
    Quat::from_scaled_axis(Vec3::new(sway[1], sway[0], 0.0))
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

/// The swing as the server takes it from the page: no more than `MOST` any way (a number that
/// is not one, none).
pub(crate) fn clamped(sway: [f32; 2]) -> [f32; 2] {
    let c = |v: f32| {
        if v.is_finite() {
            v.clamp(-1e3, 1e3)
        } else {
            0.0
        }
    };
    let (x, y) = (c(sway[0]), c(sway[1]));
    let n = x.hypot(y);
    if n > MOST {
        [x * MOST / n, y * MOST / n]
    } else {
        [x, y]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// D-78's swing, for the measures against it: 0.55 s times the look's turning rate, eased
    /// over 0.05 s, toward 2.0 rad to the side and 1.0 up or down, turned yaw then pitch.
    #[derive(Default)]
    struct Led {
        last: Option<(f32, f32)>,
        rate: (f32, f32),
    }

    impl Led {
        fn step(&mut self, yaw: f32, pitch: f32, dt: f32) -> [f32; 2] {
            if let Some((y, p)) = self.last {
                let k = 1.0 - (-dt / 0.05).exp();
                let dt = dt.max(1e-3);
                self.rate.0 += ((yaw - y) / dt - self.rate.0) * k;
                self.rate.1 += ((pitch - p) / dt - self.rate.1) * k;
            }
            self.last = Some((yaw, pitch));
            let lead = |rate: f32, most: f32| most * (0.55 * rate / most).tanh();
            [lead(self.rate.0, 2.0), lead(self.rate.1, 1.0)]
        }

        fn pose(sway: [f32; 2], aim: f32) -> (Vec3, Vec3) {
            let guard = (Vec3::new(0.0, 0.0, -aim) - HAND).normalize();
            let q = Quat::from_rotation_y(sway[0]) * Quat::from_rotation_x(sway[1]);
            (PIVOT + q * (HAND - PIVOT), q * guard)
        }
    }

    /// The look along (yaw, pitch).
    fn look_of(yaw: f32, pitch: f32) -> Vec3 {
        Vec3::new(
            -yaw.sin() * pitch.cos(),
            pitch.sin(),
            -yaw.cos() * pitch.cos(),
        )
    }

    /// A way `v` as seen from the look `base`: its angle off it, to the left and up (so a turn
    /// of the look by a small (yaw, pitch) reads about (yaw, pitch)).
    fn off(base: Vec3, v: Vec3) -> [f32; 2] {
        let right = base.cross(Vec3::Y).normalize();
        let up = right.cross(base);
        let v = v.normalize();
        let a = v.dot(base).clamp(-1.0, 1.0).acos();
        let (x, y) = (-v.dot(right), v.dot(up));
        let n = x.hypot(y);
        if n < 1e-9 {
            [0.0, 0.0]
        } else {
            [a * x / n, a * y / n]
        }
    }

    /// How far `b` is from the best copy of `a` moved, turned and scaled onto it, as a share of
    /// `b`'s own size about its middle (0: the same shape).
    fn shape_err(a: &[[f32; 2]], b: &[[f32; 2]]) -> f32 {
        let n = a.len() as f32;
        let mid = |p: &[[f32; 2]]| {
            let s = p
                .iter()
                .fold([0.0f32; 2], |s, q| [s[0] + q[0], s[1] + q[1]]);
            [s[0] / n, s[1] / n]
        };
        let (ma, mb) = (mid(a), mid(b));
        let (mut re, mut im, mut aa, mut bb) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
        for (p, q) in a.iter().zip(b) {
            let (x, y) = ((p[0] - ma[0]) as f64, (p[1] - ma[1]) as f64);
            let (u, v) = ((q[0] - mb[0]) as f64, (q[1] - mb[1]) as f64);
            re += x * u + y * v;
            im += x * v - y * u;
            aa += x * x + y * y;
            bb += u * u + v * v;
        }
        (((bb - (re * re + im * im) / aa) / bb).max(0.0)).sqrt() as f32
    }

    /// A mouse path: how long it is drawn (s) and the look's offset it makes at a time (rad, to
    /// the left and up), as the page's tests draw them (demo/scenarios/guns.js `drawPath`); the
    /// helicopter's circle of radius `r`.
    type Line = Box<dyn Fn(f32) -> [f32; 2]>;
    fn path(name: &str, r: f32) -> (f32, Line) {
        use std::f32::consts::TAU;
        let smooth = |x: f32| {
            let x = x.clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x)
        };
        match name {
            "circle" => (
                3.0 / 1.2 + 0.4,
                Box::new(|t: f32| {
                    if t < 3.0 / 1.2 {
                        [
                            0.35 * (TAU * 1.2 * t).sin(),
                            0.35 * (1.0 - (TAU * 1.2 * t).cos()),
                        ]
                    } else {
                        [0.0, 0.0]
                    }
                }),
            ),
            "eight" => (
                3.0 / 0.8 + 0.4,
                Box::new(|t: f32| {
                    if t < 3.0 / 0.8 {
                        [
                            0.45 * (TAU * 0.8 * t).sin(),
                            0.18 * (2.0 * TAU * 0.8 * t).sin(),
                        ]
                    } else {
                        [0.0, 0.0]
                    }
                }),
            ),
            "flick" => (
                1.0,
                Box::new(move |t: f32| [-0.9 * smooth((t - 0.2) / 0.12), 0.0]),
            ),
            "sweep" => (
                3.0,
                Box::new(move |t: f32| [-1.2 * smooth((t - 0.2) / 2.0), 0.0]),
            ),
            _ => (
                3.4,
                Box::new(move |t: f32| {
                    if t < 3.0 {
                        [r * (TAU * t).sin(), r * (1.0 - (TAU * t).cos())]
                    } else {
                        [0.0, 0.0]
                    }
                }),
            ),
        }
    }

    /// The same numbers as the page tests' `rnd` (mulberry32 from 3).
    struct Rnd(u32);
    impl Rnd {
        fn next(&mut self) -> f32 {
            self.0 = self.0.wrapping_add(0x6D2B_79F5);
            let mut t = self.0;
            t = (t ^ (t >> 15)).wrapping_mul(t | 1);
            t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
            ((t ^ (t >> 14)) as f64 / 4_294_967_296.0) as f32
        }
    }

    /// The path as a hand draws it: its pace wavering (2 to 9 Hz, about 15 % of itself) and a
    /// tremor (8 to 12 Hz, about 3.5 mrad) while it moves.
    fn by_hand(line: &dyn Fn(f32) -> [f32; 2], t: f32) -> [f32; 2] {
        use std::f32::consts::{SQRT_2, TAU};
        let mut r = Rnd(3);
        let fw: Vec<f32> = (0..6).map(|_| 2.0 + 7.0 * r.next()).collect();
        let pw: Vec<f32> = fw.iter().map(|_| TAU * r.next()).collect();
        let ft: Vec<f32> = (0..4).map(|_| 8.0 + 4.0 * r.next()).collect();
        let pt: Vec<[f32; 2]> = ft
            .iter()
            .map(|_| [TAU * r.next(), TAU * r.next()])
            .collect();
        let ease = (t / 0.2).clamp(0.0, 1.0);
        let ease = ease * ease * (3.0 - 2.0 * ease);
        let mut tw = t;
        for (f, p) in fw.iter().zip(&pw) {
            tw += 0.15 / (3f32.sqrt() * TAU * f) * (TAU * f * t + p).sin() * ease;
        }
        let (b, a, c) = (line(tw.max(0.0)), line(t), line(t + 0.02));
        if (c[0] - a[0]).hypot(c[1] - a[1]) < 1e-6 {
            return b;
        }
        let (mut x, mut y) = (0.0, 0.0);
        for (f, p) in ft.iter().zip(&pt) {
            x += (TAU * f * t + p[0]).sin();
            y += (TAU * f * t + p[1]).sin();
        }
        [b[0] + 0.0035 / SQRT_2 * x, b[1] + 0.0035 / SQRT_2 * y]
    }

    /// One path drawn into 60 frames a second, as the page has it: by a hand, its mouse
    /// reporting 125 times a second in whole counts of 0.0022 rad; or smooth, 1000 a second.
    /// Each frame: the path as the page has it, and the look it makes (looking up `base`; the
    /// pitch stops at 1.45 and comes back down from there, as the page's does).
    fn drawn(line: &dyn Fn(f32) -> [f32; 2], secs: f32, base: f32, hand: bool) -> Vec<[f32; 4]> {
        const K: f32 = 0.0022;
        let rate = if hand { 125.0 } else { 1000.0 };
        let (mut sent, mut next, mut out, mut pitch) = ([0.0f32; 2], 0u32, Vec::new(), base);
        for f in 0..(secs / DT) as usize {
            let t = f as f32 * DT;
            while (next as f32 + 0.37) / rate <= t {
                let tr = (next as f32 + 0.37) / rate;
                let h = if hand { by_hand(line, tr) } else { line(tr) };
                let c = [(h[0] / K - sent[0]).round(), (h[1] / K - sent[1]).round()];
                sent[0] += c[0];
                sent[1] += c[1];
                pitch = (pitch + c[1] * K).clamp(-1.45, 1.45);
                next += 1;
            }
            out.push([sent[0] * K, sent[1] * K, sent[0] * K, pitch]);
        }
        out
    }

    /// The blade's tip from the eye each frame, swung by D-78's lead (`old`) or by the path;
    /// and the most it swung.
    fn tips(frames: &[[f32; 4]], old: bool) -> (Vec<Vec3>, f32) {
        let (mut led, mut follow, mut most) = (Led::default(), Follow::default(), 0.0f32);
        let tips = frames
            .iter()
            .map(|f| {
                let look = look_of(f[2], f[3]);
                let s = if old {
                    led.step(f[2], f[3], DT)
                } else {
                    follow.step([f[0], f[1]], DT)
                };
                most = most.max(s[0].hypot(s[1]));
                let (hand, dir) = if old {
                    Led::pose(s, BLADE_AIM)
                } else {
                    pose(s, BLADE_AIM)
                };
                to_world(hand, look) + to_world(dir, look) * BLADE_TO
            })
            .collect();
        (tips, most)
    }

    /// The bend of the tip's way from one frame to the next, beyond the smooth run's (deg, root
    /// mean square in quadrature), and its heading's difference from the smooth run's in each
    /// frame it moves (deg, root mean square).
    fn jitter(hand: &[Vec3], smooth: &[Vec3]) -> (f32, f32) {
        let bend = |p: &[Vec3]| {
            let s: f32 = p
                .windows(3)
                .map(|w| {
                    let mid = (w[0].normalize() + w[2].normalize()).normalize();
                    w[1].normalize()
                        .dot(mid)
                        .clamp(-1.0, 1.0)
                        .acos()
                        .to_degrees()
                        .powi(2)
                })
                .sum();
            s / (p.len() - 2) as f32
        };
        let (mut sum, mut n) = (0.0, 0);
        for i in 1..hand.len() {
            let (a, b) = (hand[i] - hand[i - 1], smooth[i] - smooth[i - 1]);
            if b.length() / DT < 0.5 || a.length() < 1e-9 {
                continue;
            }
            sum += a
                .normalize()
                .dot(b.normalize())
                .clamp(-1.0, 1.0)
                .acos()
                .to_degrees()
                .powi(2);
            n += 1;
        }
        (
            (bend(hand) - bend(smooth)).max(0.0).sqrt(),
            (sum / n.max(1) as f32).sqrt(),
        )
    }

    /// How far round the eye (rad, about the up) the points go, in all.
    fn round_the_eye(p: &[Vec3]) -> f32 {
        let tau = std::f32::consts::TAU;
        let mut round = 0.0f32;
        for w in p.windows(2) {
            let mut d = w[1].z.atan2(w[1].x) - w[0].z.atan2(w[0].x);
            d -= tau * (d / tau).round();
            round += d;
        }
        round.abs()
    }

    /// D-90: scripted mouse paths drawn by a hand (`by_hand`, its mouse's reports, 60 frames a
    /// second), the blade's tip swung by D-78's lead and by the path: how closely the tip
    /// follows the path's shape (the smooth run's tip against the look the path makes), how
    /// much it wavers, and how far it swings. Looking up, a big circle swings it round the
    /// head, and a smaller one round above it.
    #[test]
    fn mouse_paths_measured() {
        let mut got = HashMap::new();
        for name in ["circle", "eight", "flick", "sweep", "heli"] {
            let base = if name == "heli" { 1.25 } else { 0.0 };
            let (secs, line) = path(name, 0.5);
            let (hand, smooth) = (
                drawn(&line, secs, base, true),
                drawn(&line, secs, base, false),
            );
            let drawing: Vec<usize> = (0..smooth.len())
                .filter(|&i| {
                    !matches!(name, "circle" | "eight" | "heli") || (i as f32 * DT) < secs - 0.4
                })
                .collect();
            let start = look_of(0.0, base);
            let looks: Vec<[f32; 2]> = drawing
                .iter()
                .map(|&i| off(start, look_of(smooth[i][2], smooth[i][3])))
                .collect();
            for old in [true, false] {
                let (th, most) = tips(&hand, old);
                let (ts, _) = tips(&smooth, old);
                let shape: Vec<[f32; 2]> = drawing.iter().map(|&i| off(start, ts[i])).collect();
                let err = shape_err(&looks, &shape);
                let (bend, heading) = jitter(&th, &ts);
                println!(
                    "SWING {name} by hand, {}: the tip's path off the mouse path's shape by {:.0} % of its size; it wavers {bend:.2} degrees a frame, heading {heading:.0} degrees off the smooth run's; swung at most {:.0} degrees",
                    if old { "led (D-78)" } else { "the path (D-90)" },
                    100.0 * err,
                    most.to_degrees()
                );
                got.insert((name, old), (err, bend, heading));
            }
        }
        let (old, new) = (got[&("eight", true)], got[&("eight", false)]);
        assert!(
            new.0 < 0.3 && new.0 < 0.5 * old.0,
            "the eight drawn as an eight"
        );
        for name in ["circle", "eight", "heli"] {
            let (old, new) = (got[&(name, true)], got[&(name, false)]);
            assert!(new.2 < 0.75 * old.2 && new.1 < old.1, "{name}: steadier");
        }
        // looking up: the tip about the eye, each circle of the mouse once round
        for r in [0.5f32, 0.3] {
            let (secs, line) = path("heli", r);
            let (th, _) = tips(&drawn(&line, secs, 1.25, true), false);
            for cycle in 1..3 {
                let seg = &th[(cycle as f32 / DT) as usize..((cycle + 1) as f32 / DT) as usize];
                let (lo, hi) = seg
                    .iter()
                    .fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p.y), h.max(p.y)));
                println!(
                    "SWING looking up, a circle of {r} rad once a second by hand, circle {}: the tip went {:.0} degrees round the eye, {lo:+.2} to {hi:+.2} m over it",
                    cycle + 1,
                    round_the_eye(seg).to_degrees()
                );
                assert!(round_the_eye(seg) > 330f32.to_radians(), "once round");
                if r < 0.4 {
                    assert!(lo > 0.3, "round above the head");
                }
            }
        }
    }

    /// D-90: the swing goes the way the path went, and let be, the blade is soon back at its
    /// guard.
    #[test]
    fn the_swing_follows_and_comes_back() {
        for (name, stop) in [("flick", 0.32f32), ("sweep", 2.2)] {
            let (secs, line) = path(name, 0.5);
            let (mut f, mut led) = (Follow::default(), Led::default());
            let (mut back, mut most) = ([None; 2], [[0.0f32; 2]; 2]);
            for i in 0..(secs / DT) as usize {
                let t = i as f32 * DT;
                let m = line(t);
                for (j, s) in [f.step(m, DT), led.step(m[0], m[1], DT)]
                    .into_iter()
                    .enumerate()
                {
                    if s[0].abs() > most[j][0].abs() {
                        most[j] = s;
                    }
                    if back[j].is_none() && t > stop && s[0].hypot(s[1]) < 5f32.to_radians() {
                        back[j] = Some(t - stop);
                    }
                }
            }
            println!(
                "SWING {name} to the right: swung at most {:.0} degrees to the right, back within 5 degrees of the guard {:.2} s after the mouse stopped (led, D-78: {:.0} degrees, back {:.2} s)",
                -most[0][0].to_degrees(),
                back[0].unwrap_or(f32::NAN),
                -most[1][0].to_degrees(),
                back[1].unwrap_or(f32::NAN)
            );
            assert!(most[0][0] < -0.3 && back[0].is_some_and(|b| b < 1.0));
        }
        // the hand and blade at the guard, unswung: as the server held them before
        let (hand, dir) = pose([0.0, 0.0], 1.0);
        assert!((hand - HAND).length() < 1e-6);
        assert!((dir - (Vec3::new(0.0, 0.0, -1.0) - HAND).normalize()).length() < 1e-6);
        // swung a quarter turn to the left, the blade points to the left; up, up
        let (hand, dir) = pose([std::f32::consts::FRAC_PI_2, 0.0], 1.0);
        println!("SWING a quarter turn left: the hand at {hand:.2}, the blade along {dir:.2}");
        assert!(dir.x < -0.8 && hand.x < 0.0);
        let (_, dir) = pose([0.0, std::f32::consts::FRAC_PI_2], 1.0);
        assert!(dir.y > 0.8);
    }

    /// D-90: however the mouse goes, the swing stays within its most.
    #[test]
    fn the_swing_is_clamped() {
        let mut f = Follow::default();
        let mut most = 0.0f32;
        for i in 0..600 {
            let t = i as f32 * DT;
            let s = f.step([40.0 * t.sin() * t, -25.0 * t], DT);
            most = most.max(s[0].hypot(s[1]));
        }
        println!(
            "SWING the mouse flung about: at most {:.1} degrees",
            most.to_degrees()
        );
        assert!(most <= MOST + 1e-4);
        let c = clamped([9.0, -9.0]);
        assert!((c[0].hypot(c[1]) - MOST).abs() < 1e-5 && c[0] > 0.0 && c[1] < 0.0);
        assert_eq!(clamped([f32::NAN, 0.5]), [0.0, 0.5]);
        assert_eq!(clamped([0.3, -0.2]), [0.3, -0.2]);
        let c = clamped([f32::MAX, f32::INFINITY]);
        assert!(c[0].hypot(c[1]) <= MOST + 1e-5);
    }

    /// The page's swing has these numbers, and swings about the same pivot from the same hand.
    #[test]
    fn the_pages_swing_is_this_one() {
        let page = std::fs::read_to_string(repo_root().join("crates/play/web/index.html"))
            .expect("the page");
        let lead = format!(
            "const LEAD = {{ gain: {GAIN}, slow: {SLOW}, fast: {FAST}, still: {STILL}, moving: {MOVING}, pace: {PACE}, most: {MOST} }};"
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

    /// The mouse drawing `at(t)` (the look's offset, to the left and up, rad) from the look
    /// (`yaw0`, `pitch0`) for `secs`, the page's swing worked out each 1/60 s and sent with the
    /// look every other tick, as the page sends its input; each tick's blade tip on the server
    /// less the eye, the most the swing went off the guard, and the events.
    fn draw(
        g: &mut Game,
        at: &dyn Fn(f32) -> [f32; 2],
        secs: f32,
        yaw0: f32,
        pitch0: f32,
    ) -> (Vec<Vec3>, f32, Vec<Value>) {
        let mut follow = Follow::default();
        let (mut tips, mut most, mut events) = (Vec::new(), 0.0f32, Vec::new());
        let (mut pitch, mut was) = (pitch0, at(0.0)[1]);
        for t in 0..(secs / DT) as usize {
            let m = at(t as f32 * DT);
            let sway = follow.step(m, DT);
            most = most.max(sway[0].hypot(sway[1]));
            // (the pitch stops at 1.45 and comes back down from there, as the page's does)
            pitch = (pitch + m[1] - was).clamp(-1.45, 1.45);
            was = m[1];
            if t % 2 == 0 {
                let i = &mut g.players[0].input;
                i.yaw = yaw0 + m[0];
                i.pitch = pitch;
                i.sway = sway;
            }
            g.events.clear();
            g.step();
            events.extend(g.events.iter().cloned());
            if let (Some(b), Some(eye)) = (&g.players[0].blade, g.hand_eye(0)) {
                tips.push(*b.last().expect("a tip") - eye);
            }
        }
        (tips, most, events)
    }

    /// The look in a figure-eight (yaw 0.6 sin 2 pi f t, pitch 0.25 sin 4 pi f t), D-78's.
    fn eight(f: f32) -> impl Fn(f32) -> [f32; 2] {
        let tau = std::f32::consts::TAU;
        move |s: f32| [0.6 * (tau * f * s).sin(), 0.25 * (2.0 * tau * f * s).sin()]
    }

    /// D-90: the swing on the server, for D-78's figure-eights of the mouse slow, medium and
    /// fast: how far it swings off the guard, and the tip's speed (over two ticks, as the input
    /// comes).
    #[test]
    fn figure_eights_measured() {
        let mut g = lit_sword(0);
        for (name, f) in [("slow", 0.3f32), ("medium", 0.7), ("fast", 1.2)] {
            let (tips, most, _) = draw(&mut g, &eight(f), 3.0 / f, 0.0, 0.0);
            let mut v: Vec<f32> = tips
                .windows(3)
                .map(|w| w[0].distance(w[2]) / (2.0 * DT))
                .collect();
            v.sort_by(f32::total_cmp);
            println!(
                "SWING {name} figure-eight ({f} Hz): swung at most {:.0} degrees; the tip at {:.1} m/s (median), {:.1} (90th), {:.1} (most)",
                most.to_degrees(),
                v[v.len() / 2],
                v[v.len() * 9 / 10],
                v[v.len() - 1]
            );
            assert!(most <= MOST + 1e-4 && v.len() > 100);
        }
    }

    /// D-90: looking up, circles of the mouse swing the server's blade round over your head,
    /// once round for each.
    #[test]
    fn the_helicopter_on_the_server() {
        let mut g = lit_sword(0);
        let tau = std::f32::consts::TAU;
        for r in [0.5f32, 0.3] {
            let circle = move |t: f32| [r * (tau * t).sin(), r * (1.0 - (tau * t).cos())];
            let (tips, most, _) = draw(&mut g, &circle, 3.0, 0.0, 1.25);
            let seg = &tips[tips.len() * 2 / 3..];
            let (lo, hi) = seg
                .iter()
                .fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p.y), h.max(p.y)));
            println!(
                "SWING the server's blade, looking up, a circle of {r} rad once a second: in the last second the tip went {:.0} degrees round the eye, {lo:+.2} to {hi:+.2} m over it; swung at most {:.0} degrees",
                round_the_eye(seg).to_degrees(),
                most.to_degrees()
            );
            assert!(round_the_eye(seg) > 330f32.to_radians());
            if r < 0.4 {
                assert!(lo > 0.3);
            }
        }
    }

    /// D-90 with D-83: a figure-eight drawn beside another player, 1.5 m to your left, still
    /// strokes them with the server's blade, at the speed it moves through them.
    #[test]
    fn a_figure_eight_strokes_a_player() {
        let mut g = lit_sword(1);
        let cid = g.players[1].character.expect("on foot");
        let y = g.floor_at(-1.5, 200.0, 2.5) + 0.05;
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(RVec3::new(-1.5, y, 200.0))
            .unwrap();
        g.events.clear();
        for _ in 0..10 {
            g.step();
        }
        let early = g.events.iter().filter(|e| e["k"] == "blade_hit").count();
        let (_, _, events) = draw(&mut g, &eight(0.7), 2.0 / 0.7, 0.0, 0.0);
        let strokes: Vec<f64> = events
            .iter()
            .filter(|e| e["k"] == "blade_hit")
            .filter_map(|e| e["v"].as_f64())
            .collect();
        println!(
            "SWING a medium figure-eight beside a player 1.5 m to the left: strokes at {strokes:.1?} m/s ({early} before it); they are {}",
            if matches!(g.players[1].mode, Mode::Dead { .. }) {
                "dead"
            } else if g.injured(1) {
                "injured"
            } else {
                "unhurt"
            }
        );
        assert!(early == 0 && strokes.iter().any(|&v| v > 5.0));
    }
}
