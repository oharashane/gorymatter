//! The world's settings (D-75; the owner, 2026-11-03: "i want server /world settings, and i'm
//! not sure but do a review of the world and see what might be interesting to tweak").
//!
//! Each tunable the review found is one row of `SPECS`: its default (the constant it replaces,
//! still named where it was), a range it is clamped to, what it does, its decision, and when a
//! change takes hold (now, for new things only, or after a restart). The game reads them from
//! `Game::settings`; the two free functions that make vehicles and strain engines, which no game
//! is handed, read the copy the server publishes (`now`), and a test's game never publishes.
//!
//! They are kept in `settings.json` in `GORYMATTER_STATE` (or `GORYMATTER_SETTINGS`): only the
//! ones changed from their defaults, so a default changed in the code reaches every row left
//! alone. During a deploy both releases read the same file: a write takes a lock, reads the
//! file again, changes it and renames a temp file over it, and every `SYNC_EVERY` ticks each
//! server reads it again if it changed (as `stats` does). Tests keep theirs in memory.
//!
//! The night's clock is the server's now: the moon's place in its night advances with the
//! ticks and goes to every page (`{"t": "sky"}`) on joining and every second, so everyone in a
//! game sees the same time of night (each page ran its own clock before, from when it loaded).
//!
//! Anyone may read the settings (`GET /lab/settings.json`); a change (`POST /lab/settings`)
//! is taken only from the owner's own devices on the tailnet. The game is reachable from the
//! internet through tunnels that forward to the router on loopback, so the rule is about where
//! a request came in, which only the router knows: it stamps the request it forwards with the
//! peer's address (`STAMP`) when, and only when, it came to the router's tailnet listener from
//! a tailnet address, and it strips any copy a client sent (`crates/router`). Here a write
//! needs that stamp, exactly once; the peer not to be this machine itself (a tunnel running
//! here could reach the tailnet listener from this machine's own address); Tailscale to say
//! the peer is signed in as the same user as this machine (`tailscale whois` against `tailscale
//! status`, cached; no Tailscale, no writes); the page's address to be this machine's tailnet
//! name or address (no other site's page, by a DNS trick, can write); and the page's own
//! header (`WRITE`) with no other site's `Origin`, which another site's script cannot send
//! without a CORS answer this server never gives. Addresses and names are never printed.

use super::*;
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::net::IpAddr;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

/// The router's stamp: the tailnet peer a request came from (`crates/router`, the same name).
pub(crate) const STAMP: &str = "x-gorymatter-tailnet";
/// The settings page's own header on a change, which no other site's script can send.
pub(crate) const WRITE: &str = "x-gorymatter-settings";
/// How often a server reads the file again if it changed, and sends the sky (ticks).
const SYNC_EVERY: u64 = 60;
/// The longest change a page may send (bytes).
const BODY_MOST: usize = 8192;
/// Where the moon starts on a new server: where every page started it before (`moonT`).
const MOON_START: f64 = 0.45;

/// A setting, by its place in `SPECS`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub(crate) enum K {
    Horde,
    RiseEvery,
    RunnerOneIn,
    BiteAfter,
    Spiders,
    SpiderAgain,
    KillKmh,
    CarTakesLegs,
    DeadFor,
    Jump,
    Gravity,
    Walk,
    Run,
    BeamReach,
    BeamForce,
    CarTorque,
    StuckFor,
    EndlessAmmo,
    MagPistol,
    MagRifle,
    MagShotgun,
    PostBack,
    NightSecs,
    ClockRuns,
    Fog,
    // (D-76: the rest that can apply live, and the ones that take a restart)
    HordeStart,
    Aggro,
    GrabRange,
    GrabbedPace,
    RunNear,
    DeadLies,
    RemainsMost,
    AirAccel,
    GroundAccel,
    Friction,
    HopTop,
    HandMost,
    Yeet,
    Fling,
    Brakes,
    RamFrom,
    EngineShots,
    BarrelShots,
    GibSpeed,
    CopAgain,
    BlastScale,
    GunAgain,
    Seed,
    // (D-74: the cyber truck's battery)
    Battery,
    ChargeSecs,
    // (D-88: gore)
    Gore,
    LimbTakes,
    // (D-89)
    SmartShare,
    // (D-95: the gravity wand's grab on what lives)
    ShockAfter,
    ShockKills,
    ShockKillsSpider,
    // (D-96: stalls)
    StallRevs,
    StallCrash,
    SecondFrom,
    // (D-101)
    PaneBlows,
    // (D-105: how far zombies hear; D-179: as far as the page plays a sound, and how far they see
    // in the dark)
    Hear,
    HearWalls,
    SightDark,
    // (D-111: standing on what moves)
    Footing,
    // (D-108: who steps up)
    Climbers,
    // (D-110's 2026-11-06 addition: tyres that share their grip)
    SharedGrip,
    // (D-119: the e-bike's battery)
    EbikeBattery,
    // (D-125: the sun switch)
    SunSecs,
    // (D-130: wrecks and the dead clear out)
    WrecksClear,
    DeadClear,
    // (D-133: the dump truck's hoist)
    DumpTip,
    DumpHoist,
    // (D-134: the helicopter's assist)
    HeliAssist,
    // (D-139: a bite's turn)
    TurnSecs,
    // (D-136's addition: a race's laps)
    RaceLaps,
    // (D-143: the trash trucks)
    TrashTrucks,
    Cabs,
    // (D-147: the tow trucks, and how long a car left alone in the street is abandoned)
    TowTrucks,
    AbandonedAfter,
    // (D-146's addition: the court house's kill switch)
    CourtClosed,
    // (D-145: the roadster's battery and its air's refill)
    RoadsterBattery,
    RoadsterRefill,
    // (D-165: how likely sharp debris is to puncture a tyre)
    TyreDebris,
    // (D-176: the town's day)
    TownDay,
    // (D-184: the webs' creeping glue)
    WebCreep,
    // (D-186: gentle hills, a proof of concept)
    Hills,
    // (D-188: how fast fire burns, and the crash that starts one)
    FirePace,
    CrashFire,
    // (D-198: rounds that fly)
    FlyingRounds,
    // (D-203: the model dark magic asks)
    DarkModel,
    // (D-205: the robots' attack helicopter)
    Gunship,
    // (D-207: the robots' fire dog)
    Firedog,
    // (D-212: the robot hack)
    HackHold,
    HackDetect,
    HackPurge,
    // (D-213: the witch)
    Witch,
    WitchAfter,
    WitchActivity,
    WitchStay,
    WitchHerdEvery,
    WitchBurn,
    WitchPull,
    WitchPullReach,
    // (D-214: triage, the owner's "see what features could be toggled or feature flagged")
    Bare,
    BackDriving,
    BackCarDamage,
    BackZombies,
    BackSpiders,
    BackRobots,
    BackTown,
    BackSpells,
    CarSprings,
    TreadMiddle,
    CarSize,
    PlayerPaths,
    SprungBumpers,
    CabinCage,
    BentAxles,
    CrashBodies,
    StuckInWreck,
    EngineHeat,
    CrushRule,
    Fire,
    Webs,
    RobotBase,
    PoliceCars,
    PoliceBikes,
    Bats,
    PlayersCollide,
    FallDamage,
    QuietEmpty,
}
pub(crate) const COUNT: usize = 131;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Kind {
    /// Any number in the range, to `step`.
    Num,
    /// A whole number.
    Int,
    /// On (1) or off (0).
    Bool,
}

/// When a change takes hold.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Applies {
    Now,
    /// For things made after it (a car, a gun's next reload, a zombie that rises).
    New,
    /// When the server starts again (a deploy).
    Restart,
}

pub(crate) struct Spec {
    pub(crate) k: K,
    pub(crate) key: &'static str,
    pub(crate) group: &'static str,
    pub(crate) label: &'static str,
    pub(crate) unit: &'static str,
    pub(crate) kind: Kind,
    pub(crate) default: f32,
    pub(crate) min: f32,
    pub(crate) max: f32,
    pub(crate) step: f32,
    pub(crate) what: &'static str,
    pub(crate) decision: &'static str,
    pub(crate) applies: Applies,
}

const fn row(
    k: K,
    key: &'static str,
    group: &'static str,
    label: &'static str,
    unit: &'static str,
    kind: Kind,
    (default, min, max, step): (f32, f32, f32, f32),
    what: &'static str,
    decision: &'static str,
    applies: Applies,
) -> Spec {
    Spec {
        k,
        key,
        group,
        label,
        unit,
        kind,
        default,
        min,
        max,
        step,
        what,
        decision,
        applies,
    }
}

use self::Applies::{New, Now, Restart};
use self::Kind::{Bool, Int, Num};

