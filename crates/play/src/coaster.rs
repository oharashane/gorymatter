//! The loop (D-145's second step; the owner, 2026-11-12: "then we need a vertical roller
//! coaster-like loop to try it out on", after "i'd be interested in a button to try the suction
//! fans for the roadster"): a vertical loop of road, a roller coaster's, standing in the open with
//! a straight run-up to it, to drive round upside down on the roadster's fans.
//!
//! It is real road: overlapping flat panels of it (`PANEL` m each), static boxes in a static
//! compound, each laid along the loop's line, the road's face toward the loop's middle. The line
//! (`line`) is a roller coaster's loop: a circle of `TOP_RADIUS` round its top, eased into and out
//! of (`EASE`: its bend grows steadily from none at its foot), and drawn out sideways by `SHIFT` as
//! it goes round, so the road comes down beside where it went up and leaves the loop on a lane of
//! its own, along the way in. The road's face is square to the line's own bend, so the line is the
//! way a car goes straight on: driven with its wheel let go, a car goes round on it. Its foot is
//! flush with the ground and so is its end. A gantry stands over its top from either side (two
//! columns and a beam across, clear of both lanes).
//!
//! What it takes is physics, nothing scripted: round the top, the road holds a car only while the
//! car presses on it, its speed's pull out from the middle (v²/r) or its fans' suction more than
//! its weight; under that it falls (D-145 has the numbers its size was chosen by). `PLAY_NO_LOOP=1` leaves it out.
//!
//! Made at the first step after everything else (after the roadster, `make_loop`), so every body
//! made before it is made as it was.

use super::*;

/// The loop's line (to its road's face): round its top a circle of `TOP_RADIUS` m; into it and out
/// of it an easement, the bend growing steadily from none over the first `EASE` radians it turns
/// (a clothoid, as a roller coaster's loop is shaped, so its pull on a car comes on gradually and
/// not all at once at its foot). Its road's width (9 m, half again its first 6: the owner,
/// 2026-11-12, "please make the roller coaster loop a little wider"), its panels' thickness (m) and
/// how long each is at most (m).
///
/// 18 m round its top, 12 m before (the owner, 2026-11-14: "you could also enlarge the loop some of
/// that helps it"): the roadster in at a speed held round it with its fans on came round with its
/// driver in it from 55 to 65 km/h at 12 m; at 18 m at 60, 65 and 70 every time, at 75 and 80 one
/// time in two (D-145's loop fix). Faster, its springs on their stops, its body meets the road
/// where the easement ends and drags it to a stop on the wall; slower, it cannot climb to the top.
pub(crate) const TOP_RADIUS: f32 = 18.0;
pub(crate) const EASE: f32 = std::f32::consts::FRAC_PI_3;
pub(crate) const WIDTH: f32 = 9.0;
const THICK: f32 = 0.4;
const PANEL: f32 = 0.25;
/// What is drawn of it: panels of this length (m), each over four of the road's own (the road
/// under them bends at most a centimetre and a half off a drawn one's face).
const DRAWN: f32 = 1.0;
/// How far across (m, to the right of the way in) the road comes down from where it went up: a
/// lane's width and a gap. It moves across as it goes round, none at its foot and its end (so it
/// leaves the ground and comes back to it along the way in), most round the top.
///
/// 15 m, 10.5 before (D-145's addition, 2026-11-14, the owner's yes to a wider gap): the gap between
/// the two lanes is 6 m, where it was 1.5. Where the lane out comes down beside the way up its edge
/// stands at a car's height; a car the cyber truck's size leaving the run-up's painted right-hand
/// line at the foot met it 5 degrees off that line, and now 15 (`tests::loopcars::loop_gap`).
pub(crate) const SHIFT: f32 = 15.0;
/// Where its foot is: the middle of the road where it leaves the ground (x, z), and the way in
/// (degrees, 0 along +z); the straight run-up to it (m) and the lane out past it (m). In the open
/// ground west of the town, south of its last street's run out to the highway (z 123) and inside
/// the highway's south-west corner: the run-up leaves that street heading south, and the lane out
/// ends short of the corner. (With the loop at 18 m round its top its foot moved 6 m north, its
/// run-up now starting at that street's edge, and its lane out 24 m, not 30: its end stays 7.3 m
/// inside the highway's inner edge, as before, D-145's loop fix.)
pub(crate) const AT: ([f32; 2], f32) = ([-195.0, 194.0], 0.0);
pub(crate) const RUN_UP: f32 = 60.0;
pub(crate) const RUN_OUT: f32 = 24.0;
/// The gantry's columns: how far outside each lane's edge (m) and how thick (m).
const COLUMN_OUT: f32 = 1.5;
const COLUMN: f32 = 0.6;

