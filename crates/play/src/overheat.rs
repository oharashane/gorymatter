//! A petrol engine's heat (D-188's fourth addition; the owner, 2026-11-17: "ice engine cars, we had
//! explode off you redline for too long, i think it needs a similar fire effect instead of explosion
//! / similar over heating based on red lining. and it should get smoke as it gets hot instead of
//! sparks / and both ice and electric cars should be able to cool off slowly if you lay off the
//! throttle"). In place of D-49's seven seconds on the red line and the blast, an engine heats by
//! how hard it is worked near its red line, sheds that heat to its radiator at all times, smokes as
//! it nears failing (thin, then thick and dark), and failing it catches in its engine bay and dies.
//! Nothing blows up from the revs; a gear dropped far past the red line (D-47's fuse) still does.
//!
//! The electric motor's heat (`battery::Battery::motor_warm`, fire3 and fire4) cools by the same
//! rule here (`toward`): heating comes most of the way in its own time, cooling in `COOL_SECS`.

use crate::fire::AMBIENT;

/// An engine fails at `ENGINE_FAILS` (°C: its oil thinned to nothing and its head gasket gone, the
/// oil on its exhaust manifold catching). Worked at `load` (the pedal's share times its revs' share
/// of the red line to the power `REV_POW`, `load`) it would settle `load / ENGINE_AT` of the way from
/// the air to failing, so held under `FAIL_REVS` of where the limiter begins (0.93 of the red line)
/// it never gets there, and under 0.90 of the red line it never smokes; it comes most of the way in
/// `ENGINE_SECS` (s), and cools most of the way back in `COOL_SECS`.
pub(crate) const ENGINE_FAILS: f32 = 150.0;
pub(crate) const REV_POW: i32 = 7;
/// The share of the limiter's start held at which an engine would settle at failing, the pedal down.
pub(crate) const FAIL_REVS: f32 = 0.96;
pub(crate) const ENGINE_SECS: f32 = 21.5;
/// Off the throttle (or eased, so that it would settle cooler than it is) every engine cools most of
/// the way to where it would settle in this long, petrol or electric (the owner: "cool off slowly").
pub(crate) const COOL_SECS: f32 = 40.0;
/// From this share of the way to failing its strain is heard (`engine_hot`), and from `SMOKE_FROM`
/// it smokes, thin at first, thick and dark nearing failure; the steam's hiss with it.
pub(crate) const STRAIN_FROM: f32 = 0.7;
pub(crate) const SMOKE_FROM: f32 = 0.8;
/// A robot at the wheel never overheats a petrol car either (fire4's "robots are perfect"): from
/// `ROBOT_EASE_FROM` of the way to failing it eases the pedal, holding at `ROBOT_HOLD`'s share by
/// `ROBOT_HOLD` (under the smoke). Players get no such help.
pub(crate) const ROBOT_EASE_FROM: f32 = 0.6;
pub(crate) const ROBOT_HOLD: f32 = 0.7;

pub(crate) fn engine_at() -> f32 {
    FAIL_REVS.powi(REV_POW)
}

/// One tick's heat from the pedal at `gas` with the engine turning at `rpm` against its `redline`
/// (its own revs or what the road forces on it), its revs' share counted against where the limiter
/// begins (`LIMITER_BAND` under the red line): anywhere in the limiter's band is on the red line (a
/// beam jeep's needle sits at 0.97 of it in neutral, a sedan's at 0.995; counted against the red
/// line itself the jeep took 41 s to fail and the sedan 30), and past it as on it, the limiter
/// cutting its fuel (a beam car's driven wheels spinning past it in first, tick by tick, overheated
/// it in 12 s).
pub(crate) fn load(gas: f32, rpm: f32, redline: f32) -> f32 {
    let r = (rpm / (redline.max(1.0) * (1.0 - gmat::vehicle::LIMITER_BAND))).clamp(0.0, 1.0);
    gas.clamp(0.0, 1.0) * r.powi(REV_POW)
}

/// `temp` over `secs` toward `settle`: heating most of the way in `heat_secs`, cooling in
/// `COOL_SECS`.
pub(crate) fn toward(temp: f32, settle: f32, secs: f32, heat_secs: f32) -> f32 {
    let t = if settle > temp { heat_secs } else { COOL_SECS };
    temp + (settle - temp) * (secs / t).min(1.0)
}