#[rustfmt::skip]
/// Every setting, in `K`'s order. The ranges keep the world playable and the physics sound:
/// the wand's strength never at or under what its lift holds up (`grapple::heft` divides by the
/// difference), a runner's draw never by nothing.
pub(crate) const SPECS: [Spec; COUNT] = [
    row(K::Horde, "horde", "Horde", "zombies to keep", "", Int, (6.0, 0.0, 24.0, 1.0),
        "While fewer stand, one climbs out of a manhole; the town starts with this many, six at most (the starting places).",
        "D-24", Now),
    row(K::RiseEvery, "rise_every", "Horde", "one rises every", "s", Num, (RISE_EVERY as f32 / 60.0, 1.0, 60.0, 0.5),
        "How often a zombie climbs out while the horde is short.", "D-24", Now),
    row(K::RunnerOneIn, "runner_one_in", "Horde", "runners: one city zombie in", "", Int, (RUNNER_ONE_IN as f32, 0.0, 50.0, 1.0),
        "One city zombie in this many runs at you when close (0: none). Drawn as each is made or rises.",
        "D-63", New),
    row(K::BiteAfter, "bite_after", "Horde", "a grab bites after", "s", Num, (BITE_AFTER, 0.3, 5.0, 0.1),
        "How long a zombie holds you before its bite kills.", "D-18", Now),
    row(K::Spiders, "spiders", "Spider", "spiders in the town", "", Int, (2.0, 0.0, 3.0, 1.0),
        "How many spiders hunt, each from a dark alley of its own (PLAY_SPIDERS, when set, still wins).", "D-107", Restart),
    row(K::SpiderAgain, "spider_again", "Spider", "a dead spider is replaced after", "s", Num, (spider::AGAIN_AFTER, 5.0, 600.0, 5.0),
        "How long a killed spider lies before a new one stands far from everyone.", "D-51", Now),
    row(K::KillKmh, "kill_kmh", "Spider", "a car kills it from", "km/h", Num, (spider::KILL_KMH, 20.0, 150.0, 5.0),
        "A vehicle meeting the spider's body this fast kills it; slower, it is knocked about.", "D-57", Now),
    row(K::CarTakesLegs, "car_takes_legs", "Spider", "a fast car takes off a leg", "", Bool, (spider::CAR_TAKES_LEGS as u8 as f32, 0.0, 1.0, 1.0),
        "A vehicle meeting a leg at the killing speed takes that leg off; off, the leg stays.", "D-57", Now),
    row(K::DeadFor, "dead_for", "Players", "back after dying", "s", Num, (DEAD_FOR, 1.0, 30.0, 0.5),
        "How long you watch your body before you start again.", "D-49", Now),
    row(K::Jump, "jump", "Players", "jump", "m/s", Num, (JUMP, 3.0, 12.0, 0.1),
        "How fast a jump leaves the ground (the wall jump keeps its own).", "D-28", Now),
    row(K::Gravity, "gravity", "Players", "a player falls at", "m/s²", Num, (PLAYER_GRAVITY, 5.0, 40.0, 0.5),
        "Gravity on players (not on things, cars or creatures).", "D-28", Now),
    row(K::Walk, "walk", "Players", "walking pace", "m/s", Num, (WALK, 2.0, 8.0, 0.1),
        "On foot; a gun in hand scales its own pace with it.", "D-66", Now),
    row(K::Run, "run", "Players", "running pace", "m/s", Num, (RUN, 4.0, 16.0, 0.1),
        "With Shift held; a gun in hand scales its own pace with it.", "D-66", Now),
    row(K::BeamReach, "beam_reach", "Hands and the wand", "reach", "m", Num, (BEAM_REACH, 5.0, 40.0, 1.0),
        "How far the wand takes hold of a thing or latches its line.", "D-50", Now),
    row(K::BeamForce, "beam_force", "Hands and the wand", "strength", "kN", Num, (BEAM_FORCE / 1000.0, 16.0, 30.0, 0.5),
        "The most the wand pulls with; over its lift it is what rights a truck. Kept above the lift, which the hold divides by.",
        "D-95", Now),
    row(K::CarTorque, "car_torque", "Vehicles", "engine power", "×", Num, (CAR_TORQUE, 1.0, 3.0, 0.1),
        "The game's multiple of each car file's torque (not the beam jeeps'). For cars made after it: respawn the lot's below.",
        "D-19", New),
    row(K::StuckFor, "stuck_for", "Rules", "a stuck hunter dies after", "s", Num, (stuck::STILL_FOR, 10.0, 300.0, 5.0),
        "A zombie or spider after someone that has not moved its few metres in this long dies.", "D-61", Now),
    row(K::EndlessAmmo, "endless_ammo", "Rules", "every gun's rounds without end", "", Bool, (1.0, 0.0, 1.0, 1.0),
        "On, every reload needs no spares, as the pistol's never does; on by default since the owner said \"they all get infinite clips for now\" (D-91).", "D-91", Now),
    row(K::MagPistol, "mag_pistol", "Rules", "pistol magazine", "rounds", Int, (MAG as f32, 1.0, 100.0, 1.0),
        "Rounds a reload puts in the pistol.", "D-91", New),
    row(K::MagRifle, "mag_rifle", "Rules", "rifle, rounds in it", "rounds", Int, (guns::RIFLE.mag as f32, 1.0, 60.0, 1.0),
        "Rounds the rifle holds loaded, the one in its chamber counted.", "D-91", New),
    row(K::MagShotgun, "mag_shotgun", "Rules", "shotgun, shells in it", "shells", Int, (guns::SHOTGUN.mag as f32, 1.0, 12.0, 1.0),
        "Shells the shotgun holds loaded, the one in its chamber counted.", "D-91", New),
    row(K::PostBack, "post_back", "World", "a lamp's post stands again after", "s", Num, (crate::posts::POST_BACK, 30.0, 7200.0, 30.0),
        "How long a lamp's post knocked down or despawned lies before it stands again, its lamps lit, once nobody would see it come (and at the city's turn whatever its while).", "D-177", Now),
    row(K::NightSecs, "night_secs", "World", "one night, moonrise to moonrise", "s", Num, (300.0, 30.0, 3600.0, 10.0),
        "How long the moon's round takes; the server keeps the clock, so everyone sees the same time of night.",
        "D-15", Now),
    row(K::ClockRuns, "clock_runs", "World", "the moon moves", "", Bool, (1.0, 0.0, 1.0, 1.0),
        "Off, the night stays where it is.", "D-15", Now),
    row(K::Fog, "fog", "World", "fog", "per m", Num, (0.0034, 0.0005, 0.015, 0.0001),
        "How thick the night air is: higher, you see less far.", "D-75", Now),
    // (D-76)
    row(K::HordeStart, "horde_start", "Horde", "zombies at the start", "", Int, (6.0, 0.0, 6.0, 1.0),
        "How many stand in the town when it is made (its six starting places at most); the rest rise.", "D-24", Restart),
    row(K::Aggro, "aggro", "Horde", "a zombie sees you, in the light, from", "m", Num, (AGGRO, 10.0, 300.0, 5.0),
        "Ahead of it, in lamp light or under the sun (half as far to its sides, not at all behind, nothing solid between its head and you); it comes after you while it sees you, then to where it last saw you. It hears you too (D-179).", "D-24", Now),
    row(K::GrabRange, "grab_range", "Horde", "a zombie grabs from", "m", Num, (GRAB_RANGE, 0.3, 1.5, 0.05),
        "How near its head must come to you for a zombie to take hold.", "D-28", Now),
    row(K::GrabbedPace, "grabbed_pace", "Horde", "held, you move at", "×", Num, (GRABBED_PACE, 0.0, 1.0, 0.05),
        "Your pace while a zombie holds you, as a share of your own.", "D-18", Now),
    row(K::RunNear, "run_near", "Horde", "a runner charges from", "m", Num, (RUN_NEAR, 3.0, 30.0, 0.5),
        "How near you a runner breaks into its run (it stops 6 m farther off than that).", "D-87", Now),
    row(K::DeadLies, "dead_lies", "Horde", "the dead lie as zombies for", "s", Num, (DEAD_LIES as f32 / 60.0, 1.0, 120.0, 1.0),
        "Then they are remains.", "D-24", Now),
    row(K::RemainsMost, "remains_most", "Horde", "remains kept", "", Int, (REMAINS_MOST as f32, 0.0, 120.0, 1.0),
        "Past this many, the oldest nobody is near is cleared.", "D-24", Now),
    row(K::AirAccel, "air_accel", "Players", "air control", "", Num, (AIR_ACCEL, 0.2, 10.0, 0.1),
        "How much the keys steer you in the air: what bunny hops gain by (Quake's rule).", "D-29", Now),
    row(K::GroundAccel, "ground_accel", "Players", "on the ground, getting going", "", Num, (GROUND_ACCEL, 3.0, 30.0, 0.5),
        "How quickly you reach your pace on foot.", "D-26", Now),
    row(K::Friction, "friction", "Players", "on the ground, stopping", "", Num, (FRICTION, 1.0, 15.0, 0.5),
        "How quickly you stop on foot when you let go.", "D-26", Now),
    row(K::HopTop, "hop_top", "Players", "the fastest a hop takes you", "m/s", Num, (HOP_TOP, 10.0, 60.0, 1.0),
        "The ceiling on what hopping and strafing add.", "D-29", Now),
    row(K::HandMost, "hand_most", "Hands and the wand", "hands lift up to", "kg", Num, (HAND_MOST, 20.0, 300.0, 5.0),
        "The heaviest thing your hands pick up.", "D-18", Now),
    row(K::Yeet, "yeet", "Hands and the wand", "a throw", "m/s", Num, (YEET, 5.0, 40.0, 1.0),
        "How fast a tap of the right button throws what you hold (a heavy thing slower).", "D-20", Now),
    row(K::Fling, "fling", "Hands and the wand", "the wand's fling, fully charged", "m/s", Num, (FLING, 10.0, 45.0, 1.0),
        "How fast the wand throws at a full charge (a heavy thing slower).", "D-28", Now),
    row(K::Brakes, "brakes", "Vehicles", "brakes", "×", Num, (BRAKES, 1.0, 5.0, 0.1),
        "The game's multiple of each vehicle file's brakes. For vehicles made after it.", "D-22", New),
    row(K::RamFrom, "ram_from", "Vehicles", "a ram blows a car up from", "km/h", Num, (RAM_FROM * 3.6, 50.0, 250.0, 5.0),
        "A car that loses most of a speed over this in an instant blows up, its driver with it.", "D-30", Now),
    row(K::EngineShots, "engine_shots", "Vehicles", "rounds in a car's nose to blow it", "", Int, (ENGINE_SHOTS as f32, 1.0, 60.0, 1.0),
        "What it takes to shoot a car's engine up (a rifle round counts as more).", "D-30", Now),
    row(K::BarrelShots, "barrel_shots", "Rules", "rounds to blow a barrel", "", Int, (BARREL_SHOTS as f32, 1.0, 30.0, 1.0),
        "What it takes to shoot a fire barrel up.", "D-30", Now),
    row(K::GibSpeed, "gib_speed", "Vehicles", "a car gibs a zombie from", "km/h", Num, (GIB_SPEED * 3.6, 10.0, 120.0, 5.0),
        "A vehicle part meeting a zombie this fast takes it apart.", "D-21", Now),
    row(K::CopAgain, "cop_again", "Vehicles", "a wrecked police car is replaced after", "s", Num, (COP_AGAIN as f32 / 60.0, 5.0, 300.0, 5.0),
        "Left wrecked and empty this long, a new one stands where it stood.", "D-31", Now),
    row(K::BlastScale, "blast_scale", "Rules", "blasts reach", "×", Num, (1.0, 0.25, 2.0, 0.05),
        "A multiple of every blast's reach: a barrel's, a car's.", "D-30", Now),
    row(K::GunAgain, "gun_again", "Rules", "a pistol lies on the circle again after", "s", Num, (GUN_AGAIN, 2.0, 300.0, 1.0),
        "After the spell circle's pistol is taken (and the range's rack's guns).", "D-29", Now),
    row(K::Seed, "seed", "World", "the town's seed", "", Int, (1987.0, 1.0, 16_000_000.0, 1.0),
        "The town is made from this number: another number, another town (--seed, when the server is started with it, wins).",
        "D-16", Restart),
    // (D-74)
    row(K::Battery, "battery", "Vehicles", "the cyber truck's battery", "kWh", Num, (battery::CAPACITY, 1.0, 50.0, 0.5),
        "What a full battery holds; applies to the cyber truck's capacity now (its charge stays the share of full it was). Flat out it limps at 5% left.",
        "D-74", Now),
    row(K::ChargeSecs, "charge_secs", "Vehicles", "a charging post fills it from empty in", "s", Num, (battery::CHARGE_SECS, 3.0, 300.0, 1.0),
        "Parked by a CHARGE post (the car lot's, the auto shop's); the repair bay fills it whole.",
        "D-74", Now),
    // (D-88)
    row(K::Gore, "gore", "World", "how much gore", "×", Num, (1.0, 0.0, 3.0, 0.25),
        "How much blood every page draws: the spray of a hit, a stump's spurts, a gib's chunks, the drips and stains, as a multiple (0: none; limbs still come off).",
        "D-88", Now),
    row(K::LimbTakes, "limb_takes", "Horde", "an arm or a leg comes off after", "N·s", Num, (gore::LIMB_TAKES, 20.0, 400.0, 5.0),
        "The rounds' momentum an upper arm or a thigh takes, all together, before it comes off (a pistol round is 45, a rifle round 160); a forearm, a shin or a foot takes half. A dead player's body the same.",
        "D-88", Now),
    // (D-89)
    row(K::SmartShare, "smart_share", "Horde", "smart zombies: their share", "", Num, (0.25, 0.0, 1.0, 0.05),
        "The share of zombies born smart: they find a way round what stands between them and you, learn from falls they see, and push at what blocks them to find what gives. The rest walk straight at you. Drawn as each is made or rises.",
        "D-89", New),
    row(K::ShockAfter, "shock_after", "Hands and the wand", "grabbed before the current", "s", Num, (crate::shock::BEFORE, 0.0, 10.0, 0.1),
        "The gravity wand's grab on a creature or a player holds it as any thing this long (carried, flung with a right click) before its current starts.",
        "D-95", Now),
    row(K::ShockKills, "shock_kills", "Hands and the wand", "the current kills after", "s", Num, (crate::shock::KILLS, 0.5, 40.0, 0.5),
        "Once the grab's current starts, a zombie or a player it holds dies this long after; let go sooner, it lives.",
        "D-95", Now),
    row(K::ShockKillsSpider, "shock_kills_spider", "Hands and the wand", "the current kills the spider after", "s", Num, (crate::shock::KILLS_SPIDER, 0.5, 60.0, 0.5),
        "Once the grab's current starts, the spider it holds dies this long after, holding you there the while; let go sooner, it lives.",
        "D-95", Now),
    // (D-96)
    row(K::StallRevs, "stall_revs", "Vehicles", "an engine stalls under", "× idle", Num, (ignition::STALL_REVS, 0.1, 1.0, 0.05),
        "Dragged by its wheels below this share of its idle revs for a quarter second, in third or higher, or pulling away in second without the torque for it, an engine stalls.",
        "D-96", Now),
    row(K::StallCrash, "stall_crash", "Vehicles", "a crash stalls the engine from", "km/h", Num, (ignition::STALL_CRASH, 5.0, 100.0, 1.0),
        "A running engine stops when its vehicle loses this much speed within a quarter second.",
        "D-96", Now),
    row(K::SecondFrom, "second_from", "Vehicles", "pulls away in second with", "N·m", Num, (ignition::SECOND_FROM, 0.0, 2000.0, 10.0),
        "An engine with at least this much torque, as the game drives it, pulls away from a standstill in second; a weaker one only rolling downhill.",
        "D-96", Now),
    // (D-101)
    row(K::PaneBlows, "pane_blows", "Horde", "a car window breaks after", "blows", Int, (windows::PANE_BLOWS as f32, 1.0, 30.0, 1.0),
        "A zombie at a closed car with someone in it beats on a window: each blow cracks it more, and this many break it. The cyber truck's never break.",
        "D-101", Now),
    // (D-105; D-179: every sound's reach is the page's own, `hear::reach_of_level`)
    row(K::Hear, "hear", "Hearing", "zombies hear a sound as far as the page plays it, times", "×", Num, (1.0, 0.0, 3.0, 0.05),
        "Every sound the page plays (a shot, a crash, a door slammed, a footstep, an engine by its revs, a groan) is heard by a zombie as far off as the page plays it loud enough: a pistol shot 120 m. This scales them all (0: zombies hear nothing).", "D-179", Now),
    row(K::HearWalls, "hear_walls", "Hearing", "through walls, a sound carries", "×", Num, (hear::WALLS, 0.0, 1.0, 0.05),
        "With the town's walls or buildings between, a sound is heard only this share as far.", "D-105", Now),
    row(K::SightDark, "sight_dark", "Horde", "a zombie sees you, in the dark, from", "m", Num, (eyes::SIGHT_DARK, 5.0, 150.0, 5.0),
        "Ahead of it, in moonlight alone; in lamp light (or under the sun) as far as it sees you in the light, between the two in between. Half as far to its sides, not at all behind; nothing solid between its head and you (D-179).", "D-179", Now),
    row(K::Footing, "footing", "Players", "a moving floor's pull on your feet, at most", "m/s²", Num, (riding::FOOTING, 0.5, 20.0, 0.5),
        "Standing in the bus (or on any vehicle) you ride with it; braking or turning harder than this throws you forward or to the side, and the ground takes what a jump off it gave you as fast.", "D-111", Now),
    row(K::Climbers, "climbers", "Horde", "who steps up onto what is too high to walk", "", Int, (2.0, 0.0, 2.0, 1.0),
        "2: every zombie; 1: only the smart ones; 0: none. A zombie walking at a sharp step 0.25 to 0.6 m high hands its body to its step-up 1.1 to 1.7 m before it; a smart one also plans its way over such steps and comes at them square. Under 0.25 m the walk takes it, as the kerb.",
        "D-108", Now),
    // (D-110's addition)
    row(K::SharedGrip, "shared_grip", "Vehicles", "tyres that share their grip", "", Int, (1.0, 0.0, 2.0, 1.0),
        "A tyre that shares its grip between driving or braking and turning holds less sideways while it spins or locks, so power or a locked brake can bring the tail round. 0: no car's. 1: the muscle car's alone, as its file says (and the beam jeeps', whose own tyres always have). 2: every car's but the bus's and the motorbike's, each on a tyre of its kind. For cars made after it: respawn the lot's below or bring a fresh one at its spot; the town's parked cars after a restart.",
        "D-110", New),
    // (D-119)
    row(K::EbikeBattery, "ebike_battery", "Vehicles", "an e-bike's battery", "Wh", Num, (crate::ebike::BATTERY * 1000.0, 10.0, 1000.0, 5.0),
        "What a full battery holds; applies to every e-bike now (its charge stays the share of full it was). It pays for the motor's share of what W gives; flat, W gives the rider's legs alone.",
        "D-119", Now),
    // (D-125: the sun switch)
    row(K::SunSecs, "sun_secs", "World", "the sun switch's sun lasts", "s", Num, (sun::SUN_SECS, 10.0, 3600.0, 10.0),
        "How long the sun stays up once the switch in the court house is turned on (the owner: \"on means 5min sun\"); E again puts it out early. Then the night comes back with its moon where its clock has it. A sun already up keeps to the new time.",
        "D-125", Now),
    // (D-130: wrecks and the dead clear out)
    row(K::WrecksClear, "wrecks_clear", "World", "a wreck left untouched clears after", "min", Num, (tidy::WRECKS_MIN, 0.0, 480.0, 1.0),
        "A wrecked vehicle (blown up, its engine dead, or two in five of its panels off) that nobody has driven, pushed, held or hit for this long goes, with the panels it shed, once no player is near it and none looks its way; it waits for that as long as it takes (0: never). Someone in it, it stays. A restart clears every one.",
        "D-130", Now),
    row(K::DeadClear, "dead_clear", "World", "the dead left untouched clear after", "min", Num, (tidy::DEAD_MIN, 0.0, 480.0, 1.0),
        "A zombie's remains, a dead player's body and every severed part that nobody has moved, held or hit for this long go, once no player is near and none looks their way; they wait for that as long as it takes (0: never). A restart clears them all.",
        "D-130", Now),
    // (D-133: the dump truck's hoist)
    row(K::DumpTip, "dump_tip", "Vehicles", "the dump truck's bed tips at", "°/s", Num, (crate::dump::TIP_SPEED, 0.5, 45.0, 0.5),
        "How fast its hoist raises the bed to its 50 degrees, and lowers it, after L in the driver's seat; it eases onto the angle at the end. Applies to every dump truck now.",
        "D-133", Now),
    row(K::DumpHoist, "dump_hoist", "Vehicles", "the dump truck's hoist turns the bed with at most", "kN·m", Num, (crate::dump::HOIST, 10.0, 1000.0, 5.0),
        "The most its hoist turns the bed about its hinge with, and holds it with: a load heavier than this lifts is not lifted, and one dropped on a raised bed pushes it down. Applies to every dump truck now.",
        "D-133", Now),
    // (D-134: the helicopter's assist)
    row(K::HeliAssist, "heli_assist", "Vehicles", "the helicopter's assist flies it", "", Bool, (1.0, 0.0, 1.0, 1.0),
        "On, W and S ask for a climb or a descent (nothing pressed holds its height), the mouse for a tilt (in the middle, level, leaning against its drift until it hovers), A and D for a turn, and the assist works the collective, the cyclic and the pedals to get them. Off, W and S move the collective lever, the mouse tilts the disc and A and D are the pedals, as a pilot's hands and feet. Applies at once.",
        "D-134", Now),
    // (D-139: a bite's turn)
    row(K::TurnSecs, "turn_secs", "Horde", "bitten, you turn after", "s", Num, (wounds::TURN_SECS, 3.0, 120.0, 1.0),
        "A zombie's bite turns you into one this long after, unless the hospital heals you first; your view reddens and warps more and more as it comes (the owner: \"20s with increasingly reddening and distortion\"). Other injuries still kill in 10 s. For bites after a change.",
        "D-139", New),
    // (D-136's addition: the owner, "race laps should default to one, but a setting is good")
    row(K::RaceLaps, "race_laps", "World", "a race on the race track is", "laps", Int, (1.0, 1.0, 20.0, 1.0),
        "How many laps a race started at the switch by the pole box runs; the buttons beside that switch set the next race's from here. A race already under way keeps its own.",
        "D-136", Now),
    // (D-143: the owner, "automated trash trucks that clean the roads of gibs and debris")
    row(K::TrashTrucks, "trash_trucks", "Vehicles", "trash trucks on patrol", "", Int, (2.0, 0.0, 2.0, 1.0),
        "How many trash trucks drive themselves round the town's streets from their depot in the south-west, picking up the dead lying in the road into their hoppers; 0 none. One more is made at its depot when this rises, and one is taken off the streets when it falls (once nobody is in it or near it). Applies within a second.",
        "D-143", Now),
    row(K::Cabs, "cabs", "Vehicles", "cybercabs", "", Int, (2.0, 0.0, 4.0, 1.0),
        "How many self-driving cybercabs wait at their ranks (by the fountain where players start, and downtown) to take riders where they pick on the screen inside; 0 none. One more is made at its rank when this rises, and one is taken away when it falls (once nobody is in it or near it). Applies within a second.",
        "D-148", Now),
    // (D-147: the owner, "an automated towtruck to take broken abandoned cars away")
    row(K::TowTrucks, "tow_trucks", "Vehicles", "tow trucks looking for cars", "", Int, (1.0, 0.0, 2.0, 1.0),
        "How many tow trucks drive themselves round the town's streets from the junk yard by the factory, towing broken cars and cars left abandoned in the street to it; 0 none. One more is made at its home in the yard when this rises, and one is taken off the streets when it falls (once nobody is in it or near it). Applies within a second.",
        "D-147", Now),
    row(K::AbandonedAfter, "abandoned_after", "Vehicles", "a car left alone in the street is abandoned after", "min", Num, (10.0, 1.0, 120.0, 1.0),
        "A car that still runs, moved from where the world first had it and left standing in a street with nobody within 30 m for this long, is abandoned, and a tow truck takes it to the junk yard. Parked cars where the town, the lot or a home put them are left alone.",
        "D-147", Now),
    // (D-146's addition: the owner's switch for the court house's kiosks; no kiosk shows it)
    row(K::CourtClosed, "court_closed", "Court house", "the court house's kiosks only read", "", Bool, (0.0, 0.0, 1.0, 1.0),
        "On, nobody changes a setting at the court house's kiosks (they show them read-only); off, anyone in the game standing at one changes its settings that take hold without a restart, held to the kiosks' own ranges. GORYMATTER_COURT_CLOSED=1 in the server's environment holds them read-only whatever this says. What was changed there is listed below, and can be put back.",
        "D-146", Now),
    // (D-145)
    row(K::RoadsterBattery, "roadster_battery", "Vehicles", "the roadster's battery", "kWh", Num, (crate::roadster::BATTERY, 1.0, 50.0, 0.5),
        "What a full battery holds in the roadster; applies to its capacity now (its charge stays the share of full it was). Flat out from a standstill it limps at 5% left. A charging post fills it in the same time as the cyber truck's.",
        "D-145", Now),
    row(K::RoadsterRefill, "roadster_refill", "Vehicles", "the roadster's air refills from empty in", "s", Num, (crate::roadster::REFILL_SECS, 5.0, 600.0, 5.0),
        "Its compressor fills the vessel that feeds its thrusters while its motor is on and no thruster has fired for a moment.",
        "D-145", Now),
    // (D-165: the owner, "maaaybe some debris but certainly not all debris")
    row(K::TyreDebris, "tyre_debris", "Vehicles", "sharp debris punctures a tyre", "x", Num, (1.0, 0.0, 5.0, 0.1),
        "How likely a tyre rolling over the broken glass a car's window leaves on the road is to go flat, as a multiple of the measured chance: 1 is one pass in ten; 0 never. Torn metal, crates, barrels, the dead and soft things never puncture a tyre. Applies at once.",
        "D-165", Now),
    // (D-176)
    row(K::TownDay, "town_day", "World", "the town's day", "", Int, (-1.0, -1.0, 3650.0, 1.0),
        "The town changes at 4 am, two of its 28 plots a day, all new in 14 days: -1 follows the clock (the plots' seeds kept in the state folder), a number freezes the town on that day (0: the town as generated; 7, 14: as the days would have made it, nobody in the way).",
        "D-176", Restart),
    // (D-184: the owner, "if you find a way to get the creeping glue idea working then maybe")
    row(K::WebCreep, "web_creep", "Spider", "a web's glue creeps", "", Bool, (0.0, 0.0, 1.0, 1.0),
        "Off, a spider's web holds a player, a bike or a bat until its strands are cut (the sword, a round) or torn (a car). On, what a strand holds slips through its glue at its pull (the strand's pull over 500 N·s/m) and is let go once it has slipped 1.2 m, the strand whole. Applies at once.",
        "D-184", Now),
    // (D-186: the owner, "slight hills and elevation changes, nothing huge, just some general
    // unevenness ... consider it a poc"; its addition, a height: "let's try 1m for now")
    row(K::Hills, "hills", "World", "gentle hills in the town", "m", Num, (0.0, 0.0, 2.0, 0.25),
        "How high the town's ground rises and falls (a few swells and hollows, faded to level at the town's edge, at most 2.25% steep for each metre), everything in it set on the ground and every door meeting the street, level or up steps. 0 is level, as the town always was; 1 is the height to try. Applies at the next restart or the town's next full regeneration.",
        "D-186", Restart),
    // (D-188: fires burn as long as real ones; the owner may want them quicker)
    row(K::FirePace, "fire_pace", "World", "fire burns this many times faster than real fire", "×", Num, (1.0, 1.0, 20.0, 0.5),
        "Fire's clock against the world's: at 1 a wooden crate burns as long as a real one (minutes), its fire growing, spreading and going out as real fires do; at 4 all of it four times as fast. Applies at once.",
        "D-188", Now),
    // (D-188's addition: the owner, "i think bad car crashes should catch fire")
    row(K::CrashFire, "crash_fire", "Vehicles", "a crash starts a fire from", "km/h", Num, (fire::CRASH_FIRE, 30.0, 200.0, 5.0),
        "A car that loses this much of its speed within a quarter second has crashed hard enough to burn: hit at the front, its engine bay catches; at the back or a side, its petrol tank tears and the crash's sparks light what spills (an electric has none). A ram past the blow-up speed blows it up as before. Applies at once.",
        "D-188", Now),
    // (D-198: the owner, "maybe you should set them fly out, and hit the targets ... maybe gravity
    // pulls the bullets eventually? maybe they can ricochet?")
    row(K::FlyingRounds, "flying_rounds", "Rules", "rounds fly", "", Bool, (1.0, 0.0, 1.0, 1.0),
        "On, every round flies at its gun's real speed (the pistol's 805 mph, the rifle's 1,900, a pellet's 895), falling as it goes, its sights zeroed at one distance (the pistol's and the shotgun's 25 m, the rifle's 100 m), and glances off steel, a car's metal, concrete and asphalt when it meets them shallow enough; the recoil comes from what leaves the gun. Off, a round is the instant straight line it was (D-65). Applies to the next shot.",
        "D-198", Now),
    // (D-203: the owner, "we can try sonnet model, but let's be clear what model it's used because i
    // might want to switch to a higher one"; no kiosk shows it)
    row(K::DarkModel, "dark_model", "Dark magic", "the model dark magic asks", "", Int, (0.0, 0.0, 2.0, 1.0),
        "Which Claude model the caster asks for a spell: 0 Sonnet 5.5, 1 Opus 5.5 (the best, twice the price), 2 Haiku 5.5 (the cheapest). The spell list shows it beside dark magic, and every cast's line names the model that answered and what it cost. The caster stops at its monthly budget; then the local model answers if one is set, else the magic is spent until next month. Applies to the next cast.",
        "D-203", Now),
    // (D-205: the owner, 2026-11-14: "a black attack helicopter with dual chain guns"; on since his
    // verdict on its films, 2026-11-26: "attack helicopter great")
    row(K::Gunship, "gunship", "Vehicles", "the robots' attack helicopter", "", Bool, (1.0, 0.0, 1.0, 1.0),
        "On, the black robots keep an attack helicopter on a pad in their base: it lifts off only to hunt whoever is targeted for termination, fires its two chain guns at them from off and above, and flies home after five minutes or when there is nobody to hunt. Rounds bring it down: one rifle round in its fuel cell under its belly, or many in its engines, its tail rotor or its tail boom. Landed, E at its door takes it. Applies when the server starts again.",
        "D-205", Restart),
    // (D-207: the owner, 2026-11-27: "robot faction certainly", "let's do the robot dog first, see
    // how that fire goes"; on since his word of 2026-11-28: "robot dog should be on for all but can
    // go to sleep if no one is around")
    row(K::Firedog, "firedog", "Rules", "the robots' fire dog", "", Bool, (1.0, 0.0, 1.0, 1.0),
        "On, a black four-legged robot with a flame thrower on its back walks a round outside the robots' base, and sleeps where it stands while no player is within 60 m. It burns zombies and spiders it sees, and players when they provoke it (a shot or a punch at it or at a robot near it, or getting inside the base's north yard, which provokes the robots too) or when the robots are after them. One rifle round in its fuel tank blows it up; unable to move for 25 seconds, it blows itself up. A fresh one comes three minutes after one is lost.",
        "D-207", Restart),
    // (D-212: the owner, 2026-12-02, "the robot hack is precise and few"; the hold "a few seconds")
    row(K::HackHold, "hack_hold", "Hands and the wand", "the hack spell takes", "s", Num, (hack::HOLD, 0.5, 15.0, 0.5),
        "How long the hack spell (6) must be held on a robot, a police robot on foot or the fire dog, the aim kept on it and nothing in the way, before it is yours; losing the aim or the line starts it again. Applies at once.",
        "D-212", Now),
    row(K::HackDetect, "hack_detect", "Hands and the wand", "the robots find a hacked one after", "s", Num, (hack::DETECT, 1.0, 120.0, 1.0),
        "How long a hacked robot works for its hacker before the other robots know (at once if it strikes one of them): then every robot within 40 m goes after it, strikes it and tries to take it back. Applies at once.",
        "D-212", Now),
    row(K::HackPurge, "hack_purge", "Hands and the wand", "found, a hacked robot is purged after", "s", Num, (hack::PURGE, 5.0, 600.0, 5.0),
        "Once the robots know of a hacked one, its hack is cleared from the network in this long, and quicker for each robot of theirs within 2.5 m of it: then it is theirs again. Applies at once.",
        "D-212", Now),
    // (D-213: the owner, 2026-12-02, "roams, rare, only appears after playing for a while, after
    // lots of activity in the city, ignores the race track"; "yes, but there should be a rate
    // limiter, throttle, cool down thingy"; "not sure how to kill her, something with fire")
    row(K::Witch, "witch", "World", "the witch", "", Bool, (1.0, 0.0, 1.0, 1.0),
        "On, a witch may come at night after a while of play and a lot of activity in the town (shots, crashes, blasts, fires, deaths), never at the race track: a tall ragged figure in a hood who keeps to dark places and out of sight, laughs in the distance, stacks little towers of stones near where you have been, and herds zombies to stand facing corners. Knock a tower down and she screams and comes for you. Only fire hurts her. Off, she leaves and does not come. Applies at once.",
        "D-213", Now),
    row(K::WitchAfter, "witch_after", "World", "the witch comes after playing", "s", Num, (900.0, 0.0, 7200.0, 30.0),
        "How long players must have been in the world (since she last left, or since it started) before the witch may come. Applies at once.",
        "D-213", Now),
    row(K::WitchActivity, "witch_activity", "World", "the witch comes after activity of", "points", Num, (150.0, 0.0, 5000.0, 10.0),
        "How much has gone on in the town before the witch may come (since she last left): a shot, a crash, glass or a cut 1 point; a fire catching or a punch 2; something burnt to death, a body gibbed or crushed, a barrel burst 3; a bite, a robot or the fire dog destroyed 5; a blast that blows up a car or the helicopter 8. Nothing beyond the highway counts (the race track). Past this and the time played she comes at night at one chance in four every 30 seconds. Applies at once.",
        "D-213", Now),
    row(K::WitchStay, "witch_stay", "World", "the witch stays", "s", Num, (300.0, 30.0, 3600.0, 30.0),
        "How long the witch stays once she comes, before she walks off out of sight and is gone (her time starts again when she screams and comes for someone). Applies at once.",
        "D-213", Now),
    row(K::WitchHerdEvery, "witch_herd_every", "World", "the witch herds zombies at most every", "s", Num, (60.0, 5.0, 900.0, 5.0),
        "How often at most the witch casts the herd spell on zombies near her or near the one she comes for: they walk to corners and stand facing them until she sends them. Applies at once.",
        "D-213", Now),
    row(K::WitchBurn, "witch_burn", "World", "the witch burns to death at", "x a player's", Num, (3.0, 0.5, 20.0, 0.5),
        "How much fire kills the witch, as a share of the burn that kills a player (Eisenberg's half lethal dose): blows and rounds do her no harm, but burning petrol, a burning wreck, a barrel or the fire dog's flame can catch her, and she burns on. Applies at once.",
        "D-213", Now),
    // (D-213's second addition: the owner, "i don't think she kills anyone directly, indirectly with
    // spells and physics, although maybe a slight pulling sucking draw when close that can pull
    // players (or anything else) into danger")
    row(K::WitchPull, "witch_pull", "World", "the witch's draw", "m/s", Num, (1.5, 0.0, 5.0, 0.1),
        "How hard the witch draws what is near her: a player standing at her side is drawn toward her at this speed (their own walk added to it, so they can walk away against it), less and less farther off, nothing at her reach; zombies, the dead, loose things and vehicles feel as many m/s² of their own weight her way. Enough to pull someone into danger, never a grip. 0 none. Applies at once.",
        "D-213", Now),
    row(K::WitchPullReach, "witch_pull_reach", "World", "the witch's draw reaches", "m", Num, (7.0, 1.0, 20.0, 0.5),
        "How far from the witch her draw reaches; it fades from her side to nothing here. Applies at once.",
        "D-213", Now),
    // (D-214: triage. The owner, 2026-12-04: "let's just work through systematically and see what
    // features could be toggled or feature flagged". Every one at its default is the game as it
    // was; `bare` masks the stored values (`bare_mask`), it never writes over them)
    row(K::Bare, "bare", "Triage", "bare town", "", Bool, (0.0, 0.0, 1.0, 1.0),
        "On, everything optional is off at once, whatever its own setting says: no zombies, spiders, webs, robots' base, police robots, helicopter, fire dog, bats, witch, cabs, tow or trash trucks, no hills, the town frozen on its first day, no fire, and the car changes since 14 November that have a switch off (springs, treads, sizes, sprung bumpers, cabin cage, bent axles, crash bodies, stuck in a wreck, engine heat, the crush rule, doors and get-ups along a path). The town, its parked cars, walking, guns, getting in and driving stay. Nothing stored is changed: off again, every setting is as it was. The seven switches below bring groups back over it. Whole only after a restart (creatures, the base, the town and the cars are made at the start); at once for the rest.",
        "D-214", Restart),
    row(K::BackDriving, "back_driving", "Triage", "over bare, 1: driving changes back", "", Bool, (0.0, 0.0, 1.0, 1.0),
        "With bare on, gives back their own settings to: car_springs, tread_middle, car_size, player_paths. Nothing without bare.",
        "D-214", Restart),
    row(K::BackCarDamage, "back_car_damage", "Triage", "over bare, 2: car damage back", "", Bool, (0.0, 0.0, 1.0, 1.0),
        "With bare on, gives back their own settings to: sprung_bumpers, cabin_cage, bent_axles, crash_bodies, stuck_in_wreck, engine_heat, crush_rule, fire. Nothing without bare.",
        "D-214", Restart),
    row(K::BackZombies, "back_zombies", "Triage", "over bare, 3: zombies back", "", Bool, (0.0, 0.0, 1.0, 1.0),
        "With bare on, gives back their own settings to: horde, horde_start. Nothing without bare.",
        "D-214", Restart),
    row(K::BackSpiders, "back_spiders", "Triage", "over bare, 4: spiders back", "", Bool, (0.0, 0.0, 1.0, 1.0),
        "With bare on, gives back their own settings to: spiders, webs. Nothing without bare.",
        "D-214", Restart),
    row(K::BackRobots, "back_robots", "Triage", "over bare, 5: robots back", "", Bool, (0.0, 0.0, 1.0, 1.0),
        "With bare on, gives back their own settings to: robot_base, police_cars, police_bikes, gunship, firedog. Nothing without bare.",
        "D-214", Restart),
    row(K::BackTown, "back_town", "Triage", "over bare, 6: town systems back", "", Bool, (0.0, 0.0, 1.0, 1.0),
        "With bare on, gives back their own settings to: cabs, trash_trucks, tow_trucks, bats, hills, town_day. Nothing without bare.",
        "D-214", Restart),
    row(K::BackSpells, "back_spells", "Triage", "over bare, 7: the witch back", "", Bool, (0.0, 0.0, 1.0, 1.0),
        "With bare on, gives back its own setting to: witch. The spells on 6 are never off (nothing of theirs runs unless cast). Nothing without bare.",
        "D-214", Now),
    row(K::CarSprings, "car_springs", "Triage", "springs that carry the whole car (22 Nov)", "", Bool, (1.0, 0.0, 1.0, 1.0),
        "Off, the sedan, hatchback, police car, muscle car and jeep2 stand on their springs' numbers of 14 November (on their bump stops). For cars made after the change: a restart for all of them.",
        "D-204", New),
    row(K::TreadMiddle, "tread_middle", "Triage", "tyres push at their treads' middles (22 Nov)", "", Bool, (1.0, 0.0, 1.0, 1.0),
        "Off, every car's tyres push where Jolt's cast finds the ground, as on 14 November (an awake parked car rocks and never rests). Jolt's anti-roll change stays either way. For cars made after the change: a restart for all of them.",
        "D-204", New),
    row(K::CarSize, "car_size", "Triage", "car sizes of 27 Nov (7 to 21% bigger)", "", Bool, (1.0, 0.0, 1.0, 1.0),
        "Off, the sedan, police car, wagon, saloon, hatchback, mini and muscle car are made at their files' own lengths, as on 14 November. The leant-back driver's pose made for the bigger cars stays (the old pose is not in the code), so a driver may show through the smaller car. Only at a restart.",
        "D-202", Restart),
    row(K::PlayerPaths, "player_paths", "Triage", "in and out of cars along a path (18 Nov)", "", Bool, (1.0, 0.0, 1.0, 1.0),
        "Off, you are in the seat, out of the car, on or off a bike and up off the ground at once, as on 14 November: no walk to the doorway, no squeeze, no kneel; with it off nobody is ever stuck in a wreck. E still opens a door first. Applies at once (a move under way finishes).",
        "D-193", Now),
    row(K::SprungBumpers, "sprung_bumpers", "Triage", "sprung bumpers (22 Nov)", "", Bool, (1.0, 0.0, 1.0, 1.0),
        "Off, the nine cars with sprung bumpers have none: each bumper crushes as far as it did on 14 November. The sedan's bumpers stay 5 cm narrower. For cars made after the change: a restart for all of them.",
        "D-202", New),
    row(K::CabinCage, "cabin_cage", "Triage", "cabin cage in the sedan, police car and wagon (28 Nov)", "", Bool, (1.0, 0.0, 1.0, 1.0),
        "Off, no car is made with a cabin cage: the plain car of before. For cars made after the change: a restart for all of them.",
        "D-202", New),
    row(K::BentAxles, "bent_axles", "Triage", "bent axles and wheels knocked off (19 Nov)", "", Bool, (1.0, 0.0, 1.0, 1.0),
        "Off, a blow at a wheel bends nothing and knocks no wheel off. What is already bent or off stays so. Applies at once.",
        "D-200", Now),
    row(K::CrashBodies, "crash_bodies", "Triage", "a crash throws you about inside the car (15 Nov)", "", Bool, (1.0, 0.0, 1.0, 1.0),
        "Off, a body thrown loose in a crash passes through its own car's glass, doors and roof and no cabin floor holds it, as before. The dead still stay in their seats and getting out at speed still tumbles (no switch: the old code is gone). For crashes after the change.",
        "D-171", New),
    row(K::StuckInWreck, "stuck_in_wreck", "Triage", "stuck in a wreck (18 Nov)", "", Bool, (1.0, 0.0, 1.0, 1.0),
        "Off, a car whose doors will not open lets you out at once the old way: nobody is stuck, no wreck heats to a fire for trapping someone. Applies at once.",
        "D-196", Now),
    row(K::EngineHeat, "engine_heat", "Triage", "engines and motors overheat (17 Nov)", "", Bool, (1.0, 0.0, 1.0, 1.0),
        "Off, no engine or electric motor heats, smokes or catches fire from being driven hard, and the dial stays where it is. The blow-up from over-revving that this replaced does not come back (the old code is gone). Applies at once.",
        "D-188", Now),
    row(K::CrushRule, "crush_rule", "Triage", "heavy things coming down crush a player (29 Nov)", "", Bool, (1.0, 0.0, 1.0, 1.0),
        "Off, nothing kills by coming down on a player. Applies at once.",
        "D-209", Now),
    row(K::Fire, "fire", "Triage", "fire (16 Nov)", "", Bool, (1.0, 0.0, 1.0, 1.0),
        "Off, nothing catches, spreads or burns anyone: no crash fires, no petrol from a torn tank, no overheating, the fire spell lights nothing. What is alight stops where it is. The barrels' own flames are older and stay. Applies at once.",
        "D-188", Now),
    row(K::Webs, "webs", "Triage", "spider webs (16 Nov)", "", Bool, (1.0, 0.0, 1.0, 1.0),
        "Off, spiders spin no webs and the webs there hold nothing. Applies at once.",
        "D-184", Now),
    row(K::RobotBase, "robot_base", "Triage", "the robots' base (16 Nov)", "", Bool, (1.0, 0.0, 1.0, 1.0),
        "Off, the base is not built: no walls, tower, cells, guards or black motorbikes, and so no helicopter and no fire dog. Only at a restart.",
        "D-189", Restart),
    row(K::PoliceCars, "police_cars", "Triage", "police cars driven by robots (18 Nov)", "", Int, (crate::police::CARS as f32, 0.0, 4.0, 1.0),
        "How many the robots drive about the roads; 0 none (PLAY_POLICE, when set, still wins). The town's own parked police car is older and stays. Only at a restart.",
        "D-191", Restart),
    row(K::PoliceBikes, "police_bikes", "Triage", "police motorbikes ridden by robots (18 Nov)", "", Int, (crate::police::BIKES as f32, 0.0, 4.0, 1.0),
        "How many the robots ride about the roads; 0 none (PLAY_POLICE, when set, still wins). Only at a restart.",
        "D-191", Restart),
    row(K::Bats, "bats", "Triage", "bats (15 Nov)", "", Bool, (1.0, 0.0, 1.0, 1.0),
        "Off, no bats are made. Only at a restart.",
        "D-181", Restart),
    row(K::PlayersCollide, "players_collide", "Triage", "players collide and push (15 Nov)", "", Bool, (1.0, 0.0, 1.0, 1.0),
        "Off, players pass through each other as on 14 November: no blocking, no push, nobody moved aside to fit. For players made after the change (joining, starting again, getting out of a car).",
        "D-170", New),
    row(K::FallDamage, "fall_damage", "Triage", "falls hurt (15 Nov)", "", Bool, (1.0, 0.0, 1.0, 1.0),
        "Off, a fall from any height lands you on your feet, as on 14 November: no roll from 4 m, no death from 10 m, and a thrown body's hard landing does not kill. Applies at once.",
        "D-175", Now),
    // (D-168's addition: the owner, 2026-12-04, "yes town should go quiet when nobody online")
    row(K::QuietEmpty, "quiet_empty", "World", "the town goes quiet when nobody is on", "", Bool, (1.0, 0.0, 1.0, 1.0),
        "On, while no player is in the world the robots' police cars and bikes and the tow and trash trucks brake to a stop and are parked where they are, and no zombie rises from the town's holes; what still moves comes to rest and sleeps. When someone joins, everything goes on from where it stopped. Off, the town carries on with nobody there. Applies at once.",
        "D-168", Now),
];

