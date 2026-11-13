//! Each player's colour (D-78). The owner, 2026-11-03: "in multiplayer, each light saber should
//! glow in their own unique color (probably configurable next to their name) and match the
//! color of their name above their head / or would also be cool to tint or glow their player
//! model, but not sure what works best".
//!
//! A player who joins is given the hue farthest from every hue in use, among `CHOICES` hues
//! spread round the wheel but for the zombies' green and the spider's ichor (`AVOID_FROM` to
//! `AVOID_TO` degrees), bright and fairly strong. One may pick another beside their name on the
//! pause screen; it is kept bright enough to read at night (`clamp`). The server keeps it for
//! the player and for their name, so the name brings it back on a later join; everyone is told
//! with the names. It is their blade, their zaps and the zaps' light, their shield, their name
//! over their head and the glowing accents of their body (the page's).
//!
//! Black is kept black: the dark blade (D-90; the owner, 2026-11-04: "black light saber should
//! actually appear black, it can be a black core with a white glow around it, like in
//! mandolorian. and the glow colored lighting effect should be a dark purple glow for black").
//! A pick as dark as `BLACK_BELOW` and nearly grey (`BLACK_GREY`) is `BLACK`; the page draws it as
//! a black core in a white glow, its light a dark purple.

use super::*;

/// The hues not given: the zombies' grey-green and the spider's ichor (degrees).
const AVOID_FROM: f32 = 50.0;
const AVOID_TO: f32 = 165.0;
/// How many hues to choose among, and the saturation and value given.
const CHOICES: usize = 48;
const SAT: f32 = 0.72;
const VAL: f32 = 1.0;
/// The least value a picked colour is kept at (0 to 1).
const BRIGHT: f32 = 0.85;
/// The hue the first to join is given (degrees).
const FIRST: f32 = 198.0;
/// A pick darker than this (value, 0 to 1) and greyer than `BLACK_GREY` (its value times its
/// saturation) is black, the dark blade (D-90).
const BLACK_BELOW: f32 = 0.25;
const BLACK_GREY: f32 = 0.06;
pub(crate) const BLACK: &str = "#000000";

