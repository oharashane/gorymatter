//! The everyday cars' retro-futuristic look (D-144): the jeeps, the sedan, the police car, the
//! pickup and the dually as 1985 to 1995 drew the 2030s. The owner: "let's also give the existing
//! cars (jeeps, sedans, police cars, trucks) a retro futuristic touch up, can still tell what they
//! were, but a new style (what ppl in the 80s/90s would think the 2030s would look like)"; and, of
//! the bolder of two proposals, "C full bolder look, minus wheel covers", "and jeeps have to have
//! black wheels".
//!
//! What is physical is in their files (`vehicles/`): wedge noses (the bonnets and wings sloped down
//! to a slit of lamps over a shallow grille; the v2's sheet bonnet is as it was), raked screens,
//! the sedan's and the police car's tail fins and wing, the jeeps' wind wings and wings (their
//! smoked targa roofs taken off by D-153), the pickups' buttresses from cab to bed and wings, the pickup's bull bar gone. Each
//! file weighs what it did, its centre of mass where it was. Here is what is drawn:
//!
//! - **Paint** (`paint`, `town_paint`): unpainted, the jeep is burnt orange, the v2 deep teal, the
//!   pickup and a sedan pearl white, the dually gunmetal; a town sedan's own paint is one of the
//!   five of this look (the page's `retro0` to `retro4`). The police car stays black and white. A
//!   paint from the shop goes on as it did.
//! - **A second tone** (`colour`): bumpers and wings in the band's tone; the jeeps' fenders and the
//!   pickup's sills and skirts gunmetal; the dually's flares, steps, rear fenders and plow burnt
//!   orange; the fins and the buttresses in the car's own paint (`BODY`).
//! - **Smoked glass** (`smoked`, `canopy`): every pane of theirs but the windscreen the driver
//!   looks through; and the canopy, the sedan's roof and the pickups' roofs and rear pillars, drawn
//!   as smoked glass on the steel bodies they are (each keeps its id, its weld and its crush: the
//!   monster truck still flattens a sedan's roof, a head still sits under it).
//! - **Dress** (`dress`): a lower band and the accent stripe along the sides, a second stripe in
//!   the other accent under it where the stripe does not glow; lamp bars across the nose and the
//!   tail that wrap round the corners; lamp strips up the fins' trailing edges; louvres over the
//!   rear glass; the jeep's matt black bonnet panel; the trucks' lamp strip over the screen; an
//!   aerial. None of it is a body and none of it is a light of its own: the lamp bars are lamp
//!   parts, lit as a car's lamps are.
//! - **Wheels** (the owner, of the first pictures' white discs: "im not sure i like the wheels
//!   actually, i actually prefer the black wheels, unless you add wheels that match the color of
//!   the car for some of the cars?"): the sedan's under a smooth cover in the car's own paint
//!   (`BODY`); every other's black, the jeeps' spares too.
//! - **Glow** (the owner: "glowing accent stripes sounds fun, not on all cars, but some of
//!   them"): the police car's cyan stripe, the v2's magenta one and the dually's orange band are
//!   drawn unlit, in their full colour whatever the light (the page's `glow`), so they glow at
//!   night. No light is cast and none is counted: they are boxes in the batch the lamps are in.

use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The six restyled, in the order their pictures are taken.
pub(crate) const MODELS: [&str; 6] = ["jeep", "jeep2", "sedan", "police", "pickup", "dually"];

/// The look's colours: the body tones and the two accents.
pub(crate) const PEARL: &str = "#e9e6dc";
pub(crate) const GUNMETAL: &str = "#3d4149";
pub(crate) const TEAL: &str = "#17605f";
pub(crate) const ORANGE: &str = "#c4521a";
const MAGENTA: &str = "#e0218a";
const CYAN: &str = "#19d3e0";
/// The cars' lower band, darker than the gunmetal a town sedan may be painted.
const CHARCOAL: &str = "#26282e";

