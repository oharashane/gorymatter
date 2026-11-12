//! Paint that shows (D-156; the owner, 2026-11-11: "let's also make sure the color changes are
//! working (it felt like the 18 wheeler and track car and maybe the rally car and maybe others
//! mostly kept a standard color, not new ones").
//!
//! A paint of the player's own (a dealership's or the pit garage's build, the auto shop's repaint,
//! the pit garage's ready cars) goes on a car's paint panels by id (`Game::spawn_vehicle`'s
//! `PAINTED`), on the panels its body is in by colour (`body_colours`), on the trailer's box (its
//! chassis, `chassis_painted`), and on every drawn piece that is in the colour the car comes in
//! (`stock`): the track car's frame tubes, the e-bike's frame. Glass, tyres, chrome, lamps and black
//! trim keep theirs, as do the deliberate second tones (the police car's white, the lowrider's top,
//! the restyled cars' bands, the rally car's livery).

/// The colour names a model's body panels are in, in its file: a paint of its own goes on them.
/// Most are maroon or olive; the 18-wheeler's cab is navy, the trailer's box and skirts white
/// (concrete), the hatch yellow, the tuk tuk and the e-bike teal.
pub(crate) fn body_colours(model: &str) -> &'static [&'static str] {
    match model {
        "semi" => &["navy"],
        "trailer" => &["concrete"],
        "hatch" => &["yellow"],
        "tuktuk" | "ebike" => &["teal"],
        _ => &["olive", "maroon"],
    }
}

/// Whether a model's chassis box is drawn in its paint: the trailer's, which is its box. (The
/// motorbike's frame is hidden inside its fairings since D-151, which are drawn in its paint.)
pub(crate) fn chassis_painted(model: &str) -> bool {
    model == "trailer"
}

/// The hex colours a model comes in, whose drawn pieces take a paint of its own instead: the track
/// car's green (its tubes), the e-bike's pearl frame and front carrier (D-151) and its teal guard,
/// every car's own colour that is a hex.
pub(crate) fn stock(model: &str) -> Vec<String> {
    match model {
        "ebike" => vec![
            crate::retro::PEARL.to_string(),
            crate::ebike::BIKE_TEAL.to_string(),
        ],
        m => crate::fastcars::paint_of(m)
            .filter(|p| p.starts_with('#'))
            .into_iter()
            .collect(),
    }
}