/// A colour as #rrggbb from hue (degrees), saturation and value (0 to 1).
pub(crate) fn hex_hsv(h: f32, s: f32, v: f32) -> String {
    let h = h.rem_euclid(360.0) / 60.0;
    let c = v * s;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    let q = |f: f32| ((f + m).clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", q(r), q(g), q(b))
}

/// Hue (degrees), saturation and value of #rrggbb.
pub(crate) fn hsv_of(hex: &str) -> Option<(f32, f32, f32)> {
    let s = hex.strip_prefix('#')?;
    if s.len() != 6 {
        return None;
    }
    let n = u32::from_str_radix(s, 16).ok()?;
    let (r, g, b) = (
        ((n >> 16) & 255) as f32 / 255.0,
        ((n >> 8) & 255) as f32 / 255.0,
        (n & 255) as f32 / 255.0,
    );
    let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
    let d = hi - lo;
    let h = if d <= 1e-6 {
        0.0
    } else if hi == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if hi == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    Some((h, if hi > 0.0 { d / hi } else { 0.0 }, hi))
}

/// A picked colour kept bright enough to read at night: its hue and saturation as picked, its
/// value at least `BRIGHT`; black, or nearly, kept black: the dark blade. None if not a colour.
pub(crate) fn clamp(hex: &str) -> Option<String> {
    let (h, s, v) = hsv_of(hex.trim())?;
    if v < BLACK_BELOW && v * s < BLACK_GREY {
        return Some(BLACK.to_string());
    }
    Some(hex_hsv(h, s, v.max(BRIGHT)))
}

/// The hues given out, round the wheel but for the avoided stretch, from `FIRST` (the blue the
/// blade was before it had colours) so the first to join gets it.
fn choices() -> impl Iterator<Item = f32> {
    let span = 360.0 - (AVOID_TO - AVOID_FROM);
    (0..CHOICES).map(move |i| {
        let h = (FIRST - AVOID_TO + span * i as f32 / CHOICES as f32) % span;
        (AVOID_TO + h) % 360.0
    })
}

/// The colour for one who joins while `taken` are in use: the hue farthest round the wheel
/// from all of them (the first, with none taken; black and greys have no hue to keep from).
pub(crate) fn distinct(taken: &[String]) -> String {
    let used: Vec<f32> = taken
        .iter()
        .filter_map(|c| {
            hsv_of(c)
                .filter(|q| q.1 > 0.1 && q.2 >= BLACK_BELOW)
                .map(|q| q.0)
        })
        .collect();
    let gap = |h: f32| {
        used.iter()
            .map(|u| {
                let d = (h - u).rem_euclid(360.0);
                d.min(360.0 - d)
            })
            .fold(f32::MAX, f32::min)
    };
    let mut best = (f32::MIN, 0.0);
    for h in choices() {
        let g = gap(h);
        if g > best.0 + 1e-3 {
            best = (g, h);
        }
    }
    hex_hsv(best.1, SAT, VAL)
}

impl Game {
    /// A colour for a player joining now: theirs by name if they had one, else the most
    /// distinct from those in use.
    pub(crate) fn colour_for_joiner(&self) -> String {
        let taken: Vec<String> = self.players.iter().map(|p| p.colour.clone()).collect();
        distinct(&taken)
    }

    /// Player `id` picks `colour` (kept bright), or names themselves and gets back the one
    /// their name had (else keeps theirs, now their name's). Whether it changed.
    pub(crate) fn set_colour(&mut self, id: u32, colour: Option<&str>) -> bool {
        let Some(k) = self.players.iter().position(|p| p.id == id) else {
            return false;
        };
        let name = self.players[k].name.clone();
        let c = colour
            .and_then(clamp)
            .or_else(|| self.colour_by_name.get(&name).cloned())
            .unwrap_or_else(|| self.players[k].colour.clone());
        self.colour_by_name.insert(name, c.clone());
        if self.players[k].colour == c {
            return false;
        }
        self.players[k].colour = c;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// D-161's addition: the page's swatches are the colours they become (`clamp`), so a colour
    /// picked is the colour everyone sees.
    #[test]
    fn the_pages_swatches_are_as_kept() {
        let page = std::fs::read_to_string(repo_root().join("crates/play/web/index.html")).unwrap();
        let line = page
            .lines()
            .find(|l| l.starts_with("const PLAYER_COLOURS = ["))
            .expect("the swatches");
        let swatches: Vec<&str> = line.split('\'').filter(|s| s.starts_with('#')).collect();
        println!("SWATCHES {swatches:?}");
        assert!(swatches.len() >= 8, "{line}");
        for c in swatches {
            assert_eq!(clamp(c).as_deref(), Some(c), "a swatch as kept");
        }
    }

    #[test]
    fn the_colours_given_are_far_apart_and_never_zombie_green() {
        let mut taken = Vec::new();
        for _ in 0..6 {
            let c = distinct(&taken);
            taken.push(c);
        }
        let hues: Vec<f32> = taken
            .iter()
            .map(|c| hsv_of(c).expect("a colour").0)
            .collect();
        // the least apart of the first `n` (each given in turn, none moved after: six in the
        // 245 degrees given could be 49 apart at best, all placed at once)
        let least = |n: usize| {
            let mut least = f32::MAX;
            for (i, a) in hues[..n].iter().enumerate() {
                for b in &hues[i + 1..n] {
                    let d = (a - b).rem_euclid(360.0);
                    least = least.min(d.min(360.0 - d));
                }
            }
            least
        };
        eprintln!(
            "COLOURS for six joining: {taken:?}, hues {hues:.0?}; {:.0} degrees apart at the least among the first four, {:.0} among six",
            least(4),
            least(6)
        );
        assert!(hues.iter().all(|h| !(AVOID_FROM..AVOID_TO).contains(h)));
        assert!(least(4) >= 40.0 && least(6) >= 30.0);
        // a dark pick is kept bright, its hue as picked
        let c = clamp("#101828").expect("a colour");
        let (h, _, v) = hsv_of(&c).expect("a colour");
        eprintln!("COLOURS: #101828 picked, kept as {c}");
        assert!(v >= BRIGHT - 0.01 && (h - hsv_of("#101828").unwrap().0).abs() < 2.0);
        assert!(clamp("not a colour").is_none());
        // black, and nearly, is the dark blade (D-90); a mid grey is kept bright
        for pick in ["#000000", "#141414", "#2a2a2c"] {
            let c = clamp(pick).expect("a colour");
            eprintln!("COLOURS: {pick} picked, kept as {c}");
            assert_eq!(c, BLACK);
        }
        let grey = clamp("#808080").expect("a colour");
        eprintln!("COLOURS: #808080 picked, kept as {grey}");
        assert!(hsv_of(&grey).expect("a colour").2 >= BRIGHT - 0.01);
        // one in black takes no hue from the next to join
        assert_eq!(distinct(&[BLACK.to_string()]), distinct(&[]));
    }

    #[test]
    fn a_colour_is_given_picked_told_and_kept_for_the_name() {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, rx) = mpsc::channel();
        let a = g.join(tx);
        let (tx2, rx2) = mpsc::channel();
        let b = g.join(tx2);
        let (ca, cb) = (g.players[0].colour.clone(), g.players[1].colour.clone());
        eprintln!("COLOURS: two joining given {ca} and {cb}");
        assert_ne!(ca, cb);
        // picked beside the name, too dark: kept bright, and both told
        g.set_name(a, "Shane", Some("#200810"));
        let mine = g.players[0].colour.clone();
        assert_eq!(Some(mine.clone()), clamp("#200810"));
        let last = |rx: &mpsc::Receiver<Out>| {
            rx.try_iter()
                .filter_map(|o| match o {
                    Out::Text(t) if t.contains("\"colours\"") => Some(t),
                    _ => None,
                })
                .last()
                .expect("names told")
        };
        let told = last(&rx2);
        eprintln!("COLOURS: told {told}");
        assert!(told.contains(&mine) && told.contains(&cb) && last(&rx).contains(&mine));
        // the name brings it back on a later join
        g.leave(a);
        let (tx3, rx3) = mpsc::channel();
        std::mem::forget(rx3);
        let c = g.join(tx3);
        let k = g.players.iter().position(|p| p.id == c).expect("joined");
        assert_ne!(g.players[k].colour, mine);
        g.set_name(c, "Shane", None);
        eprintln!("COLOURS: back as Shane: {}", g.players[k].colour);
        assert_eq!(g.players[k].colour, mine);
        let _ = b;
    }
}