/// A model's paint when it is given none: `None` for a model that is not one of the six, and for
/// the police car (black and white, `fastcars::paint_of`).
pub(crate) fn paint(model: &str) -> Option<String> {
    Some(
        match model {
            "jeep" => ORANGE,
            "jeep2" => TEAL,
            "sedan" | "pickup" => PEARL,
            "dually" => GUNMETAL,
            // (the motorbike's tank and fairings, D-151)
            "motorbike" => PEARL,
            _ => return None,
        }
        .to_string(),
    )
}

/// A town car's paint: a sedan's `carN` (the city's five) is this look's `retroN`; a wagon's and
/// a hatch's are the city's as they were.
pub(crate) fn town_paint(model: &str, slot: &str) -> String {
    match (model, slot.strip_prefix("car")) {
        ("sedan", Some(n)) => format!("retro{n}"),
        _ => slot.to_string(),
    }
}

/// What `dress` or `colour` gives a part that is to be in the car's own paint, whatever that is:
/// the key of its colour, which `Game::spawn_vehicle` turns into the paint.
pub(crate) const BODY: &str = "body";

/// A model's accent (its stripe) and its lower band.
fn tones(model: &str) -> (&'static str, &'static str) {
    match model {
        "jeep" => (CYAN, GUNMETAL),
        "jeep2" => (MAGENTA, GUNMETAL),
        "sedan" => (MAGENTA, CHARCOAL),
        "police" => (CYAN, CHARCOAL),
        "pickup" => (MAGENTA, GUNMETAL),
        _ => (CYAN, ORANGE),
    }
}

/// Whether a model's accent stripe glows (the dually's: its band).
fn glows(model: &str) -> bool {
    matches!(model, "police" | "jeep2" | "dually")
}

/// What a part of one of the six is drawn in whatever its paint: its second tone, or its own paint.
pub(crate) fn colour(model: &str, part: &str) -> Option<Value> {
    let hex = |h: &str| Some(json!({ "hex": h }));
    match (model, part) {
        // the tail fins and the pickups' buttresses in the car's own paint
        ("sedan" | "police", "fin_l" | "fin_r") | ("pickup" | "dually", "sail_l" | "sail_r") => {
            Some(json!({ BODY: true }))
        }
        // the bumpers and the wing in the band's tone
        ("jeep" | "jeep2" | "pickup", "front_bumper" | "rear_bumper" | "wing") => hex(GUNMETAL),
        ("sedan" | "police" | "dually", "front_bumper" | "rear_bumper" | "wing") => hex(CHARCOAL),
        ("jeep" | "jeep2", p) if p.starts_with("fender_") => hex(GUNMETAL),
        ("pickup", p) if p.starts_with("sill_") || p.starts_with("skirt_") => hex(GUNMETAL),
        ("pickup", "pillar_fl" | "pillar_fr") => Some(json!({"p": 6})),
        ("dually", p)
            if ["flare_", "step_", "fender_", "plow_l", "plow_r"]
                .iter()
                .any(|q| p.starts_with(q)) =>
        {
            hex(ORANGE)
        }
        _ => None,
    }
}

/// Whether a body of a model is drawn by its dress alone, its own box hidden: the motorbike's
/// frame and head lamp, inside its fairing (D-151).
pub(crate) fn hides(model: &str, chassis: bool, headlight: bool) -> bool {
    model == "motorbike" && (chassis || headlight)
}

