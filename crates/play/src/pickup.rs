//! The pickup's drawing (D-118; the owner: "toyota hilux pickup (not fast, but nearly
//! indestructible)"). Its body is `vehicles/pickup.toml`; what it is drawn with that its physics
//! does not have (`dress`): its bull bar's tubes over the bar's one box (which is not drawn), its
//! tail lamps up the bed's back corners, and the black arch ahead of each back wheel between the
//! sill and the bed's side.

use super::*;

/// The bull bar's tubes' radius (m) and colour.
const BAR_R: f32 = 0.03;

pub(crate) fn dress(model: &str, part: &str, centre: Vec3, veh: usize) -> Option<Vec<Vis>> {
    if model != "pickup" {
        return None;
    }
    let tube = |a: [f32; 3], b: [f32; 3]| {
        let (a, b) = (Vec3::from(a), Vec3::from(b));
        let d = b - a;
        Vis {
            kind: "cyl",
            dims: [d.length() / 2.0, BAR_R, 0.0],
            at: (a + b) / 2.0 - centre,
            rot: Quat::from_rotation_arc(Vec3::Y, d.normalize()),
            colour: json!({"p": 6}),
        }
    };
    let boxed = |at: [f32; 3], size: [f32; 3], colour: Value| Vis {
        kind: "box",
        dims: [size[0] / 2.0, size[1] / 2.0, size[2] / 2.0],
        at: Vec3::from(at) - centre,
        rot: Quat::IDENTITY,
        colour,
    };
    Some(match part {
        // the bar: a low rail across, two uprights, a hoop over the grille, its ends swept back
        // to the wings, and two struts back to the frame's front end
        "bull_bar" => {
            let mut v = vec![
                tube([-0.66, 0.03, 2.56], [0.66, 0.03, 2.56]),
                tube([-0.42, 0.48, 2.58], [0.42, 0.48, 2.58]),
            ];
            for s in [1.0f32, -1.0] {
                v.push(tube([s * 0.42, -0.06, 2.58], [s * 0.42, 0.5, 2.58]));
                v.push(tube([s * 0.42, 0.3, 2.58], [s * 0.66, 0.24, 2.52]));
                v.push(tube([s * 0.66, 0.03, 2.56], [s * 0.66, 0.26, 2.52]));
                v.push(tube([s * 0.3, -0.02, 2.56], [s * 0.3, -0.02, 2.33]));
            }
            v
        }
        "bed_l" | "bed_r" => {
            let x = if part == "bed_l" { 0.79 } else { -0.79 };
            vec![
                boxed(
                    [x, 0.58, -2.317],
                    [0.06, 0.26, 0.012],
                    json!({"lamp": "tail", "veh": veh}),
                ),
                boxed([x, 0.205, -0.81], [0.05, 0.25, 0.34], json!({"p": 6})),
            ]
        }
        _ => return None,
    })
}
