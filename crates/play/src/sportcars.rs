//! The sports saloon and the rally car (D-117; the owner: "old bmw (great control and
//! acceleration)", "rally car (amazing control and acceleration, not as light/fast as track
//! car)"). Their feel is their files' (`vehicles/saloon.toml`, `vehicles/rally.toml`); where they
//! stand is `city::sportbays` (the saloon in the car lot's north row, the rally car at the
//! trailhead onto the off-road ground), and they are made at the first step after the school bus
//! (`lot::MADE_LAST`). Here is what they are drawn with that their physics does not have: the
//! saloon's tail lamps and the slats of its grille; the rally car's livery (a band low along its
//! sides, a pin stripe over it, a roundel with its number on each door, no sponsor), its roll cage
//! on the floor pan, the four lamps of its pod, its tail lamps, its mud flaps and its roof vent.

use super::*;

/// The saloon's red and the rally car's white (hex paints, as the shop's, D-36), and the rally
/// car's livery: its band, its pin stripe, its roundels and their number.
pub(crate) const SALOON_PAINT: &str = "#bd2a21";
pub(crate) const RALLY_PAINT: &str = "#f1f0ea";
const BAND: &str = "#1f4fa6";
const PIN: &str = "#d8331f";
const ROUNDEL: &str = "#f7f7f2";
const INK: &str = "#111114";
const CAGE: &str = "#c9cac6";
/// The number on its doors.
const NUMBER: [u8; 2] = [2, 7];

/// What `model`'s `part` (its middle `centre` against the chassis's) is drawn with, beyond its
/// box, or `None` for a model or part this module does not dress.
pub(crate) fn dress(model: &str, part: &str, centre: Vec3, veh: usize) -> Option<Vec<Vis>> {
    let boxed = |at: [f32; 3], size: [f32; 3], colour: Value| Vis {
        kind: "box",
        dims: [size[0] / 2.0, size[1] / 2.0, size[2] / 2.0],
        at: Vec3::from(at) - centre,
        rot: Quat::IDENTITY,
        colour,
    };
    let lamp = |kind: &str| json!({"lamp": kind, "veh": veh});
    let hex = |h: &str| json!({ "hex": h });
    // a disc facing along x (a roundel on a side) or along z (a lamp facing forward)
    let disc = |at: [f32; 3], r: f32, along_x: bool, colour: Value| Vis {
        kind: "cyl",
        dims: [0.003, r, 0.0],
        at: Vec3::from(at) - centre,
        rot: if along_x {
            Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)
        } else {
            Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)
        },
        colour,
    };
    let tube = |a: [f32; 3], b: [f32; 3]| {
        let (a, b) = (Vec3::from(a), Vec3::from(b));
        let d = b - a;
        Vis {
            kind: "cyl",
            dims: [d.length() / 2.0, 0.02, 0.0],
            at: (a + b) / 2.0 - centre,
            rot: Quat::from_rotation_arc(Vec3::Y, d.normalize()),
            colour: hex(CAGE),
        }
    };
    let both = |f: &dyn Fn(f32) -> Vec<Vis>| -> Vec<Vis> {
        [1.0f32, -1.0].iter().flat_map(|&s| f(s)).collect()
    };
    Some(match (model, part) {
        // the saloon's tail lamps across its tail, either side of the plate
        ("saloon", "tail") => vec![
            boxed([0.5, 0.19, -2.04], [0.44, 0.12, 0.02], lamp("tail")),
            boxed([-0.5, 0.19, -2.04], [0.44, 0.12, 0.02], lamp("tail")),
        ],
        // its grille's slats: plain bars across, no badge
        ("saloon", "grille") => [0.075, 0.115, 0.155, 0.195]
            .iter()
            .map(|&y| boxed([0.0, y, 2.028], [0.58, 0.014, 0.01], hex("#8d9096")))
            .collect(),
        ("rally", "tail") => vec![
            boxed([0.52, 0.18, -1.92], [0.3, 0.1, 0.02], lamp("tail")),
            boxed([-0.52, 0.18, -1.92], [0.3, 0.1, 0.02], lamp("tail")),
        ],
        // the pod's four lamps, lit with the headlamps
        ("rally", "lamp_pod") => [-0.405, -0.135, 0.135, 0.405]
            .iter()
            .map(|&x| disc([x, 0.37, 1.834], 0.085, false, lamp("head")))
            .collect(),
        // the cage on the floor pan: a hoop behind the seats and its diagonal, a hoop up the
        // windscreen's pillars, rails under the roof joining them, bars across the doors, stays
        // back to the floor behind
        ("rally", "chassis") => {
            let mut v = both(&|s| {
                vec![
                    tube([s * 0.69, 0.15, -0.5], [s * 0.69, 0.74, -0.5]),
                    tube([s * 0.68, 0.3, 0.92], [s * 0.68, 0.74, 0.69]),
                    tube([s * 0.68, 0.74, 0.69], [s * 0.69, 0.74, -0.5]),
                    tube([s * 0.72, 0.2, 0.72], [s * 0.72, 0.42, -0.46]),
                    tube([s * 0.69, 0.74, -0.5], [s * 0.6, 0.17, -1.3]),
                ]
            });
            v.push(tube([0.69, 0.74, -0.5], [-0.69, 0.74, -0.5]));
            v.push(tube([0.68, 0.74, 0.69], [-0.68, 0.74, 0.69]));
            v.push(tube([0.69, 0.17, -0.5], [-0.69, 0.72, -0.5]));
            v
        }
        // a vent on the roof
        ("rally", "roof") => vec![boxed([0.0, 0.835, 0.3], [0.32, 0.04, 0.26], hex(INK))],
        // the livery on each door: the band low along it, the pin stripe over it, the roundel
        // and its number
        ("rally", "door_l") => livery(0.82, 0.76, -0.36, centre, true),
        ("rally", "door_r") => livery(-0.82, 0.76, -0.36, centre, true),
        // and along the sides behind them, the wings and the quarters (no roundel)
        ("rally", "side_l") => livery(0.835, -0.36, -1.4, centre, false),
        ("rally", "side_r") => livery(-0.835, -0.36, -1.4, centre, false),
        ("rally", "wing_l") => livery(0.85, 1.91, 1.01, centre, false),
        ("rally", "wing_r") => livery(-0.85, 1.91, 1.01, centre, false),
        // mud flaps behind each wheel, hanging under the wings and the quarters
        ("rally", "quarter_l" | "quarter_r") => {
            let s = if part == "quarter_l" { 1.0 } else { -1.0 };
            let mut v = livery(s * 0.85, -1.4, -1.9, centre, false);
            v.push(boxed([s * 0.74, -0.27, -1.6], [0.2, 0.26, 0.012], hex(PIN)));
            v
        }
        _ => return None,
    })
}

