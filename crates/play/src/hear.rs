//! Hearing (D-105; D-179). The owner, 2026-11-05, after the smart zombies (D-89): "i would still be
//! interested in even smarter and faster ones though"; of the ways offered he chose intercepting,
//! surrounding and hearing: gunshots, engines and crashes draw zombies from farther away. Then,
//! 2026-11-15: "yeah zombies should hear as much as possible, that should their guidance not just
//! telepathically sensing nearby players" (D-179, with `eyes.rs`).
//!
//! - **Sounds** (D-179). Every sound the page plays is heard, as far as the page plays it loud
//!   enough: its loudness (`loud.rs`, measured from the page by `train/runs/ears/loud.js`) through
//!   the page's own fall-off for it (an inverse panner: ref distance and rolloff) down to one
//!   threshold, set so a pistol shot carries `PISTOL` m (D-105's); and never less far than D-105
//!   carried it (its table the floor for the shots, the engines, the crashes, the blasts, a body
//!   coming apart and the knocks: "zombies should hear as much as possible"); the world's `hear`
//!   scales them all (`reach_of_level`, `floor_105`). An event's sound is the page's `SOUNDS` entry of its kind, with the
//!   variants its loudness hangs on (a crash by how hard, a thing's knock by what and how hard, a
//!   punch by what it lands on...); what the page plays for nobody (a race's count, a screen, a
//!   spell's puff) is heard by nobody. What goes on is heard as the page plays it too: a running
//!   engine (D-96: left running with nobody in it too) every `ENGINE_EVERY` ticks by its revs, a
//!   police car's siren, a tyre's skid by how hard (the server's `skid` event), the sword lit and
//!   the gravity wand's beam held; a player's footsteps by their pace (`STEP_LOUD`, the page's
//!   own, which made its steps louder with the pace for it: a sneak near silent, a walk, a run, a
//!   sprint) and the thud of landing from a fall, worked out here from how they move as the page
//!   works out its steps (`steps`). A zombie's groan draws others only while it is after something
//!   (it sees, heard or was told of someone, `Game::zombies`): an idle one's does not.
//! - **Who hears.** A zombie, smart or dumb, that sees or feels nobody (`eyes::Eyes::on`) within a
//!   sound's reach of it. With the town's solid structure between the sound and its head, only
//!   within `hear_walls` of the reach: walls muffle.
//! - **What it does.** It goes to where it heard it (`Wits::heard`): a dumb one straight there, a
//!   smart one by a route (D-89), and it stands there. A newer sound takes it to the newer place.
//!   It lets the sound go there (and a sound there for `BEEN_FOR` s after), after `LISTEN_FOR` s,
//!   or when it makes no way (`stuck::MOVE` m in `STALL_FOR` s, its clock standing while it is
//!   down): a dumb one walking into a wall toward a shot gives up rather than die of the stuck rule
//!   (D-61), which counts it hunting while it goes. Someone it sees or feels is hunted, and the
//!   sound forgotten. Losing sight of someone, it goes to where it last saw them the same way.
//! - **Passed on.** A smart one that hears a sound itself passes it on to the smart ones that see
//!   it (within `smart::SEE` m, facing it, nothing of the town's solid structure between their
//!   heads), as they see a fall (D-89): no telepathy, and only once (those it reaches pass nothing
//!   on).
//!
//! It steers as the hunt does (D-03): the wish and the gait. Nothing is drawn on the page.

use super::*;
use crate::loud::LOUD;
use std::sync::OnceLock;

/// The yardstick (D-179): a pistol shot carries this far (m, D-105's), and the threshold every
/// other sound is heard down to is where the page's pistol falls to here.
pub(crate) const PISTOL: f32 = 120.0;
/// Come to where it heard or last saw someone and found nobody, a zombie searches round there this
/// long (s), going to points `SEARCH_R` m round it in turn, `SEARCH_EACH` s each (spawnzs2, as the
/// spiders do; before, it stood there).
pub(crate) const SEARCH_FOR: f32 = 10.0;
const SEARCH_R: f32 = 5.0;
const SEARCH_EACH: f32 = 2.5;
/// The share of a reach heard through walls (D-105).
pub(crate) const WALLS: f32 = 0.6;
/// D-105's reaches (m), each a floor for the sounds it carried (D-179: the owner's "zombies should
/// hear as much as possible", so nothing is heard less far than it was): shots by gun, an engine at
/// its idle and at its redline (an electric motor `ELECTRIC_105` as far), a hard crash, a blast, a
/// body coming apart, a knock.
const RIFLE_105: f32 = 200.0;
const SHOTGUN_105: f32 = 150.0;
const IDLE_105: f32 = 40.0;
const REVS_105: f32 = 120.0;
const ELECTRIC_105: f32 = 0.25;
const CRASH_105: f32 = 150.0;
const BLAST_105: f32 = 250.0;
const GORE_105: f32 = 60.0;
const KNOCK_105: f32 = 30.0;
/// D-105's crash: this change of speed in a tick (m/s) the whole `CRASH_105`, a softer one in
/// proportion down to `CRASH_LEAST_105` of it; a crunch of `CRUNCH_105` m the whole of it.
const CRASH_DV_105: f32 = 3.0;
const CRASH_LEAST_105: f32 = 0.4;
const CRUNCH_105: f32 = 1.0;
/// The page's panner for an event's sound (`panAt`): inverse, its ref distance (m) and rolloff.
const PAN_REF: f32 = 4.0;
const PAN_ROLL: f32 = 1.2;
/// A footstep's loudness by its pace (m/s; times the step every pace had before D-179, which is
/// a run's now), in a line between: the page's `STEP_LOUD` (held equal by play's
/// `the_page_steps_as_loud_as_the_zombies_hear_them`). A sneak (Shift, `SNEAK_PACE`) is under the
/// threshold, a walk heard about 8 m, a run about 20, a sprint about 30.
pub(crate) const STEP_LOUD: [(f32, f32); 5] =
    [(0.0, 0.4), (1.8, 0.6), (4.5, 2.5), (8.0, 6.5), (12.0, 10.0)];