/// What `bare` turns off (D-214): the setting, what it reads as while bare is on, and the
/// switch that gives it back its own value.
pub(crate) const BARE: [(K, f32, K); 28] = [
    (K::CarSprings, 0.0, K::BackDriving),
    (K::TreadMiddle, 0.0, K::BackDriving),
    (K::CarSize, 0.0, K::BackDriving),
    (K::PlayerPaths, 0.0, K::BackDriving),
    (K::SprungBumpers, 0.0, K::BackCarDamage),
    (K::CabinCage, 0.0, K::BackCarDamage),
    (K::BentAxles, 0.0, K::BackCarDamage),
    (K::CrashBodies, 0.0, K::BackCarDamage),
    (K::StuckInWreck, 0.0, K::BackCarDamage),
    (K::EngineHeat, 0.0, K::BackCarDamage),
    (K::CrushRule, 0.0, K::BackCarDamage),
    (K::Fire, 0.0, K::BackCarDamage),
    (K::Horde, 0.0, K::BackZombies),
    (K::HordeStart, 0.0, K::BackZombies),
    (K::Spiders, 0.0, K::BackSpiders),
    (K::Webs, 0.0, K::BackSpiders),
    (K::RobotBase, 0.0, K::BackRobots),
    (K::PoliceCars, 0.0, K::BackRobots),
    (K::PoliceBikes, 0.0, K::BackRobots),
    (K::Gunship, 0.0, K::BackRobots),
    (K::Firedog, 0.0, K::BackRobots),
    (K::Cabs, 0.0, K::BackTown),
    (K::TrashTrucks, 0.0, K::BackTown),
    (K::TowTrucks, 0.0, K::BackTown),
    (K::Bats, 0.0, K::BackTown),
    (K::Hills, 0.0, K::BackTown),
    (K::TownDay, 0.0, K::BackTown),
    (K::Witch, 0.0, K::BackSpells),
];