/// The sign by the run-up (the owner, 2026-11-14, of the speed to go in at: "i don't know km/h,
/// mph for me please!", and to put up a sign, "yes to defaults but make sure signs are not possibly
/// in the way of cars"): two lines, the roadster's window with its fans on and what a car without
/// fans needs, both measured (`tests::loopcars`).
pub(crate) const SIGN_TEXT: [&str; 2] = ["40-45 MPH  FANS ON", "NO FANS: 65+ MPH"];
/// Where it stands, in the loop's frame (m left of the run-up's middle, m along the way in from
/// the foot): to the right of the run-up, past the ramps' kept run-out (which the run-up's first
/// 34 m cross), facing back down the run-up toward its start. Out of every car's way: the run-up
/// and both lanes, the streets and roads every driver keeps to, the turns onto the run-up, a car
/// rolling back down it or leaving it off line, the ramps' jumps (`loop_sign_is_out_of_every_cars_way`).
pub(crate) const SIGN_AT: [f32; 2] = [-23.0, -16.0];
/// The board (m across, m high: a line of words in each half), its underside over the ground, how
/// thick it is, and its two posts' thickness (m).
pub(crate) const SIGN_BOARD: [f32; 2] = [8.0, 3.6];
const SIGN_UP: f32 = 2.2;
const SIGN_THICK: f32 = 0.15;
const SIGN_POST: f32 = 0.25;

/// How far across the road comes down (`SHIFT`; in a test's measure, `LOOP_SHIFT` m if it is set,
/// for the gap before and after in one build).
pub(crate) fn shift() -> f32 {
    #[cfg(test)]
    if let Some(s) = std::env::var("LOOP_SHIFT")
        .ok()
        .and_then(|s| s.parse().ok())
    {
        return s;
    }
    SHIFT
}

/// What each of the loop's solid pieces is, as its compound child's user data: the way up (the
/// first half of its road, to its top), the way down and its lane out (the second half), the
/// gantry. A test reads what a car struck by it.
pub(crate) const PART_UP: u32 = 1;
pub(crate) const PART_DOWN: u32 = 2;
pub(crate) const PART_GANTRY: u32 = 3;

/// The radius round its top (`TOP_RADIUS`; in a test's measure, `LOOP_R` m if it is set).
fn top_radius() -> f32 {
    #[cfg(test)]
    if let Some(r) = std::env::var("LOOP_R").ok().and_then(|s| s.parse().ok()) {
        return r;
    }
    TOP_RADIUS
}

/// The easement's length and half the loop's length round its line in its own plane (m).
fn lengths() -> (f32, f32) {
    let r = top_radius();
    let ease = 2.0 * EASE * r;
    (ease, ease + (std::f32::consts::PI - EASE) * r)
}

/// How much the line in the loop's plane bends (1/m) and which way it heads (radians up from the
/// way in), `s` m along it.
fn bend(s: f32) -> (f32, f32) {
    let (ease, half) = lengths();
    let r = top_radius();
    let first = |s: f32| {
        if s < ease {
            (s / (ease * r), s * s / (2.0 * ease * r))
        } else {
            (1.0 / r, EASE + (s - ease) / r)
        }
    };
    if s <= half {
        first(s)
    } else {
        let (k, a) = first(2.0 * half - s);
        (k, std::f32::consts::TAU - a)
    }
}