/// The motorbike as an 80s or 90s concept bike (D-151; the owner: "the motorcycle needs updating,
/// some retro futurism"), drawn on the bodies it had: on its frame (`chassis`, its own box hidden)
/// a wedge of a nose fairing with a slit of a head lamp across its face and a smoked screen over
/// it, side fairings with the two stripes, the engine's block under them, a tail cowl over the
/// back wheel with a lamp bar across its end, the forks, the swing arm and the exhaust. Its tank
/// is in its paint (pearl unless painted), as the fairings are; its wheels black.
fn motorbike(part: &str, centre: Vec3, veh: usize) -> Vec<Vis> {
    if part != "chassis" {
        return Vec::new();
    }
    let hex = |h: &str| json!({ "hex": h });
    let body = || json!({ BODY: true });
    let lamp = |kind: &str| json!({"lamp": kind, "veh": veh});
    let boxed = |at: [f32; 3], size: [f32; 3], colour: Value| Vis {
        kind: "box",
        dims: [size[0] / 2.0, size[1] / 2.0, size[2] / 2.0],
        at: Vec3::from(at) - centre,
        rot: Quat::IDENTITY,
        colour,
    };
    // a box turned `deg` about the bike's crosswise axis (positive: its front end down), with
    // whatever sits on it at `on` in its own frame
    let turned = |at: [f32; 3], deg: f32, on: [f32; 3], size: [f32; 3], colour: Value| {
        let rot = Quat::from_rotation_x(-deg.to_radians());
        Vis {
            kind: "box",
            dims: [size[0] / 2.0, size[1] / 2.0, size[2] / 2.0],
            at: Vec3::from(at) + rot * Vec3::from(on) - centre,
            rot,
            colour,
        }
    };
    let rod = |a: [f32; 3], b: [f32; 3], r: f32, colour: Value| {
        let (a, b) = (Vec3::from(a), Vec3::from(b));
        let d = b - a;
        Vis {
            kind: "cyl",
            dims: [d.length() / 2.0, r, 0.0],
            at: (a + b) / 2.0 - centre,
            rot: Quat::from_rotation_arc(Vec3::Y, d.normalize()),
            colour,
        }
    };
    let nose = [0.0, 0.28, 0.58];
    let tail = [0.0, 0.3, -0.62];
    let mut v = vec![
        // the nose: a wedge, its face raked back 20 degrees, the head lamp a slit across it
        turned(nose, -20.0, [0.0; 3], [0.34, 0.26, 0.3], body()),
        turned(
            nose,
            -20.0,
            [0.0, 0.0, 0.152],
            [0.3, 0.04, 0.01],
            lamp("head"),
        ),
        turned(
            nose,
            -20.0,
            [0.0, -0.08, 0.152],
            [0.26, 0.05, 0.008],
            hex(GUNMETAL),
        ),
        // its smoked screen, leaning back over it
        turned(
            [0.0, 0.48, 0.52],
            -40.0,
            [0.0; 3],
            [0.32, 0.26, 0.012],
            json!({"p": 9, "glass": "tinted"}),
        ),
        // the engine's block, gunmetal, under all of it
        boxed([0.0, -0.09, 0.02], [0.24, 0.2, 0.72], hex(GUNMETAL)),
        // the tail cowl over the back wheel, rising to its end, a lamp bar across the end
        turned(tail, 10.0, [0.0; 3], [0.22, 0.11, 0.4], body()),
        turned(
            tail,
            10.0,
            [0.0, 0.0, -0.201],
            [0.2, 0.035, 0.01],
            lamp("tail"),
        ),
        // the exhaust, low on the right
        rod(
            [-0.14, -0.12, -0.05],
            [-0.14, -0.02, -0.66],
            0.04,
            hex(CHARCOAL),
        ),
    ];
    for s in [1.0f32, -1.0] {
        // the side fairings, the stripes along them (cyan under magenta)
        v.push(boxed([s * 0.16, 0.12, 0.2], [0.03, 0.2, 0.7], body()));
        v.push(boxed([s * 0.177, 0.15, 0.2], [0.006, 0.02, 0.7], hex(CYAN)));
        v.push(boxed(
            [s * 0.177, 0.18, 0.2],
            [0.006, 0.02, 0.7],
            hex(MAGENTA),
        ));
        // the forks and the swing arm
        v.push(rod(
            [s * 0.09, 0.32, 0.6],
            [s * 0.09, -0.1, 0.725],
            0.022,
            hex(CHARCOAL),
        ));
        v.push(rod(
            [s * 0.08, -0.1, -0.25],
            [s * 0.08, -0.12, -0.725],
            0.025,
            hex(GUNMETAL),
        ));
    }
    v
}

/// Whether a glass panel of one of the six is smoked: every pane but the windscreen.
pub(crate) fn smoked(model: &str, part: &str) -> bool {
    MODELS.contains(&model) && part != "windscreen"
}