/// `v` as the game reads it: with `bare` on, each of `BARE`'s settings reads as off unless its
/// group was brought back; with it off, `v` itself.
pub(crate) fn bare_mask(mut v: Values) -> Values {
    if v.0[K::Bare as usize] >= 0.5 {
        for (k, off, back) in BARE {
            if v.0[back as usize] < 0.5 {
                v.0[k as usize] = off;
            }
        }
    }
    v
}

/// A setting as the settings file has it now, `bare` over it: for what is decided before the
/// game is made (the town's parts, the cars' sizes). Its default with no file (a test).
pub(crate) fn at_start(k: K) -> f32 {
    static V: OnceLock<Values> = OnceLock::new();
    V.get_or_init(|| Live::open(path_from_env()).v).0[k as usize]
}

/// One value of each setting, in `K`'s order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Values(pub(crate) [f32; COUNT]);

impl Default for Values {
    fn default() -> Self {
        Values(std::array::from_fn(|i| SPECS[i].default))
    }
}

impl Spec {
    /// `v` in this setting's range and kind; none if it is not a number.
    pub(crate) fn clamp(&self, v: f32) -> Option<f32> {
        if !v.is_finite() {
            return None;
        }
        let v = v.clamp(self.min, self.max);
        Some(match self.kind {
            Kind::Num => v,
            Kind::Int => v.round(),
            Kind::Bool => (v >= 0.5) as u8 as f32,
        })
    }

    fn key_of(key: &str) -> Option<&'static Spec> {
        SPECS.iter().find(|s| s.key == key)
    }
}

// ---------------------------------------------------------------- the server's published copy

static SERVING: AtomicBool = AtomicBool::new(false);
static PUBLISHED: [AtomicU32; COUNT] = [const { AtomicU32::new(0) }; COUNT];

/// This process is the game server: its game's settings are published for the free functions
/// that read `now` (called once, before the game is made).
pub(crate) fn serving() {
    SERVING.store(true, Ordering::SeqCst);
}

fn publish(v: &Values) {
    if SERVING.load(Ordering::SeqCst) {
        for (i, x) in v.0.iter().enumerate() {
            PUBLISHED[i].store(x.to_bits(), Ordering::SeqCst);
        }
    }
}

/// A setting as the server has it (its default in a test, which never serves).
pub(crate) fn now(k: K) -> f32 {
    if SERVING.load(Ordering::SeqCst) {
        f32::from_bits(PUBLISHED[k as usize].load(Ordering::SeqCst))
    } else {
        SPECS[k as usize].default
    }
}

// ---------------------------------------------------------------- the game's settings

/// The settings a walker's step reads.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Foot {
    pub(crate) walk: f32,
    pub(crate) run: f32,
    pub(crate) jump: f32,
    pub(crate) gravity: f32,
    pub(crate) reach: f32,
    pub(crate) grabbed: f32,
    pub(crate) ground_accel: f32,
    pub(crate) air_accel: f32,
    pub(crate) friction: f32,
    pub(crate) hop_top: f32,
}

/// What a lab page or a player asks of the game loop, and where its answer goes.
pub(crate) struct Ask {
    pub(crate) req: Req,
    pub(crate) reply: Sender<Value>,
}

/// What can be asked (D-75, D-76).
pub(crate) enum Req {
    /// The settings, and a change to them.
    Settings(Option<Change>),
    /// What the game counts, and the server's health.
    Stats,
    /// The world restarted (the owner's).
    Restart,
    Feedback {
        from: report::By,
        text: String,
    },
    Weird {
        from: report::By,
        note: String,
        view: Value,
    },
    WeirdNote {
        from: report::By,
        id: u64,
        text: String,
    },
}