/// The loop's line every `step` m round it, in its own frame (x to the left of the way in, y up,
/// z along the way in, from its foot): the point, the way along it and the road's face's normal.
/// The face's normal is the line's own bend's (its curvature's direction), so the line is the way
/// a car goes straight on along the road: driven with its wheel let go, a car goes round on it.
pub(crate) fn line(step: f32) -> Vec<(Vec3, Vec3, Vec3)> {
    let (_, half) = lengths();
    let total = 2.0 * half;
    let n = (total / step).ceil() as usize;
    let ds = total / n as f32;
    let fine = 8;
    let shift = shift();
    let mut out = Vec::with_capacity(n + 1);
    let (mut y, mut z) = (0.0f32, 0.0f32);
    for i in 0..=n {
        let s = i as f32 * ds;
        let u = s / total;
        let (k, a) = bend(s);
        // (across by a smooth step of the seventh order: no bend across at its foot and its end,
        // and none growing there faster than its bend up, so its face starts level)
        let x =
            -shift * (35.0 * u.powi(4) - 84.0 * u.powi(5) + 70.0 * u.powi(6) - 20.0 * u.powi(7));
        let dx = -shift
            * (140.0 * u.powi(3) - 420.0 * u.powi(4) + 420.0 * u.powi(5) - 140.0 * u.powi(6))
            / total;
        let ddx = -shift
            * (420.0 * u.powi(2) - 1680.0 * u.powi(3) + 2100.0 * u.powi(4) - 840.0 * u.powi(5))
            / (total * total);
        let d1 = Vec3::new(dx, a.sin(), a.cos());
        let d2 = Vec3::new(ddx, k * a.cos(), -k * a.sin());
        let t = d1.normalize();
        let perp = d2 - t * d2.dot(t);
        let n = if perp.length() > 1e-6 {
            perp.normalize()
        } else {
            Vec3::new(0.0, a.cos(), -a.sin())
        };
        out.push((Vec3::new(x, y, z), t, n));
        // (on to the next by the midpoint's heading)
        for j in 0..fine {
            let sm = s + (j as f32 + 0.5) * ds / fine as f32;
            let (_, am) = bend(sm.min(total));
            y += am.sin() * ds / fine as f32;
            z += am.cos() * ds / fine as f32;
        }
    }
    out
}

/// A driver keeping to the middle of the loop's road, as a player steers: for a car at `at` going
/// the way `nose` points (both in the loop's own frame), where it is on the road (the nearest
/// point of the line, how far along the loop that is as a share, 0 to 1, and how far left of the
/// middle it is, m) and the wheel to turn (as the keys' A and D, to the right positive).
pub(crate) fn keep_to_middle(at: Vec3, nose: Vec3) -> (f32, f32, f32) {
    let pts = line(PANEL);
    let (i, _) = pts.iter().enumerate().fold((0, f32::MAX), |m, (i, p)| {
        let d = (p.0 - at).length_squared();
        if d < m.1 { (i, d) } else { m }
    });
    let (p, t, n) = pts[i];
    let left = n.cross(t);
    let off = (at - p).dot(left);
    let across = nose.dot(left);
    let steer = (0.35 * off + 1.5 * across).clamp(-1.0, 1.0);
    (i as f32 / (pts.len() - 1) as f32, off, steer)
}

/// Its frame in the world: its foot on the ground there, and its turn.
pub(crate) fn frame(floor: f32) -> (Vec3, Quat) {
    let ([x, z], h) = AT;
    (
        Vec3::new(x, floor, z),
        Quat::from_rotation_y(h.to_radians()),
    )
}

/// Where the sign stands (its foot's middle, on the ground at height 0) and its turn: its face
/// (+z in its own frame) toward the middle of the run-up's start.
pub(crate) fn sign_place() -> (Vec3, Quat) {
    let (base, turn) = frame(0.0);
    let [x, z] = SIGN_AT;
    let local = Vec3::new(x, 0.0, z);
    let face = (Vec3::new(0.0, 0.0, -RUN_UP) - local).normalize();
    (
        base + turn * local,
        turn * Quat::from_rotation_y(face.x.atan2(face.z)),
    )
}