/// A step is on the sidewalk's concrete with the feet this high (m, the page's), else asphalt; a
/// stride is the page's (m: 0.45 and 0.24 a m/s, 0.8 to 2.4); a move of 2 m or more in a tick is
/// no step (a teleport), and one going up or down faster than 1.2 m/s is in the air.
const KERB_UP: f32 = 0.08;
const STRIDE: [f32; 4] = [0.45, 0.24, 0.8, 2.4];
const AIR_VY: f32 = 1.2;
/// Landing from a fall: down faster than `FALL_FROM` m/s, heard as it stops (up slower than
/// `FALL_STOP`), as hard as `FALL_HARD` makes a full thud (the page's).
const FALL_FROM: f32 = 3.5;
const FALL_STOP: f32 = 0.8;
const FALL_HARD: f32 = 9.0;
/// A crash (D-21) as loud as the page plays it by its change of speed (k = dv / `CRASH_DV`), a
/// crunch by how far its panels gave (k = m / `CRUNCH_M`), a thing's knock by its momentum
/// (k = (p − 30) / 300, 0.12 to 1), a landing (k = dv / 7), a fist on glass (k = n / of): the
/// page's sums.
const CRASH_DV: f32 = 8.0;
const CRUNCH_M: f32 = 0.4;
/// A zombie's voice within this of its head (m) is its own, which it does not go to.
const OWN_VOICE: f32 = 0.5;
/// Engines, sirens, the sword lit and the beam held are heard every this many ticks.
const ENGINE_EVERY: u64 = 30;
/// It is where it heard the sound within this (m: a car's engine is heard at its middle, which a
/// zombie at its side is 1 to 2.5 m from); it lets it go after `LISTEN_FOR` s, or when it has not
/// gone `stuck::MOVE` m in `STALL_FOR` s on its feet.
const THERE: f32 = 4.0;
const LISTEN_FOR: f32 = 90.0;
const STALL_FOR: f32 = 15.0;
/// A sound heard within this of the place it goes to (m) is the same one again: its progress clock
/// runs on (an engine is heard every half second).
const SAME_PLACE: f32 = 4.0;
/// Having been where it heard a sound, it does not go back to a sound there for this long (s).
const BEEN_FOR: f32 = 30.0;

/// The page's loudness of sound `key` and its fall-off (`loud.rs`).
pub(crate) fn loud(key: &str) -> Option<(f32, f32, f32)> {
    static MAP: OnceLock<HashMap<&'static str, (f32, f32, f32)>> = OnceLock::new();
    MAP.get_or_init(|| LOUD.iter().map(|&(k, l, r, f)| (k, (l, r, f))).collect())
        .get(key)
        .copied()
}

/// The threshold a zombie hears down to: the pistol's loudness where the page has it fall to at
/// `PISTOL` m.
pub(crate) fn threshold() -> f32 {
    let pistol = loud("shot:pistol").map_or(0.6, |l| l.0);
    pistol * PAN_REF / (PAN_REF + PAN_ROLL * (PISTOL - PAN_REF))
}

/// How far a sound `level` loud falls to the threshold through an inverse panner of `ref_d` m and
/// rolloff `roll` (m; 0 under the threshold even beside it).
pub(crate) fn reach_of_level(level: f32, ref_d: f32, roll: f32) -> f32 {
    let t = threshold();
    if level <= t {
        0.0
    } else {
        ref_d + ref_d * (level / t - 1.0) / roll
    }
}

/// The reach of sound `key`, or of the share `k` of the way from `a`'s loudness to `b`'s (m).
fn reach_key(key: &str) -> f32 {
    loud(key).map_or(0.0, |(l, r, f)| reach_of_level(l, r, f))
}
fn reach_mix(a: &str, b: &str, k: f32) -> f32 {
    match (loud(a), loud(b)) {
        (Some((la, r, f)), Some((lb, _, _))) => {
            reach_of_level(la + (lb - la) * k.clamp(0.0, 1.0), r, f)
        }
        _ => 0.0,
    }
}