/// A change a page asks for.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Change {
    Set(Vec<(K, f32)>),
    Reset(Vec<K>),
    ResetAll,
    /// The night's clock to this place (0 moonrise, to 1).
    Night(f64),
    /// Every car in the lot made fresh (for the engine power).
    RespawnLot,
    /// The settings changed at the court house's kiosks put back (D-146's addition).
    CourtUndo,
    /// A dark magic cast lifted by the owner (D-203).
    CastLift(u32),
    /// Dark magic casts to publish, with the owner's words (D-203): the game answers with the plan,
    /// the request's own thread writes the branch, then `CastPublished` marks them.
    CastPublish(Vec<u32>, String),
    CastPublished(Vec<u32>, String),
}

/// The settings a game runs with, where they are kept, and the night's clock.
pub(crate) struct Live {
    /// What the game runs with: the owner's (`base`, kept in the file) with the court house's
    /// kiosks' changes over them (`layer`, D-146's addition: in memory only, gone at a restart or
    /// once the server has stood empty a while).
    pub(crate) v: Values,
    base: Values,
    layer: [Option<f32>; COUNT],
    path: Option<PathBuf>,
    seen: Option<(SystemTime, u64)>,
    /// The moon's place in its night, 0 (moonrise) to 1.
    pub(crate) moon: f64,
    pub(crate) sky_due: bool,
    /// `PLAY_HORDE` chose the horde: the refill target is its own, not the setting's.
    pub(crate) horde_scripted: bool,
}

impl Default for Live {
    fn default() -> Self {
        Live {
            v: Values::default(),
            base: Values::default(),
            layer: [None; COUNT],
            path: None,
            seen: None,
            moon: MOON_START,
            sky_due: true,
            horde_scripted: false,
        }
    }
}

/// Where the settings are kept: `GORYMATTER_SETTINGS`, else `settings.json` in
/// `GORYMATTER_STATE`; none (memory only) with neither, and in tests unless a test names one.
pub(crate) fn path_from_env() -> Option<PathBuf> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty());
    let named = var("GORYMATTER_SETTINGS").map(PathBuf::from);
    if cfg!(test) {
        return named;
    }
    named.or_else(|| var("GORYMATTER_STATE").map(|s| PathBuf::from(s).join("settings.json")))
}

fn stamp(path: &Path) -> Option<(SystemTime, u64)> {
    fs::metadata(path)
        .ok()
        .and_then(|m| Some((m.modified().ok()?, m.len())))
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(suffix);
    PathBuf::from(s)
}

/// The file's changed settings by key (clamped; unknown keys left out); none without a file.
fn read_file(path: &Path) -> Result<BTreeMap<String, f32>, String> {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(e) => return Err(e.to_string()),
    };
    let v: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let set = v
        .get("settings")
        .and_then(Value::as_object)
        .ok_or("no \"settings\" in it")?;
    Ok(set
        .iter()
        .filter_map(|(k, x)| {
            let s = Spec::key_of(k)?;
            Some((k.clone(), s.clamp(x.as_f64()? as f32)?))
        })
        .collect())
}

fn values_of(map: &BTreeMap<String, f32>) -> Values {
    let mut v = Values::default();
    for (k, x) in map {
        if let Some(s) = Spec::key_of(k) {
            v.0[s.k as usize] = *x;
        }
    }
    v
}

impl Live {
    /// The settings kept at `path` (none: memory only), published if this is the server.
    pub(crate) fn open(path: Option<PathBuf>) -> Live {
        let mut l = Live {
            path,
            ..Live::default()
        };
        if let Some(path) = &l.path {
            match read_file(path) {
                Ok(map) => {
                    l.base = values_of(&map);
                    l.v = bare_mask(l.base);
                    println!(
                        "play: world settings in {} ({} changed from their defaults)",
                        path.display(),
                        map.len()
                    );
                }
                Err(e) => eprintln!(
                    "play: {} does not read ({e}); the defaults until it is written",
                    path.display()
                ),
            }
            l.seen = stamp(path);
        }
        publish(&l.v);
        l
    }

    pub(crate) fn get(&self, k: K) -> f32 {
        self.v.0[k as usize]
    }

    /// A setting changed in a test (no file, no checks).
    #[cfg(test)]
    pub(crate) fn set_for_test(&mut self, k: K, v: f32) {
        self.v.0[k as usize] = v;
        self.base.0[k as usize] = v;
        // (and `bare` over it, D-214: nothing while it is off and was off)
        if k == K::Bare || self.base.0[K::Bare as usize] >= 0.5 {
            let mut own = self.v;
            for (k, _, _) in BARE {
                own.0[k as usize] = self.base.0[k as usize];
            }
            self.v = bare_mask(own);
        }
    }

    /// The owner's values with the court house's over them.
    fn overlay(&mut self) {
        let mut v = self.base;
        for (i, x) in self.layer.iter().enumerate() {
            if let Some(x) = x {
                v.0[i] = *x;
            }
        }
        self.v = bare_mask(v);
        publish(&self.v);
    }

    /// A setting changed at a court house kiosk (D-146's addition): over the owner's, in memory
    /// only, never written to the file.
    pub(crate) fn court_set(&mut self, k: K, x: f32) {
        if let Some(x) = SPECS[k as usize].clamp(x) {
            self.layer[k as usize] = Some(x);
            self.overlay();
        }
    }

    /// The court house's changes taken away: the owner's values again; whether there were any.
    pub(crate) fn court_clear(&mut self) -> bool {
        let had = self.layer.iter().any(Option::is_some);
        self.layer = [None; COUNT];
        self.overlay();
        had
    }

    /// Whether a setting is as a kiosk set it, over the owner's.
    pub(crate) fn court_has(&self, k: K) -> bool {
        self.layer[k as usize].is_some()
    }

    pub(crate) fn n(&self, k: K) -> u32 {
        self.get(k).max(0.0).round() as u32
    }

    pub(crate) fn on(&self, k: K) -> bool {
        self.get(k) >= 0.5
    }

    /// What a walker's step reads, taken once (its player is borrowed while it walks).
    pub(crate) fn foot(&self) -> Foot {
        Foot {
            walk: self.get(K::Walk),
            run: self.get(K::Run),
            jump: self.get(K::Jump),
            gravity: self.get(K::Gravity),
            reach: self.get(K::BeamReach),
            grabbed: self.get(K::GrabbedPace),
            ground_accel: self.get(K::GroundAccel),
            air_accel: self.get(K::AirAccel),
            friction: self.get(K::Friction),
            hop_top: self.get(K::HopTop),
        }
    }

    /// The wand's most pull, N.
    pub(crate) fn beam_force(&self) -> f32 {
        self.get(K::BeamForce) * 1000.0
    }

    /// A gun's magazine (the shotgun's tube) as the world has it, and whether every gun's
    /// reload needs no spares.
    pub(crate) fn mag(&self, kind: guns::Kind) -> u32 {
        self.n(match kind {
            guns::Kind::Pistol => K::MagPistol,
            guns::Kind::Rifle => K::MagRifle,
            guns::Kind::Shotgun => K::MagShotgun,
        })
        .max(1)
    }

    /// A setting in seconds as ticks.
    pub(crate) fn ticks(&self, k: K) -> u64 {
        (self.get(k) / DT).round().max(1.0) as u64
    }

    /// The change made: under the file's lock, the file read again, the change applied to it,
    /// a temp file renamed over it. Memory only: the change applied here.
    fn change(&mut self, c: &Change) -> io::Result<()> {
        let apply = |map: &mut BTreeMap<String, f32>| match c {
            Change::Set(list) => {
                for (k, x) in list {
                    let s = &SPECS[*k as usize];
                    if let Some(x) = s.clamp(*x) {
                        if x == s.default {
                            map.remove(s.key);
                        } else {
                            map.insert(s.key.to_string(), x);
                        }
                    }
                }
            }
            Change::Reset(list) => {
                for k in list {
                    map.remove(SPECS[*k as usize].key);
                }
            }
            Change::ResetAll => map.clear(),
            Change::Night(_)
            | Change::RespawnLot
            | Change::CourtUndo
            | Change::CastLift(_)
            | Change::CastPublish(..)
            | Change::CastPublished(..) => {}
        };
        // (an owner's change of a setting takes the court house's change of it away, D-146's
        // addition: what the owner sets is what holds)
        match c {
            Change::Set(list) => list
                .iter()
                .for_each(|(k, _)| self.layer[*k as usize] = None),
            Change::Reset(list) => list.iter().for_each(|k| self.layer[*k as usize] = None),
            Change::ResetAll => self.layer = [None; COUNT],
            _ => {}
        }
        let Some(path) = self.path.clone() else {
            let mut map: BTreeMap<String, f32> = SPECS
                .iter()
                .filter(|s| self.base.0[s.k as usize] != s.default)
                .map(|s| (s.key.to_string(), self.base.0[s.k as usize]))
                .collect();
            apply(&mut map);
            self.base = values_of(&map);
            self.overlay();
            return Ok(());
        };
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            fs::create_dir_all(dir)?;
        }
        let lock = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(with_suffix(&path, ".lock"))?;
        lock.lock()?;
        let mut map = match read_file(&path) {
            Ok(m) => m,
            Err(e) => {
                let bad = with_suffix(&path, ".bad");
                eprintln!(
                    "play: {} did not read ({e}); set aside as {}",
                    path.display(),
                    bad.display()
                );
                fs::rename(&path, &bad)?;
                BTreeMap::new()
            }
        };
        apply(&mut map);
        let text = serde_json::to_string_pretty(&json!({"version": 1, "settings": map}))
            .map_err(io::Error::other)?;
        let tmp = with_suffix(&path, &format!(".tmp-{}", std::process::id()));
        {
            let mut f = fs::File::create(&tmp)?;
            f.write_all(text.as_bytes())?;
            f.sync_all()?;
        }
        fs::rename(&tmp, &path)?;
        self.seen = stamp(&path);
        drop(lock);
        self.base = values_of(&map);
        self.overlay();
        Ok(())
    }

    /// The file read again if it changed since this server last read or wrote it (the other
    /// release's change): the values before, if they changed.
    fn sync(&mut self) -> Option<Values> {
        let path = self.path.as_ref()?;
        let now = stamp(path);
        if now == self.seen {
            return None;
        }
        let map = read_file(path).ok()?;
        self.seen = now;
        let before = self.v;
        self.base = values_of(&map);
        self.overlay();
        (self.v != before).then_some(before)
    }

    /// Every setting with its value, default, range, what it does, its decision and when it
    /// takes hold; and the night's clock.
    pub(crate) fn view(&self) -> Value {
        let rows: Vec<Value> = SPECS
            .iter()
            .map(|s| {
                json!({
                    "key": s.key, "group": s.group, "label": s.label, "unit": s.unit,
                    "kind": match s.kind { Kind::Num => "num", Kind::Int => "int", Kind::Bool => "bool" },
                    "value": self.v.0[s.k as usize], "default": s.default,
                    "court": self.layer[s.k as usize].is_some(), "owners": self.base.0[s.k as usize],
                    "bare": self.v.0[K::Bare as usize] >= 0.5
                        && BARE.iter().any(|(k, _, back)| *k == s.k && self.v.0[*back as usize] < 0.5),
                    "min": s.min, "max": s.max, "step": s.step,
                    "what": s.what, "decision": s.decision,
                    "applies": match s.applies { Applies::Now => "now", Applies::New => "new", Applies::Restart => "restart" },
                })
            })
            .collect();
        json!({"settings": rows, "night": (self.moon * 1000.0).round() / 1000.0,
               "kept": self.path.is_some()})
    }
}

impl Game {
    /// A page's change (none: only the view), made and kept; the settings as they are now.
    pub(crate) fn settings_cmd(&mut self, change: Option<Change>) -> Value {
        let mut said = String::new();
        let mut publish = None;
        if let Some(c) = change {
            let before = self.settings.v;
            match &c {
                Change::Night(t) => {
                    self.settings.moon = t.rem_euclid(1.0);
                    self.settings.sky_due = true;
                    said = "The night's clock is set.".into();
                    println!(
                        "play: settings: the night's clock to {:.3}",
                        self.settings.moon
                    );
                }
                Change::CourtUndo => {
                    said = self.court_undo();
                }
                Change::CastLift(id) => {
                    said = if self.dark_lift(*id, "the owner") {
                        format!("Cast {id} lifted.")
                    } else {
                        format!("No live cast {id}.")
                    };
                }
                Change::CastPublish(ids, words) => match self.publish_plan(ids, words) {
                    Ok(plan) => publish = Some(plan),
                    Err(e) => said = format!("Not published: {e}."),
                },
                Change::CastPublished(ids, branch) => {
                    self.mark_published(ids, branch);
                    said = format!("Published on the branch {branch}: not merged, not deployed.");
                }
                Change::RespawnLot => {
                    let (fresh, kept) = self.fresh_lot();
                    said = format!(
                        "{fresh} of the lot's cars made fresh{}",
                        if kept.is_empty() {
                            String::new()
                        } else {
                            format!("; {} left: {}", kept.len(), kept.join(" "))
                        }
                    );
                    println!("play: settings: {said}");
                }
                _ => match self.settings.change(&c) {
                    Ok(()) => {
                        for s in &SPECS {
                            let (a, b) = (before.0[s.k as usize], self.settings.get(s.k));
                            if a != b {
                                println!("play: settings: {} {a} → {b}", s.key);
                            }
                        }
                        said = "Saved.".into();
                    }
                    Err(e) => {
                        eprintln!("play: settings not written ({e})");
                        said = "Not saved: the settings file could not be written.".into();
                    }
                },
            }
            self.settings_applied(before);
        }
        let mut v = self.settings.view();
        // (and what was changed at the court house's kiosks, D-146's addition)
        v["court"] = self.court_changes();
        // (and dark magic's casts, D-203; a publish's plan for the request's thread to write)
        v["casts"] = self.dark.view(50);
        v["cast_history"] = self.dark.history_view(200);
        v["publishing"] = json!(crate::darkmagic::publish_repo().is_some());
        if let Some(p) = publish {
            v["publish_plan"] = p;
        }
        if !said.is_empty() {
            v["said"] = json!(said);
        }
        v
    }

    /// What a change of settings changes at once: the horde's refill target (unless
    /// `PLAY_HORDE` chose it), and the sky sent again.
    pub(crate) fn settings_applied(&mut self, before: Values) {
        if before.0[K::DarkModel as usize] != self.settings.get(K::DarkModel) {
            self.tell_dark_model();
        }
        if !self.settings.horde_scripted {
            self.horde = self.settings.n(K::Horde) as usize;
        }
        if before.0[K::RunNear as usize] != self.settings.get(K::RunNear) {
            self.run_near = self.settings.get(K::RunNear);
            self.run_far = self.run_near + RUN_KEEP;
        }
        let sky = [K::NightSecs, K::ClockRuns, K::Fog, K::Gore];
        if sky
            .iter()
            .any(|&k| before.0[k as usize] != self.settings.get(k))
        {
            self.settings.sky_due = true;
        }
    }

    /// Once a tick: the night's clock on, the file read again if the other release changed it,
    /// and the sky to every page each second (and when it changed).
    pub(crate) fn settings_tick(&mut self) {
        if self.settings.on(K::ClockRuns) {
            let night = self.settings.get(K::NightSecs).max(1.0) as f64;
            self.settings.moon = (self.settings.moon + DT as f64 / night).rem_euclid(1.0);
        }
        if self.tick % SYNC_EVERY == 0 {
            if let Some(before) = self.settings.sync() {
                println!("play: settings changed by the other release; read again");
                self.settings_applied(before);
            }
            self.settings.sky_due = true;
        }
        if std::mem::take(&mut self.settings.sky_due) && !self.players.is_empty() {
            let msg = self.sky_message();
            for p in &self.players {
                let _ = p.tx.send(Out::Text(msg.clone()));
            }
        }
    }