/// Its panels in its own frame: each one's middle, its turn and its half extents (across, through,
/// along), from one point of its line to the next, a little longer than that so they overlap.
pub(crate) fn panels(step: f32) -> Vec<(Vec3, Quat, Vec3)> {
    let pts = line(step);
    pts.windows(2)
        .map(|w| {
            let (p, t, n) = ((w[0].0 + w[1].0) / 2.0, w[1].0 - w[0].0, w[0].2 + w[1].2);
            let len = t.length();
            let t = t / len;
            let n = (n - t * n.dot(t)).normalize();
            let b = n.cross(t);
            let q = Quat::from_mat3(&glam::Mat3::from_cols(b, n, t));
            (
                p - n * (THICK / 2.0),
                q,
                Vec3::new(WIDTH / 2.0, THICK / 2.0, len / 2.0 + 0.12),
            )
        })
        .collect()
}

/// The loop's height to its road's face at the top, how far along the way in it reaches, and how
/// far along its top is (m).
pub(crate) fn size() -> (f32, f32, f32) {
    let pts = line(PANEL);
    let top = pts
        .iter()
        .fold(pts[0].0, |m, p| if p.0.y > m.y { p.0 } else { m });
    let reach = pts.iter().map(|p| p.0.z).fold(0.0, f32::max);
    (top.y, reach, top.z)
}

impl Game {
    /// The loop, its gantry and its lanes' paint (see the module's note), at the first step after
    /// everything else; none with `PLAY_NO_LOOP=1`, nor in a town with no outskirts.
    pub(crate) fn make_loop(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if std::env::var_os("PLAY_NO_LOOP").is_some() || self.city.outskirts.is_none() {
            return Ok(());
        }
        let ([x, z], _) = AT;
        let floor = self.floor_at(x, z, 2.0);
        let (base, turn) = frame(floor);
        let road = json!({"hex": "#2a2b2f"});
        let edge = json!({"hex": "#e8e4d8"});
        let steel = json!({"hex": "#c8372d"});
        let mut shapes: Vec<(Shape, Vec3, Quat, u32)> = Vec::new();
        let mut parts = Vec::new();
        let road_panels = panels(PANEL);
        let half = road_panels.len() / 2;
        for (i, (c, q, h)) in road_panels.into_iter().enumerate() {
            let part = if i < half { PART_UP } else { PART_DOWN };
            shapes.push((Shape::new_box(h.into())?, c, q, part));
        }
        for (c, q, h) in panels(DRAWN) {
            parts.push(Vis {
                kind: "box",
                dims: h.into(),
                at: c,
                rot: q,
                colour: road.clone(),
            });
            // (its edges' white lines on its face, and the red steel of its sides behind it)
            for s in [-1.0f32, 1.0] {
                parts.push(Vis {
                    kind: "box",
                    dims: [0.08, 0.01, h.z],
                    at: c + q * Vec3::new(s * (h.x - 0.25), h.y + 0.005, 0.0),
                    rot: q,
                    colour: edge.clone(),
                });
                parts.push(Vis {
                    kind: "box",
                    dims: [0.1, 0.35, h.z],
                    at: c + q * Vec3::new(s * (h.x + 0.1), -0.1, 0.0),
                    rot: q,
                    colour: steel.clone(),
                });
            }
        }
        // the gantry: a column outside either lane where the loop stands, to over its top, and
        // the beam across between them
        let (high_line, _, top_z) = size();
        let top = high_line + THICK;
        let x_in = WIDTH / 2.0 + COLUMN_OUT + COLUMN / 2.0;
        let x_out = -shift() - WIDTH / 2.0 - COLUMN_OUT - COLUMN / 2.0;
        let high = top + 0.8;
        for x in [x_in, x_out] {
            let h = Vec3::new(COLUMN / 2.0, high / 2.0, COLUMN / 2.0);
            let c = Vec3::new(x, high / 2.0, top_z);
            shapes.push((Shape::new_box(h.into())?, c, Quat::IDENTITY, PART_GANTRY));
            parts.push(Vis {
                kind: "box",
                dims: h.into(),
                at: c,
                rot: Quat::IDENTITY,
                colour: steel.clone(),
            });
        }
        let beam = Vec3::new((x_in - x_out) / 2.0 + COLUMN / 2.0, 0.3, COLUMN / 2.0);
        let c = Vec3::new((x_in + x_out) / 2.0, high - 0.3, top_z);
        shapes.push((Shape::new_box(beam.into())?, c, Quat::IDENTITY, PART_GANTRY));
        parts.push(Vis {
            kind: "box",
            dims: beam.into(),
            at: c,
            rot: Quat::IDENTITY,
            colour: steel.clone(),
        });
        // (one static compound, as the city's solids are, in the loop's frame)
        let children: Vec<oxijolt::CompoundChild> = shapes
            .iter()
            .map(|(shape, c, q, part)| oxijolt::CompoundChild {
                shape,
                position: (*c).into(),
                rotation: (*q).into(),
                user_data: *part,
            })
            .collect();
        self.world.create_body(
            &Shape::new_compound(&children)?,
            &BodySettings::new_static()
                .position(v3(base))
                .rotation(turn.into())
                .friction(0.9),
        )?;
        let id = self.add_obj(None, None, parts);
        self.objs[id].fixed = Some((base, turn));
        self.objs[id].mat = "metal";
        // the lanes' paint on the ground: the run-up's edges and its middle's dashes, and the
        // lane out's edges
        let flat = |x: f32, z: f32, hx: f32, hz: f32, colour: Value| Vis {
            kind: "box",
            dims: [hx, 0.01, hz],
            at: Vec3::new(x, 0.03, z),
            rot: Quat::IDENTITY,
            colour,
        };
        let mut paint = Vec::new();
        for s in [-1.0f32, 1.0] {
            paint.push(flat(
                s * (WIDTH / 2.0 - 0.25),
                -RUN_UP / 2.0,
                0.08,
                RUN_UP / 2.0,
                edge.clone(),
            ));
            paint.push(flat(
                -shift() + s * (WIDTH / 2.0 - 0.25),
                2.0 * top_z + RUN_OUT / 2.0,
                0.08,
                RUN_OUT / 2.0,
                edge.clone(),
            ));
        }
        let mut z = -RUN_UP + 2.0;
        while z < -4.0 {
            paint.push(flat(0.0, z + 1.5, 0.08, 1.5, json!({"hex": "#d6b02a"})));
            z += 8.0;
        }
        let id = self.add_obj(None, None, paint);
        self.objs[id].fixed = Some((base, turn));
        self.objs[id].mat = "concrete";
        println!(
            "play: the loop at ({:.0}, {:.0}), {:.1} m high",
            base.x, base.z, high_line
        );
        Ok(())
    }