/// Whether a steel panel of one of the six is drawn as smoked glass: the canopy, the sedan's roof
/// and the pickups' roofs and rear pillars. The police car's roof stays white under its bar.
pub(crate) fn canopy(model: &str, part: &str) -> bool {
    match model {
        "sedan" => part == "roof",
        "pickup" | "dually" => matches!(part, "roof" | "pillar_rl" | "pillar_rr"),
        _ => false,
    }
}

/// A stripe along a side: its foot and top, and its colour.
type Strip = (f32, f32, Value);

/// What `part` of one of the six (its middle `centre` against the chassis's) is drawn with beyond
/// its box; `None` for any other model. Positions are against the chassis's centre, as in the
/// files, but a tilted panel's (`own`), which are in the panel's own frame.
pub(crate) fn dress(model: &str, part: &str, centre: Vec3, veh: usize) -> Option<Vec<Vis>> {
    if model == "motorbike" {
        return Some(motorbike(part, centre, veh));
    }
    if !MODELS.contains(&model) {
        return None;
    }
    let (accent, band) = tones(model);
    let lit = glows(model);
    let hex = |h: &str| json!({ "hex": h });
    let glow = |h: &str| json!({ "glow": h });
    let black = || json!({"p": 6});
    let body = || json!({ BODY: true });
    let lamp = |kind: &str| json!({"lamp": kind, "veh": veh});
    // (carscale's measure: drawn at the car's scale, `PLAY_CAR_SCALE`)
    let k = gmat::vehicle::car_scale(model).unwrap_or(1.0);
    let boxed = |at: [f32; 3], size: [f32; 3], colour: Value| Vis {
        kind: "box",
        dims: [size[0] * k / 2.0, size[1] * k / 2.0, size[2] * k / 2.0],
        at: Vec3::from(at) * k - centre,
        rot: Quat::IDENTITY,
        colour,
    };
    // (in the part's own frame: a tilted panel's)
    let own = |at: [f32; 3], size: [f32; 3], colour: Value| Vis {
        kind: "box",
        dims: [size[0] * k / 2.0, size[1] * k / 2.0, size[2] * k / 2.0],
        at: Vec3::from(at) * k,
        rot: Quat::IDENTITY,
        colour,
    };
    // a thin rod from a to b: an aerial
    let rod = |a: [f32; 3], b: [f32; 3]| {
        let (a, b) = (Vec3::from(a) * k, Vec3::from(b) * k);
        let d = b - a;
        Vis {
            kind: "cyl",
            dims: [d.length() / 2.0, 0.007, 0.0],
            at: (a + b) / 2.0 - centre,
            rot: Quat::from_rotation_arc(Vec3::Y, d.normalize()),
            colour: json!({"p": 6}),
        }
    };
    // a disc facing back, its middle at `at`: a spare tyre
    let round = |at: [f32; 3], r: f32, thick: f32, colour: Value| Vis {
        kind: "cyl",
        dims: [thick / 2.0, r, 0.0],
        at: Vec3::from(at) - centre,
        rot: Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
        colour,
    };
    let mut v: Vec<Vis> = Vec::new();
    // the wheels: the sedan's under a smooth cover in the car's own paint on each face (the
    // wheel's own frame: the axle along y), a black cap at its middle; the others' black
    if part == "wheel" {
        if model == "sedan" {
            let (w, r) = (0.2, 0.32);
            for s in [1.0f32, -1.0] {
                for (out, radius, thick, colour) in [
                    (0.003, 0.74 * r, 0.006, body()),
                    (0.008, 0.16 * r, 0.012, black()),
                ] {
                    v.push(Vis {
                        kind: "cyl",
                        dims: [thick / 2.0, radius, 0.0],
                        at: Vec3::new(0.0, s * (w / 2.0 + out), 0.0),
                        rot: Quat::IDENTITY,
                        colour,
                    });
                }
            }
        }
        return Some(v);
    }
    let (left, s) = match part.strip_suffix('r') {
        Some(stem) if part.contains('_') => (format!("{stem}l"), -1.0f32),
        _ => (part.to_string(), 1.0),
    };
    // the sides' stripes, foot to top: the band in the second tone, then (where the accent does
    // not glow) a second stripe in the other accent, then the accent; `y` their bounds on the
    // car's flank, bottom to top: the band's foot, its top, the second stripe's (or the accent's)
    // foot, the second's top, the accent's foot and top
    let second = if accent == CYAN { MAGENTA } else { CYAN };
    let strips = |band_y: Option<[f32; 2]>, y: [f32; 4]| -> Vec<Strip> {
        let mut out = Vec::new();
        if let Some(b) = band_y {
            // (the dually's band glows)
            out.push((
                b[0],
                b[1],
                if model == "dually" {
                    glow(band)
                } else {
                    hex(band)
                },
            ));
        }
        if lit {
            out.push((
                y[0],
                y[3],
                if model == "dually" {
                    hex(accent)
                } else {
                    glow(accent)
                },
            ));
        } else {
            out.push((y[0], y[1], hex(second)));
            out.push((y[2], y[3], hex(accent)));
        }
        out
    };
    // on a side whose outer face is at x, from z[0] to z[1]
    let flank = |v: &mut Vec<Vis>, x: f32, z: [f32; 2], list: Vec<Strip>| {
        for (y0, y1, colour) in list {
            v.push(boxed(
                [s * (x + 0.002), (y0 + y1) / 2.0, (z[0] + z[1]) / 2.0],
                [0.012, y1 - y0, z[1] - z[0]],
                colour,
            ));
        }
    };
    // on a sloped wing, in its own frame, its outer face at x, along its whole length
    let sloped = |v: &mut Vec<Vis>, x: f32, len: f32, list: Vec<Strip>| {
        for (y0, y1, colour) in list {
            v.push(own(
                [s * (x + 0.002), (y0 + y1) / 2.0, 0.0],
                [0.012, y1 - y0, len],
                colour,
            ));
        }
    };
    // louvres over a rear glass that stands upright: `n` slats from y0 up, `gap` apart
    let louvres = |v: &mut Vec<Vis>, width: f32, z: f32, y0: f32, gap: f32, n: usize| {
        for i in 0..n {
            v.push(boxed(
                [0.0, y0 + gap * i as f32, z],
                [width, 0.06, 0.024],
                black(),
            ));
        }
    };
    // (the sedan's and the police car's: the police car's single glowing stripe sits where the
    // sedan's two are)
    let car_low = Some([-0.155, if lit { 0.07 } else { 0.05 }]);
    let car_y = if lit {
        [0.085, 0.0, 0.0, 0.12]
    } else {
        [0.06, 0.09, 0.095, 0.13]
    };
    match (model, left.as_str()) {
        // ---- the sedan and the police car ----
        ("sedan" | "police", "side_l" | "door_l" | "quarter_l") => {
            let z = match left.as_str() {
                "side_l" => [-1.2, 0.05],
                "door_l" => [0.075, 1.175],
                _ => [-2.15, -1.2],
            };
            flank(&mut v, 0.86, z, strips(car_low, car_y));
            // a door mirror, small and black, at the glass's foot
            if left == "door_l" {
                v.push(boxed([s * 0.915, 0.345, 1.06], [0.11, 0.07, 0.05], black()));
            }
            if left == "quarter_l" && (model == "police" || s < 0.0) {
                v.push(rod([s * 0.83, 0.29, -1.5], [s * 0.83, 1.1, -1.74]));
            }
        }
        // the sloped wings: the same stripes, met at the door's edge (0.1135 m lower in the
        // wing's frame, the band down to its foot)
        ("sedan" | "police", "wing_l") => {
            let low = car_low.map(|b| [-0.18, b[1] - 0.1135]);
            let y = car_y.map(|y| y - 0.1135);
            sloped(&mut v, 0.03, 0.958, strips(low, y));
        }
        // the nose's lamp bar, wrapped round onto the wings
        ("sedan" | "police", "headlight_l") => {
            v.push(boxed(
                [s * 0.862, 0.165, 2.0],
                [0.012, 0.045, 0.28],
                lamp("head"),
            ));
        }
        // one tail lamp bar across the tail, wrapped round onto the quarters
        ("sedan" | "police", "tail") => {
            v.push(boxed([0.0, 0.215, -2.146], [1.5, 0.06, 0.02], lamp("tail")));
            for x in [0.862f32, -0.862] {
                v.push(boxed([x, 0.215, -2.03], [0.012, 0.06, 0.25], lamp("tail")));
            }
        }
        // a fin's trailing edge is a tail lamp
        ("sedan" | "police", "fin_l") => {
            v.push(own([0.0, 0.0, -0.214], [0.045, 0.44, 0.012], lamp("tail")));
        }
        // louvres over the raked rear glass, lying on it
        ("sedan" | "police", "rear_windscreen") => {
            for i in 0..5 {
                v.push(own(
                    [0.0, -0.2 + 0.1 * i as f32, -0.034],
                    [1.46, 0.06, 0.024],
                    black(),
                ));
            }
        }
        // the raked pillars' feet: black, from each pillar to its side glass's edge
        ("sedan" | "police", "pillar_fl" | "pillar_rl") => {
            let back = if left == "pillar_fl" { -1.0 } else { 1.0 };
            v.push(own(
                [s * 0.03, 0.0, back * 0.09],
                [0.03, 0.5177, 0.11],
                black(),
            ));
        }
        // the police car's bar: red over its left half, blue over its right, flashing while its
        // lights are on (D-29)
        ("police", "lightbar") => {
            for (x, tone) in [(0.335f32, "r"), (-0.335, "b")] {
                v.push(boxed(
                    [x, 0.915, -0.18],
                    [0.61, 0.1, 0.31],
                    json!({"flasher": tone, "veh": veh}),
                ));
            }
        }
        // ---- the jeeps ----
        ("jeep" | "jeep2", "side_l") => {
            let y = if lit {
                [0.415, 0.0, 0.0, 0.445]
            } else {
                [0.408, 0.435, 0.44, 0.47]
            };
            flank(&mut v, 0.58, [-1.24, 0.4], strips(Some([0.17, 0.4]), y));
            // the tail lamps wrapped round onto the sides
            v.push(boxed(
                [s * 0.582, 0.645, -1.12],
                [0.012, 0.045, 0.24],
                lamp("tail"),
            ));
            if s < 0.0 {
                v.push(rod([-0.55, 0.67, -1.12], [-0.55, 1.55, -1.3]));
            }
        }
        // the first jeep's sloped bonnet sides (its engine's box): the band, the stripes and the
        // ends of the nose's lamp bar
        ("jeep", "engine") => {
            for x in [1.0f32, -1.0] {
                v.push(own(
                    [x * 0.4765, -0.04, 0.0],
                    [0.011, 0.22, 0.95],
                    hex(band),
                ));
                v.push(own(
                    [x * 0.477, 0.0835, -0.13],
                    [0.012, 0.025, 0.69],
                    hex(second),
                ));
                v.push(own(
                    [x * 0.477, 0.111, -0.13],
                    [0.012, 0.03, 0.69],
                    hex(accent),
                ));
                v.push(own(
                    [x * 0.4795, 0.1, 0.345],
                    [0.012, 0.045, 0.26],
                    lamp("head"),
                ));
            }
        }
        // its raked grille: the lamp bar across its top, slots under it
        ("jeep", "grille") => {
            v.push(own([0.0, 0.105, 0.032], [1.0, 0.045, 0.012], lamp("head")));
            for y in [0.03f32, -0.03, -0.09] {
                v.push(own([0.0, y, 0.031], [0.84, 0.03, 0.01], black()));
            }
        }
        // a matt black panel down the middle of its bonnet
        ("jeep", "bonnet_front" | "bonnet_rear") => {
            v.push(own([0.0, 0.027, 0.0], [0.62, 0.004, 0.503], black()));
        }
        // the v2's grille: slots under its own slit lamps, the lamps' ends round its corners
        ("jeep2", "grille") => {
            for y in [0.33f32, 0.26, 0.19] {
                v.push(boxed([0.0, y, 1.613], [0.84, 0.03, 0.01], black()));
            }
            for x in [0.503f32, -0.503] {
                v.push(boxed([x, 0.42, 1.585], [0.012, 0.05, 0.05], lamp("head")));
            }
        }
        // their tail lamps: a strip each side of the spare, along the tailgate's top
        ("jeep" | "jeep2", "tailgate") => {
            for x in [0.43f32, -0.43] {
                v.push(boxed([x, 0.645, -1.305], [0.24, 0.045, 0.02], lamp("tail")));
            }
        }
        // (no lamp bar along the targa roof's leading edge since D-153, nor the roof: the owner, "the
        // top bar of the windshield is right in the view of the driver blocking driving, maybe we
        // just remove the top bar?"; it crossed the driver's view 3.5 to 9 degrees down, the whole
        // width)
        // the v2's spare: a tyre, round, black, on the box that is its body
        ("jeep2", "spare") => v.push(round([0.0, 0.5, -1.41], 0.31, 0.2, black())),
        // ---- the pickup ----
        ("pickup", "door_l" | "side_l" | "bed_l") => {
            let (x, z, low) = match left.as_str() {
                "door_l" => (0.86, [-0.2, 0.92], Some([0.1, 0.3])),
                "side_l" => (0.86, [-0.52, -0.2], Some([0.1, 0.3])),
                _ => (0.815, [-2.31, -0.61], None),
            };
            flank(&mut v, x, z, strips(low, [0.31, 0.34, 0.345, 0.385]));
            if left == "bed_l" {
                // the tail lamps wrapped round onto the bed's sides
                v.push(boxed(
                    [s * 0.817, 0.7, -2.17],
                    [0.012, 0.05, 0.28],
                    lamp("tail"),
                ));
            }
        }
        ("pickup", "wing_l") => {
            sloped(
                &mut v,
                0.03,
                1.312,
                strips(Some([-0.22, -0.108]), [-0.098, -0.068, -0.063, -0.023]),
            );
        }
        ("pickup", "headlight_l") => {
            v.push(boxed(
                [s * 0.852, 0.415, 2.25],
                [0.012, 0.05, 0.3],
                lamp("head"),
            ));
        }
        ("pickup", "tailgate") => {
            v.push(boxed([0.0, 0.7, -2.316], [1.5, 0.05, 0.012], lamp("tail")));
        }
        // the wing's posts
        ("pickup", "wing") => {
            for x in [0.6f32, -0.6] {
                v.push(boxed([x, 0.795, -2.27], [0.04, 0.09, 0.06], hex(band)));
            }
        }
        // the lamp strip over the screen, in its black housing, and the aerial
        ("pickup", "roof") => {
            v.push(boxed([0.0, 1.262, 0.69], [1.3, 0.065, 0.12], black()));
            v.push(boxed([0.0, 1.262, 0.755], [1.2, 0.04, 0.02], lamp("head")));
            v.push(rod([-0.72, 1.23, -0.3], [-0.72, 1.95, -0.5]));
        }
        ("pickup", "rear_windscreen") => louvres(&mut v, 1.18, -0.562, 0.74, 0.11, 4),
        // ---- the dually ----
        ("dually", "door_l" | "door_rl" | "bed_l") => {
            let (x, z, low) = match left.as_str() {
                "door_l" => (1.035, [0.28, 1.42], [0.05, 0.4]),
                "door_rl" => (1.035, [-0.9, 0.24], [0.05, 0.4]),
                _ => (1.205, [-3.43, -0.98], [0.3, 0.4]),
            };
            flank(&mut v, x, z, strips(Some(low), [0.42, 0.0, 0.0, 0.45]));
            // its tail lamps, tall, on the bed sides' back ends (D-64)
            if left == "bed_l" {
                v.push(boxed(
                    [s * 1.17, 0.68, -3.442],
                    [0.1, 0.28, 0.02],
                    lamp("tail"),
                ));
            }
        }
        // the sloped wings, in their own frames: the band and the stripe as the doors' at the
        // back end
        ("dually", "wing_l") => {
            sloped(
                &mut v,
                0.035,
                1.72,
                strips(Some([-0.25, -0.13]), [-0.11, 0.0, 0.0, -0.08]),
            );
        }
        ("dually", "headlight_l") => {
            v.push(boxed(
                [s * 1.027, 0.52, 3.04],
                [0.012, 0.05, 0.22],
                lamp("head"),
            ));
        }
        ("dually", "tailgate") => {
            v.push(boxed([0.0, 0.84, -3.446], [2.2, 0.05, 0.012], lamp("tail")));
        }
        ("dually", "wing") => {
            for x in [0.8f32, -0.8] {
                v.push(boxed([x, 0.97, -3.35], [0.05, 0.12, 0.06], black()));
            }
        }
        ("dually", "roof") => {
            v.push(boxed([0.0, 1.478, 1.27], [1.7, 0.075, 0.14], black()));
            v.push(boxed([0.0, 1.478, 1.345], [1.6, 0.045, 0.02], lamp("head")));
            v.push(rod([-0.9, 1.44, -0.5], [-0.9, 2.3, -0.75]));
        }
        ("dually", "rear_windscreen") => louvres(&mut v, 1.8, -0.962, 0.92, 0.12, 4),
        _ => {}
    }
    // (the pickup's corner tail lamps and its arches, D-118)
    if let Some(more) = pickup::dress(model, part, centre, veh) {
        v.extend(more);
    }
    Some(v)
}

