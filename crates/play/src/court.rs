//! The court house at work (D-146; the building is `city::court`). Its solids are made at the very
//! end of the first step (`make_court`), after the works yard's machines, so every body made before
//! is made as it was.
//!
//! E on one of its kiosks (`Use::Court`) sends that player alone the part of the world's settings
//! the kiosk shows (`open_court`: the rows of its group as the lab's settings page has them, D-75,
//! value, default, range, what it does and when a change takes hold), and the page draws them. That
//! is all the server does here: the game's socket takes no change of a setting. A change goes as
//! it always has, from the page to `POST /lab/settings` with the settings page's own header, and
//! the settings' gate decides (`settings::may`: the router's tailnet stamp, this machine's own
//! Tailscale user, the page at this machine's tailnet name; never from gorymatter.com, D-114). The
//! page asks `GET /lab/settings.json` whether it may change them, and says why not; otherwise the
//! kiosk shows them read-only.

use super::*;

impl Game {
    /// The court house's solids (`city::City::court_parts`, the last of the places made last), as
    /// static compounds: made at the end of the first step, after everything else.
    pub(crate) fn make_court(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        // (`PLAY_NO_COURT=1` leaves its bodies out, for comparing a scene whose dice they turn)
        if std::env::var_os("PLAY_NO_COURT").is_some() || self.city.court.is_none() {
            return Ok(());
        }
        let end = self.city.parts.len() - self.city.track_parts;
        let start = end - self.city.court_parts;
        let mut shapes = Vec::new();
        for p in &self.city.parts[start..end] {
            if let Some(s) = breakables::static_shape(p)? {
                shapes.push(s);
            }
        }
        let n = shapes.len();
        self.compounds(shapes)?;
        println!("play: the court house: {n} solid parts");
        Ok(())
    }

    /// The court house's kiosk `i` looked at with E by player `k`: its part of the world's
    /// settings, to that player alone (`{"t": "court"}`): its board, its group's rows as the
    /// settings page has them, and the night's clock. Read-only data, as anyone may read at
    /// `/lab/settings.json`; nothing here changes a setting.
    pub(crate) fn open_court(&mut self, k: usize, i: usize) {
        let Some(kiosk) = self.city.court.as_ref().and_then(|c| c.kiosks.get(i)) else {
            return;
        };
        let (title, sub, group) = city::KIOSKS[kiosk.n];
        let view = self.settings.view();
        let rows: Vec<Value> = view["settings"]
            .as_array()
            .map(|a| a.iter().filter(|r| r["group"] == group).cloned().collect())
            .unwrap_or_default();
        let msg = json!({
            "t": "court",
            "kiosk": i,
            "title": title,
            "sub": sub,
            "group": group,
            "rows": rows,
            "night": view["night"],
        });
        let _ = self.players[k].tx.send(Out::Text(msg.to_string()));
    }
}