    /// The sign by the run-up (see `SIGN_TEXT`): a board on two posts, one static body (it is
    /// struck as a wall is), the words on its face toward the run-up's start, lit from inside as
    /// the boards are. Made at the first step after everything else, the last body of all; none
    /// with the loop left out.
    pub(crate) fn make_loop_sign(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if std::env::var_os("PLAY_NO_LOOP").is_some() || self.city.outskirts.is_none() {
            return Ok(());
        }
        let (at, turn) = sign_place();
        let floor = self.floor_at(at.x, at.z, 2.0);
        let at = at.with_y(floor);
        let [w, h] = SIGN_BOARD;
        let top = SIGN_UP + h;
        // (in its own frame: its face toward +z, the posts behind the board)
        let post = |x: f32| {
            (
                Vec3::new(x, top / 2.0, -(SIGN_THICK + SIGN_POST) / 2.0),
                Vec3::new(SIGN_POST / 2.0, top / 2.0, SIGN_POST / 2.0),
                "#c8372d",
            )
        };
        let pieces = [
            (
                Vec3::new(0.0, SIGN_UP + h / 2.0, 0.0),
                Vec3::new(w / 2.0, h / 2.0, SIGN_THICK / 2.0),
                "#1b1e24",
            ),
            post(-w / 2.0 + 1.0),
            post(w / 2.0 - 1.0),
        ];
        let shapes: Vec<Shape> = pieces
            .iter()
            .map(|(_, h, _)| Shape::new_box((*h).into()))
            .collect::<Result<_, _>>()?;
        let children: Vec<oxijolt::CompoundChild> = pieces
            .iter()
            .zip(&shapes)
            .map(|((c, _, _), shape)| oxijolt::CompoundChild {
                shape,
                position: (*c).into(),
                rotation: Quat::IDENTITY.into(),
                user_data: 0,
            })
            .collect();
        let body = self.world.create_body(
            &Shape::new_compound(&children)?,
            &BodySettings::new_static()
                .position(v3(at))
                .rotation(turn.into())
                .friction(0.7),
        )?;
        let mut vis: Vec<Vis> = pieces
            .iter()
            .map(|(c, h, hex)| Vis {
                kind: "box",
                dims: (*h).into(),
                at: *c,
                rot: Quat::IDENTITY,
                colour: json!({ "hex": hex }),
            })
            .collect();
        // (its words a centimetre off the board's face, a line in each half, drawn as the boards
        // are, lit from inside: dark, a band over the words, the fans' line's in the cyan of the
        // roadster's FANS lamp, the other's in the loop's red)
        for (k, (text, band)) in SIGN_TEXT.iter().zip(["#2ad4ff", "#c8372d"]).enumerate() {
            vis.push(Vis {
                kind: "box",
                dims: [w / 2.0, h / 4.0, 0.0],
                at: Vec3::new(
                    0.0,
                    SIGN_UP + h * (0.75 - 0.5 * k as f32),
                    SIGN_THICK / 2.0 + 0.01,
                ),
                rot: Quat::IDENTITY,
                colour: json!({"sign": {"text": text, "color": band, "state": "board",
                    "w": w, "h": h / 2.0, "ch": 0}, "lights": []}),
            });
        }
        let obj = self.add_obj(Some(body), None, vis);
        self.objs[obj].mat = "metal";
        println!(
            "play: the loop's sign at ({:.1}, {:.1}): {}",
            at.x,
            at.z,
            SIGN_TEXT.join(" / ")
        );
        Ok(())
    }

