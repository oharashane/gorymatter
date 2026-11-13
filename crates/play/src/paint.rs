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

use super::*;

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

/// The factory's metal paints (D-164; the owner, 2026-11-12: "allow gold and silver paint when
/// getting cars directly from factory"): each one's paint as a car keeps it, the colour its painted
/// panels are drawn in, and how the page draws that metal (`metal` in the colour: its reflections at
/// full resolution, the same colour flat below it).
pub(crate) const METALS: [(&str, &str, &str); 2] = [
    ("metal:gold", "#cdbb8e", "gold"),
    ("metal:silver", "#c8ccd2", "silver"),
];

/// A metal paint's colour and how the page draws it.
pub(crate) fn metal(paint: &str) -> Option<(&'static str, &'static str)> {
    METALS.iter().find(|m| m.0 == paint).map(|m| (m.1, m.2))
}

/// The colour a paint is drawn in: a colour of the player's own, or a metal paint's.
pub(crate) fn hex_of(paint: &str) -> Option<String> {
    crate::shop::clean_paint(paint).or_else(|| metal(paint).map(|m| m.0.to_string()))
}

impl Game {
    /// For pictures and the frame time (D-164), `PLAY_METAL_DEMO=n[:1]`: at the start, the first `n`
    /// cars standing in the car lot made again in gold and silver metal, turn about (silver first with
    /// `:1`).
    pub(crate) fn metal_demo(&mut self) {
        static DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if self.tick % 30 != 3 || DONE.load(std::sync::atomic::Ordering::Relaxed) {
            return;
        }
        // (`n:1` starts the turns with silver)
        let Some((n, first)) = std::env::var("PLAY_METAL_DEMO").ok().and_then(|v| {
            let mut it = v.split(':');
            let n = it.next()?.parse::<usize>().ok()?;
            Some((
                n,
                it.next().and_then(|f| f.parse::<usize>().ok()).unwrap_or(0),
            ))
        }) else {
            return;
        };
        let slots: Vec<usize> = self
            .lot_slots()
            .into_iter()
            .filter(|&s| self.vehs[s].model != "cyber" && self.vehs[s].file.kind != "bike")
            .take(n)
            .collect();
        if slots.is_empty() {
            return;
        }
        DONE.store(true, std::sync::atomic::Ordering::Relaxed);
        for (k, slot) in slots.into_iter().enumerate() {
            let paint = METALS[(k + first) % METALS.len()].0;
            let model = self.vehs[slot].model;
            match self.rebuild_vehicle(slot, Some(paint.to_string())) {
                Ok(()) => println!("play: the {model} in the lot made again in {paint}"),
                Err(e) => eprintln!("play: the metal demo: {e}"),
            }
        }
    }
}