/// The slot the picture hook's vehicle stands in (`usize::MAX`: none yet).
static DEMO_SLOT: AtomicUsize = AtomicUsize::new(usize::MAX);

impl Game {
    /// For pictures, `PLAY_RETRO_DEMO=x,z,heading[,secs]` (D-144): from three seconds in, each of
    /// the six stands alone at x, z for `secs` (40), then the next in its place, round and round;
    /// the sedan in a town car's paint, the police car in its black and white.
    pub(crate) fn retro_demo(&mut self) {
        let Ok(v) = std::env::var("PLAY_RETRO_DEMO") else {
            return;
        };
        let n: Vec<f32> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
        let (Some(&x), Some(&z), Some(&heading)) = (n.first(), n.get(1), n.get(2)) else {
            return;
        };
        let every = (n.get(3).copied().unwrap_or(40.0) / DT).round() as u64;
        let t0 = (3.0 / DT).round() as u64;
        if self.tick < t0 || (self.tick - t0) % every != 0 {
            return;
        }
        // (`PLAY_RETRO_MODELS=a,b` for others than the six: the bikes', D-151)
        let only: Vec<&'static str> = std::env::var("PLAY_RETRO_MODELS")
            .ok()
            .map(|s| {
                ["ebike", "motorbike"]
                    .into_iter()
                    .chain(MODELS)
                    .filter(|m| s.split(',').any(|w| w.trim() == *m))
                    .collect()
            })
            .unwrap_or_default();
        let models: &[&str] = if only.is_empty() { &MODELS } else { &only };
        let model = models[((self.tick - t0) / every) as usize % models.len()];
        let Ok(mut file) = vehicle::load(&self.root.join(vehicle::model_path(model))) else {
            return;
        };
        tune(&mut file);
        let was = DEMO_SLOT.load(Ordering::Relaxed);
        let group = if was == usize::MAX {
            1 + self.vehs.len() as u32
        } else {
            let group = self.vehs[was].group;
            self.despawn_vehicle(was);
            group
        };
        let paint = match model {
            "sedan" => Some(town_paint(model, "car0")),
            "police" => Some("copblack".to_string()),
            _ => None,
        };
        let at = Vec3::new(x, self.floor_at(x, z, 3.0), z);
        match self.spawn_vehicle(model, file, group, at, heading, false, paint) {
            Ok(slot) => {
                DEMO_SLOT.store(slot, Ordering::Relaxed);
                println!("play: the retro demo: the {model} stands at {x}, {z}");
            }
            Err(e) => eprintln!("play: the retro demo: {e}"),
        }
    }
}