/// D-105's reach for event `kind` (m), the floor of what it carried (0: it carried none).
fn floor_105(kind: &str, more: &Value) -> f32 {
    let f = |k: &str| more[k].as_f64().unwrap_or(0.0) as f32;
    match kind {
        "burst" => PISTOL,
        "shot" => match more["kind"].as_str() {
            Some("rifle") => RIFLE_105,
            Some("shotgun") => SHOTGUN_105,
            _ => PISTOL,
        },
        "crash" => CRASH_105 * (f("dv") / CRASH_DV_105).clamp(CRASH_LEAST_105, 1.0),
        "crunch" => CRASH_105 * (f("m") / CRUNCH_105).min(1.0),
        "boom" | "blown" | "erase_blast" => BLAST_105,
        "gib" | "splat" | "instagib" => GORE_105,
        "hit" if more["m"].as_str() != Some("flesh") => KNOCK_105,
        "tear" | "skid" | "land" | "post_down" | "snap" | "grind" | "knock" | "pane" | "engine"
        | "gate" | "dump" | "puncture" | "rim" => KNOCK_105,
        "pump" if more["n"].as_u64().unwrap_or(0) > 0 => KNOCK_105,
        "thrust" if more["on"].as_u64().unwrap_or(0) > 0 => CRASH_105,
        _ => 0.0,
    }
}

/// A crash's reach at `k` of the page's hardest (m): its three loudnesses, in a line between.
fn reach_crash(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    if k < 0.5 {
        reach_mix("crash:0", "crash:0.5", k / 0.5)
    } else {
        reach_mix("crash:0.5", "crash:1", (k - 0.5) / 0.5)
    }
}

/// A footstep's loudness at pace `v` (m/s), times a run's (`STEP_LOUD`).
pub(crate) fn step_loud(v: f32) -> f32 {
    let t = &STEP_LOUD;
    if !(v > t[0].0) {
        return t[0].1;
    }
    for w in t.windows(2) {
        let ((a, ka), (b, kb)) = (w[0], w[1]);
        if v <= b {
            return ka + (kb - ka) * (v - a) / (b - a);
        }
    }
    t[t.len() - 1].1
}

/// A footstep's reach at pace `v`, on the sidewalk or not (m): the page's step at a run's loudness
/// as another hears it, times `step_loud` (every part of it scales alike).
pub(crate) fn step_reach(v: f32, hard: bool) -> f32 {
    let key = if hard { "step:hard" } else { "step:soft" };
    loud(key).map_or(0.0, |(l, r, f)| reach_of_level(l * step_loud(v), r, f))
}

/// A sound this tick: where, how far it carries, what it was.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) struct Noise {
    pub(crate) at: Vec3,
    pub(crate) reach: f32,
    pub(crate) what: &'static str,
}

/// A sound a zombie heard and goes to.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Heard {
    pub(crate) at: Vec3,
    pub(crate) since: u64,
    /// Where it was when it last made way, and when (its clock stands while it is down).
    made_way: (Vec3, u64),
    /// How near counts as there (m): `THERE` for a sound or a point it searches, `eyes::TOUCH` for
    /// where it last saw someone (`Heard::seen`).
    there: f32,
}

impl Heard {
    /// A place it goes to from now (a point round a place it searches, spawnzs2).
    pub(crate) fn new(at: Vec3, tick: u64) -> Self {
        Heard {
            at,
            since: tick,
            made_way: (at, tick),
            there: THERE,
        }
    }

    /// Where it last saw someone (D-179): there only once it is near enough to feel anyone still
    /// standing there (`eyes::TOUCH`). With a sound's 4 m, a crawler that lost sight of a player
    /// 3 m off was there at once, found nobody, and searched round the place 5 m off (spawnzs2),
    /// crawling away from them.
    pub(crate) fn seen(at: Vec3, tick: u64) -> Self {
        Heard {
            there: crate::eyes::TOUCH,
            ..Heard::new(at, tick)
        }
    }
}

/// A player's feet as the footsteps are worked out (`steps`): their id, their feet last tick, how
/// far they have walked since their last step, the fastest they have fallen since on the ground.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Feet {
    id: u32,
    at: Vec3,
    dist: f32,
    fall: f32,
}

#[cfg(test)]
thread_local! {
    /// `hear`'s time on this thread: the most in one tick, all of it, the ticks (µs).
    static COST: std::cell::Cell<(f64, f64, u32)> = const { std::cell::Cell::new((0.0, 0.0, 0)) };
}

/// The most and the mean `hear` took a tick on the CPU since last asked (µs), and starts again.
#[cfg(test)]
pub(crate) fn cost_taken() -> (f64, f64) {
    COST.with(|c| {
        let (most, all, n) = c.replace((0.0, 0.0, 0));
        (most, all / n.max(1) as f64)
    })
}