    /// The night as the pages draw it: the moon's place, how fast it moves (a share of the
    /// night a second, 0 when stopped), the fog; how much gore they draw (D-88); and the sun
    /// switch's sun, seconds left (D-125; 0 none).
    pub(crate) fn sky_message(&self) -> String {
        let s = &self.settings;
        let rate = if s.on(K::ClockRuns) {
            1.0 / s.get(K::NightSecs).max(1.0) as f64
        } else {
            0.0
        };
        json!({"t": "sky", "moon": s.moon, "rate": rate, "fog": s.get(K::Fog), "gore": s.get(K::Gore), "sun": self.sun_left(), "clear": s.get(K::DeadClear)})
            .to_string()
    }
}

// ---------------------------------------------------------------- who may change them

/// A request's head: its method, path, headers (names in lower case; a line folded onto the
/// one before is not a header of its own), the head in lower case, and where its body starts.
pub(crate) struct Head {
    pub(crate) method: String,
    pub(crate) path: String,
    pub(crate) headers: Vec<(String, String)>,
    lower: String,
    body_at: usize,
}

impl Head {
    pub(crate) fn parse(bytes: &[u8]) -> Option<Head> {
        let end = bytes.windows(4).position(|w| w == b"\r\n\r\n")?;
        let text = std::str::from_utf8(&bytes[..end]).ok()?;
        let mut lines = text.split("\r\n");
        let mut first = lines.next()?.split(' ');
        let method = first.next()?.to_string();
        let path = first.next()?.split('?').next()?.to_string();
        let headers = lines
            .filter(|l| !l.starts_with([' ', '\t']))
            .filter_map(|l| {
                let (n, v) = l.split_once(':')?;
                Some((n.trim().to_ascii_lowercase(), v.trim().to_string()))
            })
            .collect();
        Some(Head {
            method,
            path,
            headers,
            lower: text.to_ascii_lowercase(),
            body_at: end + 4,
        })
    }

    pub(crate) fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }

    fn content_length(&self) -> usize {
        self.header("content-length")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0)
    }

    /// The router's stamp: there exactly once (no copy a client slipped past it), on a line of
    /// its own, a tailnet address.
    pub(crate) fn stamped(&self) -> Option<IpAddr> {
        if self.lower.matches(STAMP).count() != 1 {
            return None;
        }
        let mut found = self.headers.iter().filter(|(n, _)| n == STAMP);
        let ip: IpAddr = found.next()?.1.parse().ok()?;
        (found.next().is_none() && tailnet(ip)).then_some(ip)
    }
}

/// Tailscale's addresses: 100.64.0.0/10 and fd7a:115c:a1e0::/48.
pub(crate) fn tailnet(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => {
            let o = a.octets();
            o[0] == 100 && (o[1] & 0xc0) == 64
        }
        IpAddr::V6(a) => {
            let s = a.segments();
            s[0] == 0xfd7a && s[1] == 0x115c && s[2] == 0xa1e0
        }
    }
}

/// This machine on the tailnet: its user, its addresses, its names.
#[derive(Clone, Debug)]
pub(crate) struct Me {
    pub(crate) user: u64,
    pub(crate) ips: Vec<IpAddr>,
    pub(crate) names: Vec<String>,
}

/// What Tailscale says (the CLI here; a stand-in in tests).
pub(crate) trait Tailnet {
    fn me(&self) -> Option<Me>;
    /// The user a tailnet peer is signed in as.
    fn user_of(&self, ip: IpAddr) -> Option<u64>;
}

/// Why a page may not change the settings (shown on it; never an address or a name).
pub(crate) mod why {
    pub(crate) const NOT_TAILNET: &str = "This request did not come in through the game's tailnet listener from a tailnet device (from the internet, or this machine), so it can only read.";
    pub(crate) const THIS_MACHINE: &str = "This machine itself cannot change them: a tunnel running here would come in the same way. Use another of your tailnet devices.";
    pub(crate) const NO_TAILSCALE: &str = "Tailscale did not answer on the server, so nobody can be checked, and nobody may change them.";
    pub(crate) const UNKNOWN: &str = "Tailscale does not know this device.";
    pub(crate) const OTHER_USER: &str =
        "This tailnet device is signed in as someone other than the server's owner.";
    pub(crate) const NOT_OURS: &str =
        "This page was not opened at the server's own tailnet name or address.";
    pub(crate) const NOT_PAGE: &str = "A change must come from the settings page itself.";
    pub(crate) const MAY: &str =
        "You may change these: this device is on the tailnet, signed in as the server's owner.";
    pub(crate) const OWNERS: &str =
        "What was sent is for the owner's own devices to read; yours was kept.";
}

/// The host a request was addressed to, without its port, lower case, no trailing dot.
fn host_of(h: &str) -> String {
    let h = h.trim().to_ascii_lowercase();
    let h = if let Some(rest) = h.strip_prefix('[') {
        rest.split(']').next().unwrap_or("").to_string()
    } else {
        match h.rsplit_once(':') {
            Some((a, p)) if p.chars().all(|c| c.is_ascii_digit()) => a.to_string(),
            _ => h,
        }
    };
    h.trim_end_matches('.').to_string()
}

/// Whose device a request came from, on the tailnet: the owner's (signed in as this machine's
/// user) or another's; its address (for a sender's rate, in memory, never written down).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Who {
    Owner,
    Peer,
}

/// Who sent this request, if it came through the router's tailnet listener from a tailnet
/// device other than this machine, at this machine's own tailnet name or address; why not.
pub(crate) fn who(head: &Head, t: &dyn Tailnet) -> Result<(Who, IpAddr), &'static str> {
    let Some(peer) = head.stamped() else {
        return Err(why::NOT_TAILNET);
    };
    let Some(me) = t.me() else {
        return Err(why::NO_TAILSCALE);
    };
    if me.ips.contains(&peer) {
        return Err(why::THIS_MACHINE);
    }
    let Some(user) = t.user_of(peer) else {
        return Err(why::UNKNOWN);
    };
    let host = head.header("host").map(host_of).unwrap_or_default();
    let ours = me.ips.iter().any(|ip| ip.to_string() == host)
        || me.names.iter().any(|n| n.to_ascii_lowercase() == host);
    if !ours {
        return Err(why::NOT_OURS);
    }
    Ok((
        if user == me.user {
            Who::Owner
        } else {
            Who::Peer
        },
        peer,
    ))
}

/// Whether a write came from the lab's own page: its header, JSON, and no other site's origin.
fn from_page(head: &Head) -> bool {
    let page = head.header(WRITE) == Some("1")
        && head
            .header("content-type")
            .is_some_and(|c| c.to_ascii_lowercase().starts_with("application/json"));
    // (an origin is the page's own: scheme, then the very host and port it was sent to)
    let origin_ok = match head.header("origin") {
        None => true,
        Some(o) => o.split_once("://").is_some_and(|(_, rest)| {
            let at = rest.split('/').next().unwrap_or("");
            head.header("host")
                .is_some_and(|h| at.eq_ignore_ascii_case(h))
        }),
    };
    page && origin_ok
}

/// Whether this request may change the settings, restart the world or read what was sent
/// (`write`: whether it is a change, which must also come from the page itself): the owner's
/// own tailnet devices only; why not.
pub(crate) fn may(head: &Head, write: bool, t: &dyn Tailnet) -> Result<(), &'static str> {
    match who(head, t)? {
        (Who::Owner, _) if !write || from_page(head) => Ok(()),
        (Who::Owner, _) => Err(why::NOT_PAGE),
        (Who::Peer, _) => Err(why::OTHER_USER),
    }
}

/// Whether this request may send feedback or keep something weird from the lab: any tailnet
/// device but this machine, from the page itself; who, or why not.
pub(crate) fn may_report(head: &Head, t: &dyn Tailnet) -> Result<report::By, &'static str> {
    let (w, ip) = who(head, t)?;
    if !from_page(head) {
        return Err(why::NOT_PAGE);
    }
    Ok(report::By::Lab {
        owner: w == Who::Owner,
        key: ip.to_string(),
    })
}

/// Tailscale's CLI, its answers kept a while (this machine's a minute, a peer's five).
pub(crate) struct Cli;

struct Cache {
    me: Option<(Instant, Option<Me>)>,
    peers: HashMap<IpAddr, (Instant, Option<u64>)>,
}

fn cache() -> &'static Mutex<Cache> {
    static C: OnceLock<Mutex<Cache>> = OnceLock::new();
    C.get_or_init(|| {
        Mutex::new(Cache {
            me: None,
            peers: HashMap::new(),
        })
    })
}

/// `tailscale ARGS` as JSON, if it answers within three seconds.
fn tailscale(args: &[&str]) -> Option<Value> {
    let mut child = std::process::Command::new("tailscale")
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    // (read while it runs: an answer longer than the pipe holds would otherwise never end)
    let mut pipe = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut out = String::new();
        let _ = pipe.read_to_string(&mut out);
        out
    });
    let t0 = Instant::now();
    let ok = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Err(_) => break false,
            Ok(None) if t0.elapsed() > Duration::from_secs(3) => {
                let _ = child.kill();
                let _ = child.wait();
                break false;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
        }
    };
    let out = reader.join().ok()?;
    if !ok {
        return None;
    }
    serde_json::from_str(&out).ok()
}

impl Tailnet for Cli {
    fn me(&self) -> Option<Me> {
        if let Some((at, me)) = &cache().lock().ok()?.me
            && at.elapsed() < Duration::from_secs(60)
        {
            return me.clone();
        }
        let me = tailscale(&["status", "--json"]).and_then(|v| {
            let s = v.get("Self")?;
            let user = s.get("UserID")?.as_u64()?;
            let ips = s
                .get("TailscaleIPs")?
                .as_array()?
                .iter()
                .filter_map(|x| x.as_str()?.parse().ok())
                .collect();
            let dns = s
                .get("DNSName")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim_end_matches('.')
                .to_ascii_lowercase();
            let mut names = Vec::new();
            if !dns.is_empty() {
                names.push(dns.split('.').next().unwrap_or("").to_string());
                names.push(dns);
            }
            Some(Me { user, ips, names })
        });
        cache().lock().ok()?.me = Some((Instant::now(), me.clone()));
        me
    }

    fn user_of(&self, ip: IpAddr) -> Option<u64> {
        if let Some((at, u)) = cache().lock().ok()?.peers.get(&ip)
            && at.elapsed() < Duration::from_secs(300)
        {
            return *u;
        }
        let u = tailscale(&["whois", "--json", &ip.to_string()])
            .and_then(|v| v.get("UserProfile")?.get("ID")?.as_u64());
        cache().lock().ok()?.peers.insert(ip, (Instant::now(), u));
        u
    }
}

// ---------------------------------------------------------------- the page's requests

/// Whether a request (its head, lower case) is for the settings.
pub(crate) fn is_route(head_lower: &str) -> bool {
    let path = head_lower.split_whitespace().nth(1).unwrap_or("");
    let path = path.split('?').next().unwrap_or("");
    ROUTES.contains(&path)
}

/// The lab's requests to the game (D-75, D-76).
const ROUTES: [&str; 7] = [
    "/lab/settings.json",
    "/lab/settings",
    "/lab/stats.json",
    "/lab/restart",
    "/lab/feedback",
    "/lab/weird",
    "/lab/reports.json",
];

/// A change as the page sends it: `{"set": {"jump": 8}}`, `{"reset": ["jump"]}`,
/// `{"reset": "all"}`, `{"night": 0.3}`, `{"do": "respawn-lot"}`, `{"do": "court-undo"}`.
pub(crate) fn change_of(body: &[u8]) -> Result<Change, &'static str> {
    let v: Value = serde_json::from_slice(body).map_err(|_| "not JSON")?;
    if let Some(set) = v.get("set").and_then(Value::as_object) {
        let mut list = Vec::new();
        for (k, x) in set {
            let s = Spec::key_of(k).ok_or("no such setting")?;
            let x = match x {
                Value::Bool(b) => *b as u8 as f32,
                x => x.as_f64().ok_or("not a number")? as f32,
            };
            list.push((s.k, x));
        }
        return Ok(Change::Set(list));
    }
    match v.get("reset") {
        Some(Value::String(a)) if a == "all" => return Ok(Change::ResetAll),
        Some(Value::Array(keys)) => {
            let list = keys
                .iter()
                .map(|k| k.as_str().and_then(Spec::key_of).map(|s| s.k))
                .collect::<Option<Vec<K>>>()
                .ok_or("no such setting")?;
            return Ok(Change::Reset(list));
        }
        Some(_) => return Err("reset what?"),
        None => {}
    }
    if let Some(t) = v.get("night").and_then(Value::as_f64) {
        return Ok(Change::Night(t.clamp(0.0, 1.0)));
    }
    if v.get("do").and_then(Value::as_str) == Some("respawn-lot") {
        return Ok(Change::RespawnLot);
    }
    if v.get("do").and_then(Value::as_str) == Some("court-undo") {
        return Ok(Change::CourtUndo);
    }
    // (dark magic, D-203: `{"do": "cast-lift", "id": 3}`, `{"do": "cast-publish", "ids": [3, 5],
    // "words": "..."}`; what the game marks published is never asked from outside)
    if v.get("do").and_then(Value::as_str) == Some("cast-lift") {
        let id = v
            .get("id")
            .and_then(Value::as_u64)
            .ok_or("lift which cast?")?;
        return Ok(Change::CastLift(id.min(u32::MAX as u64) as u32));
    }
    if v.get("do").and_then(Value::as_str) == Some("cast-publish") {
        let ids = v
            .get("ids")
            .and_then(Value::as_array)
            .ok_or("publish which casts?")?
            .iter()
            .take(50)
            .map(|x| x.as_u64().map(|n| n.min(u32::MAX as u64) as u32))
            .collect::<Option<Vec<u32>>>()
            .ok_or("publish which casts?")?;
        let words = v
            .get("words")
            .and_then(Value::as_str)
            .unwrap_or("")
            .chars()
            .take(500)
            .collect();
        return Ok(Change::CastPublish(ids, words));
    }
    Err("nothing to change")
}

fn respond(stream: &mut TcpStream, status: &str, body: &Value) {
    let body = body.to_string();
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}

/// A settings request from its first byte: read whole (head and body), checked, answered.
pub(crate) fn serve(stream: TcpStream, lines: &net::Lines) {
    answer(stream, lines, &Cli)
}