    /// Where a car starts its run at the loop: on the run-up `back` m short of its foot, in its
    /// middle, facing it (x, z on the ground) and its heading (degrees).
    pub(crate) fn loop_start(&self, back: f32) -> (Vec3, f32) {
        let (base, turn) = frame(0.0);
        (base + turn * Vec3::new(0.0, 0.0, -back), AT.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_loop_line_goes_round_and_comes_down_beside_itself() {
        let pts = line(0.25);
        let (a, ta, na) = pts[0];
        let (b, tb, nb) = *pts.last().unwrap();
        // (its top halfway round: the loop is the same either side of it)
        let top = pts[(pts.len() - 1) / 2];
        let high = pts.iter().map(|p| p.0.y).fold(0.0, f32::max);
        assert!((top.0.y - high).abs() < 0.01, "{} against {high}", top.0.y);
        assert!(a.length() < 1e-4, "{a}");
        // (it comes down a lane across, as far past its top as it went up before it: an eased
        // loop's end is ahead of its foot)
        assert!(
            b.y.abs() < 0.05 && (b.z - 2.0 * top.0.z).abs() < 0.3 && (b.x + shift()).abs() < 1e-3,
            "{b}"
        );
        // (along the way in at its foot and its end, back the other way at the top, its face up
        // at its foot and its end and down at the top)
        // (round the top it runs across most, a few degrees off straight back)
        assert!(
            ta.z > 0.999 && tb.z > 0.999 && top.1.z < -0.95,
            "{ta} {tb} {}",
            top.1
        );
        assert!(
            na.y > 0.999 && nb.y > 0.999 && top.2.y < -0.99,
            "{na} {nb} {}",
            top.2
        );
        // (square to its line all round, and turning smoothly: no kink)
        for w in pts.windows(2) {
            assert!(w[0].1.dot(w[0].2).abs() < 1e-4);
            assert!(w[0].1.dot(w[1].1) > 0.99 && w[0].2.dot(w[1].2) > 0.99);
        }
        // its lanes clear of each other
        assert!(shift() > WIDTH + 1.0);
        let (high, reach, _) = size();
        println!(
            "LOOP {high:.2} m high, reaching {reach:.2} m along, {} panels",
            panels(PANEL).len()
        );
    }
}