/// The sounds since the zombies last listened, and what they heard (for the tests).
#[derive(Default)]
pub(crate) struct Ears {
    pub(crate) noises: Vec<Noise>,
    /// This tick's sounds once the zombies have listened, for the spiders (spawnzs2: "all creatures
    /// should use sight and sound to see player").
    pub(crate) last: Vec<Noise>,
    /// Each walking player's feet (`steps`).
    pub(crate) feet: Vec<Feet>,
    /// Footsteps and thuds heard (made) so far, for the tests.
    #[cfg(test)]
    pub(crate) steps: Vec<(u64, u32, f32, &'static str)>,
    /// Each hearing: the tick, the zombie (its pelvis), what, passed on, how far from it (m).
    #[cfg(test)]
    pub(crate) log: Vec<(u64, BodyId, &'static str, bool, f32)>,
}

impl Zombie {
    /// How far off it goes after a player (D-24): a town zombie within the aggro, a risen one
    /// within `HUNT`, unless it heard a sound with nobody within the aggro, when it goes to the
    /// sound first (D-107).
    pub(crate) fn reach(&self, aggro: f32) -> f32 {
        if self.hunts && self.wits.heard.is_none() {
            HUNT
        } else {
            aggro
        }
    }
}

impl Game {
    /// How far the sound of event `kind` carries (m), as loud as the page plays it, and a word for
    /// what it was; none: not a sound zombies hear (the page plays it for nobody).
    pub(crate) fn reach_of(&self, kind: &str, more: &Value) -> Option<(f32, &'static str)> {
        let f = |k: &str| more[k].as_f64().unwrap_or(0.0) as f32;
        let r = match kind {
            "shot" => match more["kind"].as_str() {
                Some("rifle") => (reach_key("shot:rifle"), "rifle"),
                Some("shotgun") => (reach_key("shot:shotgun"), "shotgun"),
                _ => (reach_key("shot:pistol"), "pistol"),
            },
            // (a mounted gun's round, D-163)
            "burst" => (reach_key("burst"), "pistol"),
            // (bats bursting out of a roost, D-181: louder the more of them, from one to ten)
            "bats" => {
                let n = more["n"].as_f64().unwrap_or(1.0) as f32;
                (reach_mix("bats:1", "bats:10", (n - 1.0) / 9.0), "bats")
            }
            // (a bat killed: its squeak)
            "bat_dies" => (reach_key("bat_dies"), "bats"),
            "crash" => (reach_crash(f("dv") / CRASH_DV), "crash"),
            "crunch" => (
                reach_mix("crunch:0", "crunch:1", f("m") / CRUNCH_M),
                "crash",
            ),
            // (not flesh, as D-105 had it: a zombie falling is no sound to go to, and one heard its
            // own fall, went to where it lay and let go of the shot it was going to)
            "hit" if more["m"].as_str() == Some("flesh") => return None,
            "hit" => {
                let m = match more["m"].as_str() {
                    // (a loose wheel bouncing, D-200)
                    Some(m @ ("wood" | "glass" | "tyre")) => m,
                    _ => "metal",
                };
                let k = ((f("p") - 30.0) / 300.0).clamp(0.12, 1.0);
                let (a, b) = (format!("hit:{m}:0"), format!("hit:{m}:1"));
                (reach_mix(&a, &b, (k - 0.12) / 0.88), "knock")
            }
            "land" => (reach_mix("land:0", "land:1", f("dv") / 7.0), "knock"),
            // (an axle bent, a wheel knocked off, a bare hub grinding by its car's speed, a wheel
            // fitted: the wrench each second, the clunk as it goes on, D-200)
            "axle_bent" | "wheel_off" => (reach_key(kind), "crash"),
            "hub_scrape" => (
                reach_mix("hub_scrape:0", "hub_scrape:1", f("s") / 15.0),
                "crash",
            ),
            "wheel_fit" if more["done"].as_bool() == Some(true) => {
                (reach_key("wheel_fit:1"), "knock")
            }
            "wheel_fit" => (reach_key("wheel_fit:0"), "tool"),
            "pane" => {
                let of = more["of"].as_f64().unwrap_or(5.0).max(1.0) as f32;
                (reach_mix("pane:0", "pane:1", f("n") / of), "glass")
            }
            "punch" => match more["what"].as_str() {
                Some("zombie" | "player") => (reach_key("punch:flesh"), "hands"),
                Some("car") => (reach_key("punch:car"), "hands"),
                Some("air") => (reach_key("punch:air"), "hands"),
                _ => (reach_key("punch:solid"), "hands"),
            },
            "puncture" => match more["cause"].as_str() {
                Some("round" | "blade") => (reach_key("puncture:burst"), "knock"),
                _ => (reach_key("puncture:hiss"), "knock"),
            },
            "engine" => match more["why"].as_str() {
                Some("crank") => (reach_key("engine:crank"), "engine"),
                Some("start") => (reach_key("engine:start"), "engine"),
                Some("stall") => (reach_key("engine:stall"), "engine"),
                _ => (reach_key("engine:off"), "engine"),
            },
            "throw" if more["beam"].as_bool() == Some(true) => (reach_key("throw:beam"), "tool"),
            "throw" if more["hard"].as_bool() == Some(true) => (reach_key("throw:hard"), "knock"),
            "throw" => (reach_key("throw:soft"), "knock"),
            "tear" => {
                let glass = more["panel"]
                    .as_str()
                    .is_some_and(|p| p.contains("windscreen"));
                (
                    reach_key(if glass { "tear:glass" } else { "tear:metal" }),
                    "glass",
                )
            }
            // (prying your way out of a wreck, D-196: the glass's own is the pane's)
            "pry" => match more["what"].as_str() {
                Some("glass") => return None,
                Some("seam") => (reach_key("pry:seam"), "crash"),
                Some("groan") => (reach_key("pry:groan"), "crash"),
                Some("latch") => (reach_key("pry:latch"), "knock"),
                Some("hinge") => (reach_key("pry:hinge"), "crash"),
                _ => (reach_key("pry:dent"), "knock"),
            },
            // (cut through along the blade's plane: its slice, and a crack through bone)
            "cut" if more["through"].is_array() => match (
                more["part"].as_str() == Some("head"),
                more["bone"].as_bool() == Some(true),
            ) {
                (true, _) => (reach_key("cut:head:through"), "gore"),
                (false, true) => (reach_key("cut:limb:through"), "gore"),
                (false, false) => (reach_key("cut:flesh:through"), "gore"),
            },
            // (a flown round's end, by what it met, D-198: flesh and glass are heard by their own)
            "impact" => match more["m"].as_str() {
                Some(
                    m @ ("steel" | "metal" | "concrete" | "asphalt" | "wood" | "earth" | "soft"),
                ) => (reach_key(&format!("impact:{m}")), "knock"),
                _ => return None,
            },
            "glance" => (reach_key("glance"), "knock"),
            "cut" if more["part"].as_str() == Some("head") => (reach_key("cut:head"), "gore"),
            "cut" => (reach_key("cut:limb"), "gore"),
            "gave" if more["lights"].as_array().is_some_and(|l| !l.is_empty()) => {
                (reach_key("gave:lit"), "knock")
            }
            "gave" if more["mat"].as_str() == Some("wood") => (reach_key("gave:wood"), "knock"),
            "gave" => (reach_key("gave:steel"), "knock"),
            "strike" if more["flesh"].as_bool() == Some(true) => {
                (reach_key("strike:flesh"), "tool")
            }
            "strike" => (reach_key("strike:solid"), "tool"),
            "swish" => {
                let v = more["v"].as_f64().unwrap_or(8.0) as f32;
                (reach_mix("swish:0", "swish:1", v / 15.0), "tool")
            }
            "dump" => (reach_mix("dump:1", "dump:4", (f("n") - 1.0) / 3.0), "knock"),
            // (a lowrider's pumps while they run, D-141's addition, its loop by how many; the
            // shotgun worked, which the page plays to its shooter alone: as loud as the rifle's
            // bolt, the working the page plays to others)
            "pump" if more.get("n").is_some() => {
                let n = more["n"].as_u64().unwrap_or(0) as f32;
                if n <= 0.0 {
                    return None;
                }
                let (l, r, fo) = loud("pumps")?;
                (reach_of_level(l * (n / 4.0).sqrt(), r, fo), "knock")
            }
            "pump" => (reach_key("bolt"), "tool"),
            // (the roadster's nozzles firing, D-145, its loop by how many)
            "thrust" => {
                let n = more["on"].as_u64().unwrap_or(0).count_ones() as f32;
                if n <= 0.0 {
                    return None;
                }
                let (l, r, fo) = loud("thrust")?;
                (reach_of_level(l * (n / 4.0).sqrt(), r, fo), "crash")
            }
            "fans" if more["on"].as_bool() == Some(true) => (reach_key("fans"), "engine"),
            // (an overheating engine's strain and steam, each 0.5 s, by how near failing, D-188's
            // fourth addition)
            "engine_hot" => {
                let k =
                    (f("h") - crate::overheat::STRAIN_FROM) / (1.0 - crate::overheat::STRAIN_FROM);
                (reach_mix("engine_hot:0", "engine_hot:1", k), "engine")
            }
            // (a tyre's skid, every 0.1 s while it slides, by how hard: the page's loop)
            "skid" => (reach_mix("skid:0", "skid:1", f("s")), "knock"),
            // (an engine blowing: no sound of its own on the page, the blast that follows it its
            // sound; D-105's reach)
            "boom" => (reach_key("boom"), "blast"),
            "blown" => (0.0, "blast"),
            "gib" | "splat" | "instagib" => (reach_key(kind), "gore"),
            // (a zombie's groan or snarl, which only one after something makes heard; the rest of
            // what zombies sound like)
            "groan" | "snarl" => (reach_key(kind), "voice"),
            "rise" | "turned" | "turning" | "bite" | "grab" | "chomp" => {
                (reach_key(kind), "zombie")
            }
            "door_open" | "door_shut" => (reach_key(kind), "door"),
            _ => match loud(kind) {
                Some((l, r, fo)) => (reach_of_level(l, r, fo), "other"),
                None => return None,
            },
        };
        // (never less far than D-105 carried it, D-179)
        let r = (
            r.0.max(floor_105(kind, more)) * self.settings.get(settings::K::Hear),
            r.1,
        );
        (r.0 >= 1.0).then_some(r)
    }

    /// Event `kind` at `at`: heard by the zombies if it is a sound (`Game::event` calls it).
    pub(crate) fn sound(&mut self, kind: &str, at: Vec3, more: &Value) {
        if let Some((reach, what)) = self.reach_of(kind, more) {
            self.ears.noises.push(Noise { at, reach, what });
            // (and the bats, D-181)
            if self.bats.made {
                self.bats.heard.push((at, what, reach));
            }
        }
    }

    /// What goes on, as the page plays it (D-179): every running engine by its revs (D-96's engines
    /// on and off, a driver in or not; a car's revs as its dial reads them, a beam car's its own; an
    /// electric motor as the page plays the cyber truck's), a police car's siren while it is driven
    /// with it on, the sword lit and the gravity wand's beam held.
    fn goings_on(&mut self) {
        let scale = self.settings.get(settings::K::Hear);
        let (idle, red, ev) = (loud("engine:idle"), loud("engine:red"), loud("engine:ev"));
        let revs = |share: f32| match (idle, red) {
            (Some((a, r, f)), Some((b, _, _))) => {
                reach_of_level(a + (b - a) * share.clamp(0.0, 1.0), r, f)
            }
            _ => 0.0,
        };
        let mut out = Vec::new();
        for (slot, v) in self.vehs.iter().enumerate() {
            let Some((at, _)) = pose(&self.world, v.built.chassis) else {
                continue;
            };
            if v.ign.running() && v.engine > 0.0 {
                let [low, high] = [v.file.engine.rpm[0], v.file.engine.rpm[1]];
                let share = ((v.revs - low) / (high - low).max(1.0)).clamp(0.0, 1.0);
                // (never less far than D-105 heard it, D-179)
                let was = IDLE_105 + (REVS_105 - IDLE_105) * share;
                let r = if v.file.engine.electric {
                    ev.map_or(0.0, |(l, r, f)| reach_of_level(l, r, f))
                        .max(was * ELECTRIC_105)
                } else {
                    revs(share).max(was)
                };
                out.push(Noise {
                    at,
                    reach: r,
                    what: "engine",
                });
            }
            // (the page's siren: a police car driven, its siren on and its bar on its roof)
            let bar = is_police(v.model)
                && v.built
                    .panels
                    .iter()
                    .any(|p| p.id == "lightbar" && p.weld.is_some());
            if v.siren
                && bar
                && self
                    .players
                    .iter()
                    .any(|p| p.mode == Mode::Drive { veh: slot })
            {
                out.push(Noise {
                    at,
                    reach: reach_key("siren"),
                    what: "siren",
                });
            }
            // (the robots' attack helicopter's rotor, as the page plays it at its speed, D-205)
            if v.model == crate::gunship::MODEL
                && let (Some(h), Some(spec)) = (v.built.heli.as_ref(), v.file.rotor.as_ref())
                && let Some((l, r, f)) = loud("rotor:gunship")
            {
                let k = (h.out.omega.abs() / spec.omega()).min(1.0);
                if k > 0.05 {
                    out.push(Noise {
                        at,
                        reach: reach_of_level(l * k * k, r, f),
                        what: "engine",
                    });
                }
            }
        }
        for c in &self.beams {
            if !c.ign.running() {
                continue;
            }
            let d = &c.body.drive;
            let share = ((c.body.rpm - d.idle) / (d.redline - d.idle).max(1.0)).clamp(0.0, 1.0);
            out.push(Noise {
                at: c.body.frame().0,
                reach: revs(share).max(IDLE_105 + (REVS_105 - IDLE_105) * share),
                what: "engine",
            });
        }
        // (the sword lit, as far out as it is; the beam held)
        for k in 0..self.players.len() {
            let p = &self.players[k];
            let blade = p.wand == Some(Tool::Sword) && p.has_wand && !p.sword_away && p.ext > 0.0;
            let beam = p.wand == Some(Tool::Beam) && p.has_wand && p.input.beam;
            if !blade && !beam {
                continue;
            }
            let Some(at) = self.hand_eye(k) else { continue };
            let r = if blade {
                loud("blade:0").map_or(0.0, |(l, r, f)| reach_of_level(l * p.ext, r, f))
            } else {
                reach_key("beam")
            };
            out.push(Noise {
                at,
                reach: r,
                what: "tool",
            });
        }
        // (each fire's crackle, as the page plays it at the fires nearest you, D-188)
        let crackle = reach_key("fire");
        for at in self.fire_noises() {
            out.push(Noise {
                at,
                reach: crackle,
                what: "fire",
            });
        }
        self.ears.noises.extend(
            out.into_iter()
                .map(|n| Noise {
                    reach: n.reach * scale,
                    ..n
                })
                .filter(|n| n.reach >= 1.0),
        );
    }

    /// Each player's footsteps and the thud of a fall, worked out from how they move as the page
    /// works out the ones it plays (D-179): on foot on the ground, a step every stride (longer the
    /// faster), as loud as the pace (`step_loud`); landing from falling faster than `FALL_FROM`
    /// m/s, a thud as hard as the fall.
    pub(crate) fn steps(&mut self) {
        let scale = self.settings.get(settings::K::Hear);
        let mut was = std::mem::take(&mut self.ears.feet);
        let mut now: Vec<Feet> = Vec::with_capacity(self.players.len());
        for k in 0..self.players.len() {
            let p = &self.players[k];
            if p.mode != Mode::Walk {
                continue;
            }
            let Some(at) = p
                .character
                .and_then(|c| self.world.character(c).ok())
                .map(|c| Vec3::from(c.position()))
            else {
                continue;
            };
            let id = p.id;
            let Some(i) = was.iter().position(|f| f.id == id) else {
                now.push(Feet {
                    id,
                    at,
                    dist: 0.0,
                    fall: 0.0,
                });
                continue;
            };
            let mut f = was.swap_remove(i);
            let d = (at - f.at).with_y(0.0).length();
            let vy = (at.y - f.at.y) / DT;
            if f.fall < -FALL_FROM && vy > -FALL_STOP {
                let k = (-f.fall / FALL_HARD).min(1.0);
                let r = reach_mix("thud:0", "thud:1", (k - 0.39) / 0.61) * scale;
                self.heard_noise(at, r, "thud", id);
            }
            f.fall = if vy < -1.0 {
                f.fall.min(vy)
            } else if vy > -FALL_STOP {
                0.0
            } else {
                f.fall
            };
            if d < 2.0 && vy.abs() <= AIR_VY {
                f.dist += d;
                let v = d / DT;
                let stride = (STRIDE[0] + STRIDE[1] * v).clamp(STRIDE[2], STRIDE[3]);
                if f.dist > stride {
                    f.dist = 0.0;
                    let r = step_reach(v, at.y > KERB_UP) * scale;
                    self.heard_noise(at, r, "step", id);
                }
            }
            f.at = at;
            now.push(f);
        }
        self.ears.feet = now;
    }

    /// A noise a player made at `at`, `reach` m (none under a metre).
    fn heard_noise(&mut self, at: Vec3, reach: f32, what: &'static str, id: u32) {
        #[cfg(test)]
        self.ears.steps.push((self.tick, id, reach, what));
        #[cfg(not(test))]
        let _ = id;
        if reach >= 1.0 {
            self.ears.noises.push(Noise { at, reach, what });
            // (and the bats, spawnzs2: they hunt by ear)
            if self.bats.made {
                self.bats.heard.push((at, what, reach));
            }
        }
    }

    /// The zombies listen (before they think, D-105): those with nobody in their reach hear the
    /// sounds since last time that reach them, and go to them; smart ones pass on what they heard.
    pub(crate) fn hear(&mut self, targets: &[Vec3], aggro: f32) {
        #[cfg(test)]
        let cpu0 = smart::cpu_ns();
        self.listen(targets, aggro);
        #[cfg(test)]
        {
            let us = smart::cpu_ns().saturating_sub(cpu0) as f64 / 1000.0;
            COST.with(|c| {
                let (most, all, n) = c.get();
                c.set((most.max(us), all + us, n + 1));
            });
        }
    }

    fn listen(&mut self, targets: &[Vec3], aggro: f32) {
        let tick = self.tick;
        if !self.smart_tune.hear {
            self.ears.noises.clear();
            self.ears.last.clear();
            for z in &mut self.zombies {
                z.wits.heard = None;
            }
            return;
        }
        if tick % ENGINE_EVERY == 0 {
            self.goings_on();
        }
        let noises = std::mem::take(&mut self.ears.noises);
        self.ears.last = noises.clone();
        let walls = self.settings.get(settings::K::HearWalls);
        // who listens: whoever sees or feels nobody (D-179; before, nobody in its reach); and what
        // it heard let go when it is there, has gone to it long enough, or makes no way
        let telepathy = self.smart_tune.telepathy;
        let mut ears: Vec<(usize, Vec3, Vec3, bool)> = Vec::new();
        for (i, z) in self.zombies.iter_mut().enumerate() {
            if z.brain.is_none() {
                z.wits.heard = None;
                continue;
            }
            let Some((at, _)) = pose(&self.world, z.body.parts[h::PELVIS]) else {
                continue;
            };
            // (before D-179: a risen one too only within the aggro, D-107)
            let busy = if telepathy {
                let near = if z.hunts && !self.smart_tune.risers {
                    HUNT
                } else {
                    aggro
                };
                targets
                    .iter()
                    .any(|t| (*t - at).with_y(0.0).length() < near)
            } else {
                z.eyes.on.is_some()
            };
            if busy {
                z.wits.heard = None;
                z.wits.searching = None;
                continue;
            }
            let down = z.brain.as_ref().is_some_and(|b| b.now != brain::Now::Skill);
            if let Some(h) = z.wits.heard.as_mut() {
                // (its clock stands while it is down: running on, smart risers that fell on their
                // way gave up and went back to hunting from afar, D-107)
                if down {
                    h.made_way.1 += 1;
                } else if (at - h.made_way.0).with_y(0.0).length() > stuck::MOVE {
                    h.made_way = (at, tick);
                }
                let there = (h.at - at).with_y(0.0).length() < h.there;
                let long = tick >= h.since + (LISTEN_FOR / DT) as u64;
                let stalled = tick >= h.made_way.1 + (STALL_FOR / DT) as u64;
                if there {
                    z.wits.been = Some((h.at, tick));
                    // (nobody there: it searches round it a while, spawnzs2; before, it stood; not
                    // in the game before D-179, the telepathy knob, which a test turns)
                    if z.wits.searching.is_none() && !telepathy {
                        z.wits.searching = Some((h.at, tick));
                    }
                }
                if there || long || stalled {
                    z.wits.heard = None;
                }
            }
            // searching: the next point round the place, in turn, until its while is up (none in
            // the game before D-179)
            if telepathy {
                z.wits.searching = None;
            }
            if let Some((at, since)) = z.wits.searching {
                let gone = tick.saturating_sub(since) as f32 * DT;
                if gone >= SEARCH_FOR {
                    z.wits.searching = None;
                } else if z.wits.heard.is_none() {
                    let n = (gone / SEARCH_EACH).floor();
                    let a = n * std::f32::consts::FRAC_PI_2 + i as f32;
                    let to = at + Vec3::new(a.sin(), 0.0, a.cos()) * SEARCH_R;
                    z.wits.heard = Some(Heard::new(to, tick));
                }
            }
            if noises.is_empty() {
                continue;
            }
            let head = pose(&self.world, z.body.parts[h::HEAD]).map_or(at, |p| p.0);
            ears.push((i, at, head, z.wits.is_smart()));
        }
        for n in &noises {
            let mut heard: Vec<usize> = Vec::new();
            for &(i, at, head, smart) in &ears {
                let d = (n.at - at).with_y(0.0).length();
                if d > n.reach {
                    continue;
                }
                // (not its own voice, D-179: it groans at its head while it goes to a sound)
                if n.what == "voice" && n.at.distance(head) < OWN_VOICE {
                    continue;
                }
                // (walls between muffle it)
                if d > n.reach * walls && !self.clear_sight(n.at + Vec3::Y * 0.3, head) {
                    continue;
                }
                self.heard_at(i, n, at, false, d);
                if smart {
                    heard.push(i);
                }
            }
            // (passed on to the smart ones that see one that heard it)
            if !self.smart_tune.relay || heard.is_empty() {
                continue;
            }
            for &(j, at, head, smart) in &ears {
                if !smart || heard.contains(&j) {
                    continue;
                }
                let facing =
                    State::read(&self.world, &self.zombies[j].body).rot[h::CHEST] * Vec3::Z;
                let facing = facing.with_y(0.0).normalize_or_zero();
                let sees = heard.iter().any(|&i| {
                    let Some((other, _)) = pose(&self.world, self.zombies[i].body.parts[h::HEAD])
                    else {
                        return false;
                    };
                    let to = (other - head).with_y(0.0);
                    to.length() <= smart::SEE
                        && facing.dot(to.normalize_or_zero()) >= smart::FACING
                        && self.clear_sight(head, other)
                });
                if sees {
                    let d = (n.at - at).with_y(0.0).length();
                    self.heard_at(j, n, at, true, d);
                }
            }
        }
    }

    /// Zombie `i` at `at` heard `n` (or had it passed on), `d` m off.
    fn heard_at(&mut self, i: usize, n: &Noise, at: Vec3, relayed: bool, d: f32) {
        let tick = self.tick;
        let z = &mut self.zombies[i];
        // (where it has just been and found nothing: a car left running there is heard every half
        // second, and a smart one that kept going back to it pushed at it until the stuck rule
        // took it, D-107)
        if z.wits.been.is_some_and(|(p, when)| {
            p.distance(n.at) < SAME_PLACE && tick < when + (BEEN_FOR / DT) as u64
        }) {
            return;
        }
        // (the same place again, an engine heard every half second: its progress clock runs on)
        let made_way = z
            .wits
            .heard
            .filter(|h| h.at.distance(n.at) < SAME_PLACE)
            .map_or((at, tick), |h| h.made_way);
        z.wits.heard = Some(Heard {
            at: n.at,
            since: tick,
            made_way,
            there: THERE,
        });
        z.wits.searching = None;
        #[cfg(test)]
        self.ears
            .log
            .push((tick, z.body.parts[h::PELVIS], n.what, relayed, d));
        #[cfg(not(test))]
        let _ = (d, relayed);
    }
}