pub(crate) fn answer(mut stream: TcpStream, lines: &net::Lines, t: &dyn Tailnet) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    let head = loop {
        if let Some(h) = Head::parse(&buf) {
            break h;
        }
        if buf.len() > 16 * 1024 {
            return respond(
                &mut stream,
                "400 Bad Request",
                &json!({"error": "too long"}),
            );
        }
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => return,
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
        }
    };
    // (to the game, unless it has too many commands waiting, D-159)
    let ask = |req: Req| -> Option<Value> {
        let (reply, rx) = mpsc::channel();
        lines
            .cmds
            .try_send(Cmd::Settings(Ask { req, reply }))
            .ok()?;
        rx.recv_timeout(Duration::from_secs(5)).ok()
    };
    // (the stats and the settings as the game made them within the last second: every reader
    // shares one answer, D-159)
    let lab = &lines.lab;
    // the body of a POST, read whole (at most `BODY_MOST`)
    let mut body = |stream: &mut TcpStream| -> Option<Vec<u8>> {
        let len = head.content_length();
        if len > BODY_MOST {
            return None;
        }
        while buf.len() < head.body_at + len {
            match stream.read(&mut chunk) {
                Ok(0) | Err(_) => return None,
                Ok(n) => buf.extend_from_slice(&chunk[..n]),
            }
        }
        Some(buf[head.body_at..head.body_at + len].to_vec())
    };
    let gone = json!({"error": "the game did not answer"});
    let refused = |stream: &mut TcpStream, w: &str| {
        println!("play: lab: refused ({})", w.split(':').next().unwrap_or(w));
        respond(
            stream,
            "403 Forbidden",
            &json!({"may_change": false, "ok": false, "why": w}),
        );
    };
    // a report's answer: 200 when it was kept, 429 when it was not (too soon, too many)
    let told = |stream: &mut TcpStream, v: Option<Value>| match v {
        Some(v) if v["ok"] == true => respond(stream, "200 OK", &v),
        Some(v) => respond(stream, "429 Too Many Requests", &v),
        None => respond(stream, "503 Service Unavailable", &gone),
    };
    match (head.method.as_str(), head.path.as_str()) {
        ("GET", "/lab/settings.json") => {
            let verdict = may(&head, false, t);
            let Some(mut v) = lab.get(net::LabRead::Settings, || ask(Req::Settings(None))) else {
                return respond(&mut stream, "503 Service Unavailable", &gone);
            };
            v["may_change"] = json!(verdict.is_ok());
            v["why"] = json!(verdict.err().unwrap_or(why::MAY));
            respond(&mut stream, "200 OK", &v);
        }
        ("POST", "/lab/settings") => {
            if let Err(w) = may(&head, true, t) {
                return refused(&mut stream, w);
            }
            let Some(b) = body(&mut stream) else {
                return respond(
                    &mut stream,
                    "413 Payload Too Large",
                    &json!({"error": "too long"}),
                );
            };
            let change = match change_of(&b) {
                Ok(c) => c,
                Err(e) => return respond(&mut stream, "400 Bad Request", &json!({"error": e})),
            };
            let Some(mut v) = ask(Req::Settings(Some(change))) else {
                return respond(&mut stream, "503 Service Unavailable", &gone);
            };
            // (a publish, D-203: the branch written here, on this request's thread, never in the
            // step; then the casts marked)
            if let Some(plan) = v.get("publish_plan").cloned() {
                let written = match crate::darkmagic::publish_repo() {
                    None => Err(
                        "publishing is not set up on this server (GORYMATTER_PUBLISH_REPO)"
                            .to_string(),
                    ),
                    Some((repo, base)) => crate::darkmagic::publish_branch(&repo, &base, &plan),
                };
                match written {
                    Ok(branch) => {
                        let ids: Vec<u32> = plan["casts"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(|c| c["id"].as_u64().map(|n| n as u32))
                            .collect();
                        println!("play: dark magic: published {ids:?} on {branch}");
                        match ask(Req::Settings(Some(Change::CastPublished(ids, branch)))) {
                            Some(w) => v = w,
                            None => return respond(&mut stream, "503 Service Unavailable", &gone),
                        }
                    }
                    Err(e) => {
                        println!(
                            "play: dark magic: not published ({})",
                            e.lines().next().unwrap_or("")
                        );
                        v["said"] = json!(format!("Not published: {e}"));
                    }
                }
                if let Some(o) = v.as_object_mut() {
                    o.remove("publish_plan");
                }
            }
            lab.put(net::LabRead::Settings, &v);
            v["may_change"] = json!(true);
            v["why"] = json!(why::MAY);
            respond(&mut stream, "200 OK", &v);
        }
        ("GET", "/lab/stats.json") => match lab.get(net::LabRead::Stats, || ask(Req::Stats)) {
            Some(v) => respond(&mut stream, "200 OK", &v),
            None => respond(&mut stream, "503 Service Unavailable", &gone),
        },
        ("POST", "/lab/restart") => {
            if let Err(w) = may(&head, true, t) {
                return refused(&mut stream, w);
            }
            match ask(Req::Restart) {
                Some(v) if v["ok"] == true => respond(&mut stream, "200 OK", &v),
                Some(v) => respond(&mut stream, "409 Conflict", &v),
                None => respond(&mut stream, "503 Service Unavailable", &gone),
            }
        }
        ("POST", "/lab/feedback") | ("POST", "/lab/weird") => {
            let from = match may_report(&head, t) {
                Ok(f) => f,
                Err(w) => return refused(&mut stream, w),
            };
            let Some(b) = body(&mut stream) else {
                return respond(
                    &mut stream,
                    "413 Payload Too Large",
                    &json!({"error": "too long"}),
                );
            };
            let Ok(v) = serde_json::from_slice::<Value>(&b) else {
                return respond(
                    &mut stream,
                    "400 Bad Request",
                    &json!({"error": "not JSON"}),
                );
            };
            let text = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
            let req = if head.path == "/lab/feedback" {
                Req::Feedback {
                    from,
                    text: text("text"),
                }
            } else {
                Req::Weird {
                    from,
                    note: text("note"),
                    view: v.get("view").cloned().unwrap_or(Value::Null),
                }
            };
            told(&mut stream, ask(req));
        }
        ("GET", "/lab/reports.json") => match may(&head, false, t) {
            Ok(()) => respond(
                &mut stream,
                "200 OK",
                &report::lists(report::dir_from_env().as_deref()),
            ),
            Err(_) => respond(
                &mut stream,
                "403 Forbidden",
                &json!({"ok": false, "why": why::OWNERS}),
            ),
        },
        _ => respond(
            &mut stream,
            "405 Method Not Allowed",
            &json!({"error": "not a request the lab makes"}),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    #[test]
    fn every_row_is_in_its_place_and_its_default_in_its_range() {
        for (i, s) in SPECS.iter().enumerate() {
            assert_eq!(s.k as usize, i, "{}", s.key);
            assert!(s.min <= s.default && s.default <= s.max, "{}", s.key);
            assert_eq!(s.clamp(s.default), Some(s.default), "{}", s.key);
        }
        let keys: std::collections::HashSet<_> = SPECS.iter().map(|s| s.key).collect();
        assert_eq!(keys.len(), COUNT);
        // the constants they replace are their defaults
        let d = Values::default();
        assert_eq!(d.0[K::Jump as usize], JUMP);
        assert_eq!(d.0[K::RiseEvery as usize], 5.0);
        assert_eq!(d.0[K::BeamForce as usize] * 1000.0, BEAM_FORCE);
        assert_eq!(d.0[K::Battery as usize], battery::CAPACITY);
        assert_eq!(d.0[K::ChargeSecs as usize], battery::CHARGE_SECS);
        // (the sun switch's "5min", D-125)
        assert_eq!(d.0[K::SunSecs as usize], sun::SUN_SECS);
        assert_eq!(sun::SUN_SECS, 300.0);
        // (wrecks and the dead clear after half an hour untouched, D-130)
        assert_eq!(d.0[K::WrecksClear as usize], tidy::WRECKS_MIN);
        assert_eq!(d.0[K::DeadClear as usize], tidy::DEAD_MIN);
        assert_eq!((tidy::WRECKS_MIN, tidy::DEAD_MIN), (30.0, 30.0));
        // (a bite turns you in 20 s, D-139)
        assert_eq!(d.0[K::TurnSecs as usize], wounds::TURN_SECS);
        assert_eq!(wounds::TURN_SECS, 20.0);
        // (the dump truck's hoist as its file has it, D-133)
        let bed = gmat::vehicle::load(&repo_root().join(gmat::vehicle::model_path("dump")))
            .expect("the dump truck's file")
            .panels
            .into_iter()
            .find(|p| p.id == crate::dump::BED)
            .and_then(|p| p.hinge)
            .and_then(|h| h.motor)
            .expect("its bed's motor");
        assert_eq!(d.0[K::DumpTip as usize], bed.speed);
        assert_eq!(d.0[K::DumpHoist as usize] * 1000.0, bed.torque);
        // the wand's strength never down to what its lift holds up (`heft` divides by it)
        assert!(SPECS[K::BeamForce as usize].min * 1000.0 > BEAM_MOST * GRAVITY);
        assert_eq!(SPECS[K::Jump as usize].clamp(99.0), Some(12.0));
        assert_eq!(SPECS[K::Horde as usize].clamp(7.4), Some(7.0));
        assert_eq!(SPECS[K::ClockRuns as usize].clamp(0.2), Some(0.0));
        assert_eq!(SPECS[K::Jump as usize].clamp(f32::NAN), None);
        assert_eq!(now(K::Jump), JUMP, "a test never serves");
    }

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("gm-settings-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d.join("settings.json")
    }

    #[test]
    fn kept_in_a_file_both_releases_see_it_and_defaults_are_not_written() {
        let path = temp("file");
        let mut a = Live::open(Some(path.clone()));
        let mut b = Live::open(Some(path.clone()));
        a.change(&Change::Set(vec![
            (K::Jump, 8.0),
            (K::Horde, 99.0),
            (K::Fog, SPECS[K::Fog as usize].default),
        ]))
        .unwrap();
        assert_eq!((a.get(K::Jump), a.get(K::Horde)), (8.0, 24.0));
        let text = fs::read_to_string(&path).unwrap();
        assert!(
            text.contains("\"jump\"") && !text.contains("\"fog\""),
            "{text}"
        );
        // the other release reads it again when it changed (its mtime or length)
        std::thread::sleep(Duration::from_millis(20));
        let before = b.sync().expect("b saw a's change");
        assert_eq!((before.0[K::Jump as usize], b.get(K::Jump)), (JUMP, 8.0));
        b.change(&Change::Set(vec![(K::DeadFor, 9.0)])).unwrap();
        assert_eq!(
            (b.get(K::Jump), b.get(K::DeadFor)),
            (8.0, 9.0),
            "b kept a's jump"
        );
        std::thread::sleep(Duration::from_millis(20));
        a.sync();
        assert_eq!(a.get(K::DeadFor), 9.0);
        a.change(&Change::Reset(vec![K::Jump])).unwrap();
        assert_eq!((a.get(K::Jump), a.get(K::DeadFor)), (JUMP, 9.0));
        a.change(&Change::ResetAll).unwrap();
        assert_eq!(a.v, Values::default());
        let reopened = Live::open(Some(path.clone()));
        assert_eq!(reopened.v, Values::default());
        // a file that does not read is set aside at the next write
        fs::write(&path, "{ not json").unwrap();
        let mut c = Live::open(Some(path.clone()));
        c.change(&Change::Set(vec![(K::Jump, 7.0)])).unwrap();
        assert!(with_suffix(&path, ".bad").exists());
        assert_eq!(Live::open(Some(path.clone())).get(K::Jump), 7.0);
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn a_change_reads_as_the_page_sends_it() {
        assert_eq!(
            change_of(br#"{"set": {"jump": 8, "car_takes_legs": false}}"#),
            Ok(Change::Set(vec![(K::CarTakesLegs, 0.0), (K::Jump, 8.0)]))
        );
        assert_eq!(
            change_of(br#"{"reset": ["jump"]}"#),
            Ok(Change::Reset(vec![K::Jump]))
        );
        assert_eq!(change_of(br#"{"reset": "all"}"#), Ok(Change::ResetAll));
        assert_eq!(change_of(br#"{"night": 1.5}"#), Ok(Change::Night(1.0)));
        assert_eq!(
            change_of(br#"{"do": "respawn-lot"}"#),
            Ok(Change::RespawnLot)
        );
        assert!(change_of(br#"{"set": {"nope": 1}}"#).is_err());
        assert!(change_of(br#"{"set": {"jump": "high"}}"#).is_err());
        assert!(change_of(b"jump=8").is_err());
    }

    /// A stand-in for Tailscale: this machine (user 7, its own address `me`), the peers it
    /// knows and their users; `up` false as if Tailscale were not running.
    struct Fake {
        up: bool,
        peers: Vec<(IpAddr, u64)>,
    }
    const ME: IpAddr = IpAddr::V4(Ipv4Addr::new(100, 64, 0, 1));
    const MINE: IpAddr = IpAddr::V4(Ipv4Addr::new(100, 101, 2, 3));
    const THEIRS: IpAddr = IpAddr::V4(Ipv4Addr::new(100, 101, 2, 4));
    impl Tailnet for Fake {
        fn me(&self) -> Option<Me> {
            self.up.then(|| Me {
                user: 7,
                ips: vec![ME],
                names: vec!["box".into(), "box.tail0.ts.net".into()],
            })
        }
        fn user_of(&self, ip: IpAddr) -> Option<u64> {
            self.peers.iter().find(|p| p.0 == ip).map(|p| p.1)
        }
    }
    fn fake() -> Fake {
        Fake {
            up: true,
            peers: vec![(MINE, 7), (THEIRS, 8), (ME, 7)],
        }
    }

    fn head(lines: &[&str]) -> Head {
        let text = format!(
            "POST /lab/settings HTTP/1.1\r\n{}\r\n\r\n",
            lines.join("\r\n")
        );
        Head::parse(text.as_bytes()).unwrap()
    }
    const PAGE: [&str; 3] = [
        "Host: box.tail0.ts.net:8090",
        "Content-Type: application/json",
        "X-Gorymatter-Settings: 1",
    ];
    fn with(extra: &[&str]) -> Head {
        let mut l: Vec<&str> = PAGE.to_vec();
        l.extend_from_slice(extra);
        head(&l)
    }

    #[test]
    fn only_the_owner_s_own_tailnet_devices_may_change_them() {
        let t = fake();
        let mine = format!("{STAMP}: {MINE}");
        // allowed: the router's stamp of a peer of the same user, at our name, from the page
        assert_eq!(may(&with(&[&mine]), true, &t), Ok(()));
        let by_ip = head(&[
            "Host: 100.64.0.1:8090",
            "Content-Type: application/json",
            "X-Gorymatter-Settings: 1",
            &mine,
        ]);
        assert_eq!(may(&by_ip, true, &t), Ok(()));
        let short = head(&[
            "Host: BOX:8090",
            "Content-Type: application/json",
            "X-Gorymatter-Settings: 1",
            &mine,
            "Origin: http://box:8090",
        ]);
        assert_eq!(may(&short, true, &t), Ok(()));
        // loopback, the tunnels' way in: no stamp
        assert_eq!(may(&with(&[]), true, &t), Err(why::NOT_TAILNET));
        // a stamp that is no tailnet address
        assert_eq!(
            may(&with(&[&format!("{STAMP}: 8.8.8.8")]), true, &t),
            Err(why::NOT_TAILNET)
        );
        assert_eq!(
            may(&with(&[&format!("{STAMP}: 192.168.1.5")]), true, &t),
            Err(why::NOT_TAILNET)
        );
        // two stamps (a client's copy beside the router's), or one folded under another header
        let spoof = format!("X-Gorymatter-TAILNET: {MINE}");
        assert_eq!(
            may(&with(&[&spoof, &mine]), true, &t),
            Err(why::NOT_TAILNET)
        );
        let folded = format!("X-Note: a\r\n {STAMP}: {MINE}");
        assert_eq!(may(&with(&[&folded]), true, &t), Err(why::NOT_TAILNET));
        // this machine, another user, a device Tailscale does not know, no Tailscale
        assert_eq!(
            may(&with(&[&format!("{STAMP}: {ME}")]), true, &t),
            Err(why::THIS_MACHINE)
        );
        assert_eq!(
            may(&with(&[&format!("{STAMP}: {THEIRS}")]), true, &t),
            Err(why::OTHER_USER)
        );
        assert_eq!(
            may(&with(&[&format!("{STAMP}: 100.99.9.9")]), true, &t),
            Err(why::UNKNOWN)
        );
        let down = Fake {
            up: false,
            ..fake()
        };
        assert_eq!(may(&with(&[&mine]), true, &down), Err(why::NO_TAILSCALE));
        // another site's page: by another name (a DNS trick), or its own origin, or no header
        let other = head(&[
            "Host: evil.example:8090",
            "Content-Type: application/json",
            "X-Gorymatter-Settings: 1",
            &mine,
        ]);
        assert_eq!(may(&other, true, &t), Err(why::NOT_OURS));
        assert_eq!(
            may(&with(&[&mine, "Origin: http://evil.example"]), true, &t),
            Err(why::NOT_PAGE)
        );
        assert_eq!(
            may(&with(&[&mine, "Origin: null"]), true, &t),
            Err(why::NOT_PAGE)
        );
        let bare = head(&[
            "Host: box.tail0.ts.net:8090",
            "Content-Type: text/plain",
            &mine,
        ]);
        assert_eq!(may(&bare, true, &t), Err(why::NOT_PAGE));
        // reading needs no page header: the verdict only says whether it could change them
        assert_eq!(may(&bare, false, &t), Ok(()));
    }

    /// The settings at work in a game: the night's clock sent on joining and kept by the server
    /// (set, stopped, sped up), the horde's refill target, a jump's speed and a player's fall.
    #[test]
    fn the_settings_change_the_world() {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, rx) = mpsc::channel();
        g.join(tx);
        let skies = |rx: &Receiver<Out>| -> Vec<Value> {
            std::iter::from_fn(|| rx.try_recv().ok())
                .filter_map(|m| match m {
                    Out::Text(t) => serde_json::from_str::<Value>(&t).ok(),
                    _ => None,
                })
                .filter(|v| v["t"] == "sky")
                .collect()
        };
        let first = skies(&rx);
        assert_eq!(first[0]["moon"].as_f64(), Some(MOON_START), "{first:?}");
        assert_eq!(first[0]["rate"].as_f64(), Some(1.0 / 300.0));
        g.settings_cmd(Some(Change::Night(0.8)));
        g.settings_cmd(Some(Change::Set(vec![(K::ClockRuns, 0.0)])));
        for _ in 0..120 {
            g.step();
        }
        let sky = skies(&rx);
        let last = sky.last().expect("the sky every second");
        assert_eq!(
            (last["moon"].as_f64(), last["rate"].as_f64()),
            (Some(0.8), Some(0.0))
        );
        g.settings_cmd(Some(Change::Set(vec![
            (K::ClockRuns, 1.0),
            (K::NightSecs, 30.0),
        ])));
        for _ in 0..60 {
            g.step();
        }
        assert!(
            (g.settings.moon - (0.8 + 1.0 / 30.0)).abs() < 1e-3,
            "{}",
            g.settings.moon
        );
        // the horde's target, now
        g.settings_cmd(Some(Change::Set(vec![(K::Horde, 2.0)])));
        assert_eq!(g.horde, 2);
        // a jump: how high the feet go, at the default and at 10 m/s with a lighter fall
        let mut top = |g: &mut Game| {
            for _ in 0..90 {
                g.step();
            }
            let feet = |g: &Game| {
                g.players[0]
                    .character
                    .and_then(|c| g.world.character(c).ok())
                    .map(|c| c.position().y)
                    .unwrap()
            };
            let y0 = feet(g);
            g.players[0].input.jump += 1;
            let mut most = 0.0f32;
            for _ in 0..120 {
                g.step();
                most = most.max(feet(g) - y0);
            }
            most
        };
        let before = top(&mut g);
        g.settings_cmd(Some(Change::Set(vec![(K::Jump, 10.0), (K::Gravity, 15.0)])));
        let after = top(&mut g);
        println!(
            "SETTINGS jump: {before:.2} m at the defaults, {after:.2} m at 10 m/s and 15 m/s²"
        );
        // (v² / 2g: 1.16 m and 3.33 m)
        assert!(
            (before - 1.16).abs() < 0.1 && (after - 3.33).abs() < 0.2,
            "{before} {after}"
        );
    }

    /// Dark magic's publish (D-203: the owner, "not everyone can publish and make things permanent
    /// (only me)"): from no tailnet device, from the public site, from another user's device, the
    /// request never reaches the game; from the owner's own device it does (and, with no repo set
    /// on this server, says publishing is not set up). A lift is the owner's alone the same way.
    #[test]
    fn only_the_owner_publishes_casts() {
        let (tx, rx) = mpsc::sync_channel::<Cmd>(64);
        let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        {
            let asked = asked.clone();
            std::thread::spawn(move || {
                while let Ok(cmd) = rx.recv() {
                    let Cmd::Settings(Ask { req, reply }) = cmd else {
                        continue;
                    };
                    let v = match req {
                        Req::Settings(Some(Change::CastPublish(ids, _))) => {
                            asked.lock().unwrap().push(format!("publish {ids:?}"));
                            json!({"publish_plan": {"files": [], "casts": [{"id": 1}]}})
                        }
                        Req::Settings(Some(Change::CastLift(id))) => {
                            asked.lock().unwrap().push(format!("lift {id}"));
                            json!({"said": "lifted"})
                        }
                        _ => json!({}),
                    };
                    let _ = reply.send(v);
                }
            });
        }
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = l.local_addr().unwrap();
        let t = std::sync::Arc::new(fake());
        {
            let t = t.clone();
            let lines = net::Lines::new(tx);
            std::thread::spawn(move || {
                for s in l.incoming().flatten() {
                    answer(s, &lines, t.as_ref());
                }
            });
        }
        let send = |extra: &str, body: &str| {
            let req = format!(
                "POST /lab/settings HTTP/1.1\r\nHost: box:8090\r\nContent-Type: application/json\r\nX-Gorymatter-Settings: 1\r\n{extra}Content-Length: {}\r\n\r\n{body}",
                body.len()
            );
            let mut s = TcpStream::connect(at).unwrap();
            s.write_all(req.as_bytes()).unwrap();
            let mut out = String::new();
            s.read_to_string(&mut out).unwrap();
            let (status, body) = out.split_once("\r\n\r\n").unwrap();
            (
                status.lines().next().unwrap().to_string(),
                serde_json::from_str::<Value>(body).unwrap(),
            )
        };
        let publish = r#"{"do": "cast-publish", "ids": [1], "words": "keep it"}"#;
        let lift = r#"{"do": "cast-lift", "id": 1}"#;
        for (who, extra) in [
            ("no stamp", String::new()),
            (
                "the public site",
                "CF-Connecting-IP: 203.0.113.9\r\n".to_string(),
            ),
            ("another user's device", format!("{STAMP}: {THEIRS}\r\n")),
            ("this machine", format!("{STAMP}: {ME}\r\n")),
        ] {
            for body in [publish, lift] {
                let (st, v) = send(&extra, body);
                assert!(st.contains("403"), "{who}: {st} {v}");
            }
        }
        assert!(
            asked.lock().unwrap().is_empty(),
            "{:?}",
            asked.lock().unwrap()
        );
        let (st, v) = send(&format!("{STAMP}: {MINE}\r\n"), publish);
        assert!(st.contains("200"), "{st} {v}");
        assert!(
            v["said"]
                .as_str()
                .unwrap_or("")
                .contains("publishing is not set up"),
            "{v}"
        );
        let (st, _) = send(&format!("{STAMP}: {MINE}\r\n"), lift);
        assert!(st.contains("200"), "{st}");
        assert_eq!(
            *asked.lock().unwrap(),
            vec!["publish [1]".to_string(), "lift 1".to_string()]
        );
    }

    /// The whole request over a socket: a stand-in game loop answering `Cmd::Settings` with a
    /// real `Live`, the fake Tailscale; a refused change and an allowed one.
    #[test]
    fn a_request_over_the_wire() {
        let (tx, rx) = mpsc::sync_channel::<Cmd>(64);
        std::thread::spawn(move || {
            let mut live = Live::default();
            while let Ok(cmd) = rx.recv() {
                let Cmd::Settings(Ask { req, reply }) = cmd else {
                    continue;
                };
                let v = match req {
                    Req::Settings(change) => {
                        if let Some(c) = change {
                            live.change(&c).unwrap();
                        }
                        live.view()
                    }
                    // (who sent it, as the game would be told)
                    Req::Feedback { from, .. } | Req::Weird { from, .. } => match from {
                        report::By::Lab { owner, .. } => {
                            json!({"ok": true, "said": format!("owner: {owner}")})
                        }
                        report::By::Game { .. } => json!({"ok": true, "said": "a player"}),
                    },
                    Req::Restart => json!({"ok": true, "said": "restarting"}),
                    _ => json!({}),
                };
                let _ = reply.send(v);
            }
        });
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = l.local_addr().unwrap();
        let t = std::sync::Arc::new(fake());
        {
            let t = t.clone();
            let lines = net::Lines::new(tx);
            std::thread::spawn(move || {
                for s in l.incoming().flatten() {
                    answer(s, &lines, t.as_ref());
                }
            });
        }
        let send = |req: String| {
            let mut s = TcpStream::connect(at).unwrap();
            s.write_all(req.as_bytes()).unwrap();
            let mut out = String::new();
            s.read_to_string(&mut out).unwrap();
            let (status, body) = out.split_once("\r\n\r\n").unwrap();
            (
                status.lines().next().unwrap().to_string(),
                serde_json::from_str::<Value>(body).unwrap(),
            )
        };
        let (st, v) = send("GET /lab/settings.json HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n".into());
        assert!(st.contains("200"), "{st}");
        assert_eq!(
            (v["may_change"].as_bool(), v["why"].as_str()),
            (Some(false), Some(why::NOT_TAILNET))
        );
        assert_eq!(v["settings"].as_array().unwrap().len(), COUNT);
        // from the internet (the public listener, D-114): read-only, and nothing in the answer
        // names this machine on the tailnet, by name or address, whatever host it was asked at
        for host in ["gorymatter.com", "box.tail0.ts.net:8090", "100.64.0.1:8090"] {
            let (st, v) = send(format!(
                "GET /lab/settings.json HTTP/1.1\r\nHost: {host}\r\n\r\n"
            ));
            let text = v.to_string();
            assert!(st.contains("200") && v["may_change"] == false, "{st}");
            assert_eq!(v["why"].as_str(), Some(why::NOT_TAILNET));
            for name in ["tail0", "ts.net", "100.64.0.1", "100.101.2"] {
                assert!(!text.contains(name), "{host}: {name} in the answer");
            }
        }
        let body = r#"{"set": {"jump": 9}}"#;
        let post = |extra: &str| {
            format!(
                "POST /lab/settings HTTP/1.1\r\nHost: box:8090\r\nContent-Type: application/json\r\nX-Gorymatter-Settings: 1\r\n{extra}Content-Length: {}\r\n\r\n{body}",
                body.len()
            )
        };
        let (st, v) = send(post(""));
        assert!(st.contains("403"), "{st}");
        assert_eq!(v["why"].as_str(), Some(why::NOT_TAILNET));
        let (st, v) = send(post(&format!("{STAMP}: {THEIRS}\r\n")));
        assert!(
            st.contains("403") && v["why"] == why::OTHER_USER,
            "{st} {v}"
        );
        let (st, v) = send(post(&format!("{STAMP}: {MINE}\r\n")));
        assert!(st.contains("200"), "{st} {v}");
        let jump = v["settings"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["key"] == "jump")
            .unwrap()["value"]
            .clone();
        assert_eq!(jump.as_f64(), Some(9.0));
        // the body sent in a second packet is waited for
        let mut s = TcpStream::connect(at).unwrap();
        let full = post(&format!("{STAMP}: {MINE}\r\n"));
        let (a, b) = full.split_at(full.find("\r\n\r\n").unwrap() + 4);
        s.write_all(a.as_bytes()).unwrap();
        std::thread::sleep(Duration::from_millis(50));
        s.write_all(b.as_bytes()).unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        assert!(out.starts_with("HTTP/1.1 200"), "{out}");
        // D-76: feedback and "something weird" from any tailnet device (from the page); the
        // restart and what was sent, the owner's alone; the stats, anyone's
        let to = |path: &str, extra: &str, body: &str| {
            format!(
                "POST {path} HTTP/1.1\r\nHost: box:8090\r\n{extra}Content-Length: {}\r\n\r\n{body}",
                body.len()
            )
        };
        let page = "Content-Type: application/json\r\nX-Gorymatter-Settings: 1\r\n";
        let theirs = format!("{page}{STAMP}: {THEIRS}\r\n");
        let mine = format!("{page}{STAMP}: {MINE}\r\n");
        let (st, v) = send(to("/lab/feedback", &theirs, r#"{"text": "hello"}"#));
        assert!(
            st.contains("200") && v["said"].as_str().unwrap().contains("owner: false"),
            "{st} {v}"
        );
        let (st, v) = send(to("/lab/weird", &theirs, r#"{"note": "odd"}"#));
        assert!(st.contains("200"), "{st} {v}");
        let (st, v) = send(to("/lab/feedback", page, r#"{"text": "from outside"}"#));
        assert!(
            st.contains("403") && v["why"] == why::NOT_TAILNET,
            "{st} {v}"
        );
        let bare = format!("Content-Type: application/json\r\n{STAMP}: {THEIRS}\r\n");
        let (st, v) = send(to("/lab/feedback", &bare, r#"{"text": "no page header"}"#));
        assert!(st.contains("403") && v["why"] == why::NOT_PAGE, "{st} {v}");
        let (st, v) = send(to("/lab/restart", &theirs, "{}"));
        assert!(
            st.contains("403") && v["why"] == why::OTHER_USER,
            "{st} {v}"
        );
        let (st, _) = send(to("/lab/restart", page, "{}"));
        assert!(st.contains("403"), "{st}");
        let (st, v) = send(to("/lab/restart", &mine, "{}"));
        assert!(st.contains("200"), "{st} {v}");
        let get = |path: &str, extra: &str| {
            format!("GET {path} HTTP/1.1\r\nHost: box:8090\r\n{extra}\r\n")
        };
        let (st, v) = send(get("/lab/reports.json", &format!("{STAMP}: {THEIRS}\r\n")));
        assert!(st.contains("403") && v["why"] == why::OWNERS, "{st} {v}");
        let (st, _) = send(get("/lab/reports.json", ""));
        assert!(st.contains("403"), "{st}");
        let (st, _) = send(get("/lab/reports.json", &format!("{STAMP}: {MINE}\r\n")));
        assert!(st.contains("200"), "{st}");
        let (st, _) = send(get("/lab/stats.json", ""));
        assert!(st.contains("200"), "{st}");
    }
}
