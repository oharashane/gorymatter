//! The court house at work (D-146; the building is `city::court`). Its solids are made at the very
//! end of the first step (`make_court`), after the works yard's machines, so every body made before
//! is made as it was.
//!
//! E on one of its kiosks (`Use::Court`) sends that player alone the part of the world's settings
//! the kiosk shows (`open_court`: the rows of its group as the lab's settings page has them, D-75,
//! value, default, range, what it does and when a change takes hold), and the page draws them.
//!
//! D-146's addition (the owner, 2026-11-11: "i think all switches in court room now available to
//! everyone, like the sun switch"): every player in the game may change them there, as anyone may
//! throw the sun switch, through the game's own socket (`court_ask`, `{"court": {...}}`), while
//! standing at that kiosk in the hall: a setting of that kiosk's group that takes hold without a
//! restart (the night's clock at THE WORLD's, the lot's cars made fresh at VEHICLES'). One that
//! takes a restart is shown and never changed here. Each change is written to the server's log (who,
//! what, before and after) and told to everyone in the game (the `rule` event). Until the owner
//! says otherwise, a player who came in from outside the tailnet (gorymatter.com's listener never
//! stamps, D-114) only reads them, unless the server is started with `GORYMATTER_COURT_OPEN=1`
//! (`open_from_env`). The lab's settings page (`POST /lab/settings`) and its owner-only gate
//! (`settings::may`) are as they were.

use super::*;
use serde::Deserialize;

/// How near a kiosk's screen a player must stand to change its settings, along the ground (m):
/// within reach of it, as E is (`usable::USE_REACH`), with a little room.
const AT_KIOSK: f32 = 2.5;

/// Why a kiosk only reads here (shown on the page), and what it says when it may change them.
pub(crate) const READ_ONLY: &str = "On gorymatter.com the court house's kiosks only read the rules for now; in the game on the tailnet anyone may change them here.";
pub(crate) const OPEN: &str =
    "Anyone in the game may change these here, the ones that take hold without a restart.";

/// Whether the kiosks change settings for players from outside the tailnet too: the server's
/// `GORYMATTER_COURT_OPEN=1` (off unless set; the one switch to flip for gorymatter.com).
pub(crate) fn open_from_env() -> bool {
    std::env::var("GORYMATTER_COURT_OPEN").is_ok_and(|v| v.trim() == "1")
}

/// A change at a kiosk as the page sends it over the game's socket: `{"court": {"kiosk": 7,
/// "key": "fog", "value": 0.004}}`, `{"court": {"kiosk": 7, "key": "fog", "reset": true}}`,
/// `{"court": {"kiosk": 7, "night": 0.3}}` or `{"court": {"kiosk": 5, "do": "respawn-lot"}}`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Said {
    pub(crate) court: Ask,
}