/// A side's livery at `x` (its outer face) over the span `z1` to `z0` of a panel, `centre` its
/// middle against the chassis's: the band and the pin stripe, and with `roundel` the roundel and
/// the number on it.
fn livery(x: f32, z1: f32, z0: f32, centre: Vec3, roundel: bool) -> Vec<Vis> {
    let s = x.signum();
    let out = |d: f32| x + s * d;
    let boxed = |at: [f32; 3], size: [f32; 3], colour: &str| Vis {
        kind: "box",
        dims: [size[0] / 2.0, size[1] / 2.0, size[2] / 2.0],
        at: Vec3::from(at) - centre,
        rot: Quat::IDENTITY,
        colour: json!({ "hex": colour }),
    };
    let (zm, len) = ((z0 + z1) / 2.0, (z1 - z0).abs());
    let mut v = vec![
        boxed([out(0.003), -0.075, zm], [0.006, 0.13, len], BAND),
        boxed([out(0.004), 0.004, zm], [0.006, 0.022, len], PIN),
    ];
    if roundel {
        let disc = |r: f32, d: f32, colour: &str| Vis {
            kind: "cyl",
            dims: [0.003, r, 0.0],
            at: Vec3::new(out(d), 0.14, 0.32) - centre,
            rot: Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
            colour: json!({ "hex": colour }),
        };
        v.push(disc(0.125, 0.004, INK));
        v.push(disc(0.11, 0.008, ROUNDEL));
        // the number, two digits of seven bars each read from outside: toward the tail is the
        // reader's right on the left side, toward the nose on the right
        let right = -s;
        let (h, w, t) = (0.12f32, 0.06f32, 0.014f32);
        for (k, &d) in NUMBER.iter().enumerate() {
            let cz = 0.32 + right * (k as f32 - 0.5) * (w + 0.03);
            // (a, b, c, d, e, f, g): top, top right, bottom right, bottom, bottom left, top
            // left, middle
            let on: [bool; 7] = match d {
                0 => [true, true, true, true, true, true, false],
                1 => [false, true, true, false, false, false, false],
                2 => [true, true, false, true, true, false, true],
                3 => [true, true, true, true, false, false, true],
                4 => [false, true, true, false, false, true, true],
                5 => [true, false, true, true, false, true, true],
                6 => [true, false, true, true, true, true, true],
                7 => [true, true, true, false, false, false, false],
                8 => [true; 7],
                _ => [true, true, true, true, false, true, true],
            };
            let bars: [([f32; 2], [f32; 2]); 7] = [
                ([0.0, h / 2.0], [w, t]),
                ([w / 2.0, h / 4.0], [t, h / 2.0]),
                ([w / 2.0, -h / 4.0], [t, h / 2.0]),
                ([0.0, -h / 2.0], [w, t]),
                ([-w / 2.0, -h / 4.0], [t, h / 2.0]),
                ([-w / 2.0, h / 4.0], [t, h / 2.0]),
                ([0.0, 0.0], [w, t]),
            ];
            for (i, &(at, size)) in bars.iter().enumerate() {
                if on[i] {
                    v.push(boxed(
                        [out(0.012), 0.14 + at[1], cz + right * at[0]],
                        [0.004, size[1], size[0]],
                        INK,
                    ));
                }
            }
        }
    }
    v
}