/// A petrol engine's heat.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Heat {
    /// °C.
    pub temp: f32,
    /// Its `load` summed over the ticks since `warm` last ran (× DT).
    pub load: f32,
    /// The hottest it has been, for the measures.
    pub most: f32,
    /// Failed: it caught (or, in a beam car, died smoking) and runs no more.
    pub failed: bool,
    /// When it first smoked since it was last under the smoke (s of the game's clock), for the
    /// measures.
    pub smoked: Option<f32>,
}

impl Default for Heat {
    fn default() -> Self {
        Heat {
            temp: AMBIENT,
            load: 0.0,
            most: AMBIENT,
            failed: false,
            smoked: None,
        }
    }
}

impl Heat {
    /// Its share of the way from the air to failing (1 failing).
    pub(crate) fn share(&self) -> f32 {
        share_of(self.temp, ENGINE_FAILS)
    }

    /// Over `secs`: its load since last time sets where it would settle.
    pub(crate) fn warm(&mut self, secs: f32) {
        let load = (self.load / secs.max(1e-3)).max(0.0);
        self.load = 0.0;
        let settle = AMBIENT + load / engine_at() * (ENGINE_FAILS - AMBIENT);
        self.temp = toward(self.temp, settle, secs, ENGINE_SECS).max(AMBIENT);
        self.most = self.most.max(self.temp);
    }
}

/// `temp`'s share of the way from the air to `fails`.
pub(crate) fn share_of(temp: f32, fails: f32) -> f32 {
    ((temp - AMBIENT) / (fails - AMBIENT)).max(0.0)
}

/// What the snapshot says of the heat of the engine you drive: its share of the way to failing in
/// hundredths (100 failing), 255 for none.
pub(crate) fn byte(share: f32) -> u8 {
    (share * 100.0).round().clamp(0.0, 100.0) as u8
}

/// The pedal a robot at the wheel gives for `gas` (`ROBOT_EASE_FROM`).
pub(crate) fn robot_eases(h: &Heat, gas: f32) -> f32 {
    let s = h.share();
    if s < ROBOT_EASE_FROM {
        return gas;
    }
    // (the pedal that holds it at `ROBOT_HOLD` at the red line, eased in on the way there)
    let hold = ROBOT_HOLD * engine_at();
    let k = ((s - ROBOT_EASE_FROM) / (ROBOT_HOLD - ROBOT_EASE_FROM)).clamp(0.0, 1.0);
    gas.min(1.0 - (1.0 - hold) * k)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DT;

    /// Held at `revs` of the red line with the pedal at `gas` from cold: when it first smoked and
    /// when it failed (s), up to `secs`.
    fn held(gas: f32, revs: f32, secs: f32) -> (Option<f32>, Option<f32>, f32) {
        let mut h = Heat::default();
        let (mut smoke, mut fail) = (None, None);
        let every = 6;
        for t in 1..=(secs / DT) as u32 {
            h.load += load(gas, revs * 6000.0, 6000.0) * DT;
            if t % every == 0 {
                h.warm(every as f32 * DT);
                let s = t as f32 * DT;
                if h.share() >= SMOKE_FROM && smoke.is_none() {
                    smoke = Some(s);
                }
                if h.share() >= 1.0 {
                    fail = Some(s);
                    break;
                }
            }
        }
        (smoke, fail, h.share())
    }

    #[test]
    fn engine_heat_held_and_let_off() {
        for (gas, revs) in [
            (1.0, 1.0),
            (1.0, 0.98),
            (1.0, 0.95),
            (1.0, 0.92),
            (1.0, 0.9),
            (0.5, 1.0),
        ] {
            let (smoke, fail, share) = held(gas, revs, 180.0);
            println!(
                "ENGINE HEAT: the pedal at {gas}, {revs} of the red line: smoked {smoke:?} s, failed {fail:?} s, at {share:.2} of the way"
            );
        }
        let (_, fail, _) = held(1.0, 0.98, 180.0);
        assert!(
            fail.is_some_and(|t| t > 25.0 && t < 40.0),
            "near the red line in about 30 s"
        );
        assert_eq!(held(1.0, 0.92, 600.0).1, None, "under it never");
        let (smoke, _, _) = held(1.0, 0.9, 600.0);
        assert_eq!(smoke, None, "90% of the red line never smokes");
        assert_eq!(
            held(0.5, 1.0, 600.0).1,
            None,
            "the pedal part way down never fails"
        );
    }
}