#[derive(Deserialize, Debug, Clone, Default)]
#[serde(deny_unknown_fields)]
pub(crate) struct Ask {
    pub(crate) kiosk: usize,
    #[serde(default)]
    pub(crate) key: Option<String>,
    #[serde(default)]
    pub(crate) value: Option<f64>,
    #[serde(default)]
    pub(crate) reset: bool,
    #[serde(default)]
    pub(crate) night: Option<f64>,
    #[serde(default, rename = "do")]
    pub(crate) act: Option<String>,
}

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

    /// Whether player `k` may change settings at a kiosk: anyone who came in on the tailnet, and
    /// from gorymatter.com only with `GORYMATTER_COURT_OPEN=1`.
    pub(crate) fn court_may(&self, k: usize) -> bool {
        self.players.get(k).is_some_and(|p| p.tailnet) || self.court_open
    }

    /// The court house's kiosk `i` looked at with E by player `k`: its part of the world's
    /// settings, to that player alone (`{"t": "court"}`): its board, its group's rows as the
    /// settings page has them, the night's clock, whether this player may change them here, and
    /// what was said of the last change asked (`said`).
    pub(crate) fn open_court(&mut self, k: usize, i: usize) {
        self.court_answer(k, i, None);
    }

    fn court_answer(&mut self, k: usize, i: usize, said: Option<String>) {
        let Some(kiosk) = self.city.court.as_ref().and_then(|c| c.kiosks.get(i)) else {
            return;
        };
        let (title, sub, group) = city::KIOSKS[kiosk.n];
        let view = self.settings.view();
        let rows: Vec<Value> = view["settings"]
            .as_array()
            .map(|a| a.iter().filter(|r| r["group"] == group).cloned().collect())
            .unwrap_or_default();
        let may = self.court_may(k);
        let mut msg = json!({
            "t": "court",
            "kiosk": i,
            "title": title,
            "sub": sub,
            "group": group,
            "rows": rows,
            "night": view["night"],
            "may": may,
            "why": if may { OPEN } else { READ_ONLY },
        });
        if let Some(s) = said {
            msg["said"] = json!(s);
        }
        let _ = self.players[k].tx.send(Out::Text(msg.to_string()));
    }

    /// A change asked at a kiosk by player `id` over the game's socket: made if they may, stand at
    /// that kiosk, and it is one of its group's settings that take hold without a restart; logged,
    /// told to everyone (`rule`), and the kiosk's rows sent back to them with what was said.
    pub(crate) fn court_ask(&mut self, id: u32, ask: Ask) {
        let Some(k) = self.players.iter().position(|p| p.id == id) else {
            return;
        };
        let said = match self.court_change(k, &ask) {
            Ok(s) => s,
            Err(why) => {
                println!(
                    "play: court: {} asked at kiosk {}, refused ({why})",
                    self.players[k].name, ask.kiosk
                );
                why.to_string()
            }
        };
        self.court_answer(k, ask.kiosk, Some(said));
    }

    /// The change itself (see `court_ask`): what is told to everyone, or why not.
    pub(crate) fn court_change(&mut self, k: usize, ask: &Ask) -> Result<String, &'static str> {
        let kiosk = self
            .city
            .court
            .as_ref()
            .and_then(|c| c.kiosks.get(ask.kiosk))
            .cloned()
            .ok_or("There is no such kiosk.")?;
        if !self.court_may(k) {
            return Err(READ_ONLY);
        }
        // (on foot, standing at that kiosk)
        let at = Vec3::from(kiosk.screen);
        let near = matches!(self.players[k].mode, Mode::Walk)
            && self.look_of(k).is_some_and(|(eye, _)| {
                (eye - at).with_y(0.0).length() <= AT_KIOSK && (eye.y - at.y).abs() < 2.0
            });
        if !near {
            return Err("Stand at the kiosk to change its rules.");
        }
        let (title, _, group) = city::KIOSKS[kiosk.n];
        let who = self.players[k].name.clone();
        let id = self.players[k].id;
        let text = if let Some(key) = ask.key.as_deref() {
            let spec = settings::SPECS
                .iter()
                .find(|s| s.key == key && s.group == group)
                .ok_or("That rule is not at this kiosk.")?;
            if spec.applies == settings::Applies::Restart {
                return Err("That rule takes a restart, so it is not changed here.");
            }
            let want = if ask.reset {
                spec.default
            } else {
                let v = ask.value.ok_or("A value is needed.")? as f32;
                spec.clamp(v).ok_or("Not a number this rule takes.")?
            };
            let old = self.settings.get(spec.k);
            if old == want {
                return Ok(format!("{} is already {}.", spec.label, shown(spec, old)));
            }
            self.settings_cmd(Some(settings::Change::Set(vec![(spec.k, want)])));
            let new = self.settings.get(spec.k);
            println!(
                "play: court: {who} set {} {old} → {new} at the court house ({title})",
                spec.key
            );
            format!(
                "{who} set {} to {} at the court house",
                spec.label,
                shown(spec, new)
            )
        } else if let Some(t) = ask.night {
            if group != "World" {
                return Err("The night's clock is set at THE WORLD's kiosk.");
            }
            let old = self.settings.moon;
            self.settings_cmd(Some(settings::Change::Night(t.clamp(0.0, 1.0))));
            println!(
                "play: court: {who} set the night's clock {old:.3} → {:.3} at the court house ({title})",
                self.settings.moon
            );
            format!("{who} set the night's clock at the court house")
        } else if ask.act.as_deref() == Some("respawn-lot") {
            if group != "Vehicles" {
                return Err("The lot's cars are made fresh at VEHICLES' kiosk.");
            }
            self.settings_cmd(Some(settings::Change::RespawnLot));
            println!("play: court: {who} made the lot's cars fresh at the court house ({title})");
            format!("{who} made the dealership's cars fresh at the court house")
        } else {
            return Err("Nothing to change.");
        };
        self.event("rule", at, json!({"by": id, "text": text}));
        Ok(text)
    }
}

/// A setting's value as a person reads it: on or off, or the number to its step and its unit.
fn shown(spec: &settings::Spec, v: f32) -> String {
    match spec.kind {
        settings::Kind::Bool => if v >= 0.5 { "on" } else { "off" }.into(),
        _ => {
            let places = if spec.step >= 1.0 {
                0
            } else {
                (-spec.step.log10() - 1e-6).ceil().clamp(0.0, 4.0) as usize
            };
            let n = format!("{v:.places$}");
            if spec.unit.is_empty() {
                n
            } else {
                format!("{n} {}", spec.unit)
            }
        }
    }
}
