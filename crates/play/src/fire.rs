//! Fire (D-188). The owner, 2026-11-14: spells yes, "spawning, despawning, dark-magic editing
//! (LLM/MCP changing attributes), fire. Hold on water."; and throughout, "physicality is
//! paramount", "not just the typical programmatic shortcuts done with video games". The early
//! record (D-18): "fire comes from a wand spell and from things in the world (torches, lighters,
//! fuel, burning barrels)", "Short of death you can lose limbs and keep going, burn", "Fire spreads
//! by material and burns out to char".
//!
//! Fire is a state of things, by what they are made of (`Fuel`, each with its numbers from real
//! materials, `Fuel::burns`), worked out every `EVERY` ticks:
//!
//! - **What burns** is kept as entries (`Entry`), made only where heat reaches: a thing whose file
//!   says what it burns as (`things/*.toml`'s `fuel`), a box of a shop's goods, counter or the pits'
//!   cartons (`STATIC_FUELS`), a zombie, the dead and their pieces, a spider, a player, a vehicle's
//!   tyres, inside, engine bay and petrol tank, and petrol spilled on the ground (a pool). Metal (a
//!   thing of metal, a vehicle's body, its tank) gets hot and never burns; the town's concrete,
//!   asphalt and glass are left out (they never burn).
//! - **Heat** passes from each burning entry to what is near it (`flux`): what is in its flames
//!   (Heskestad's flame height) takes the flames' own flux; beside it, radiation falling with the
//!   square of the distance (a point source, its radiant share of the heat released); above it, the
//!   plume's hot gas (Heskestad's centreline temperature), so above heats more than beside.
//! - **A surface** heats by what reaches it less what it loses by convection and radiation, over
//!   its skin's heat capacity: wood's losses at its ignition temperature come to 12 kW/m², its
//!   critical flux. It catches at its ignition temperature with a flame near (piloted), or
//!   `AUTO_OVER` hotter by heat alone.
//! - **Burning**, its fire grows over it as a t-squared fire (`Burns::grow`) to its whole surface;
//!   each m² burns at its free-burning rate and faster under heat from outside (that heat over its
//!   heat of gasification), releasing its heat of combustion; it goes out when only its char is
//!   left (darkened; a held thing's weld and a car's panels' welds weaker). Spread stays bounded:
//!   nothing passes heat further than `REACH_MOST`, the town's buildings never burn, and a fire's
//!   flux falls off fast.
//! - **The living and the dead** take a thermal dose (Eisenberg's (kW/m²)^(4/3)·s) from their own
//!   flames and from outside: a player dies at `PLAYER_DOSE` (Eisenberg's half lethal) unless they
//!   put it out (crouched and still `ROLL_SECS`: stop, drop and roll), a zombie keeps coming and
//!   dies at `ZOMBIE_DOSE`, a spider flees the fire and dies at `SPIDER_DOSE`; their bodies burn on
//!   to char.
//! - **The fire spell** (6, after spawn, despawn and dark magic: `cast_fire`) lights the first
//!   thing the look meets within the spell's reach, if it can burn.
//! - **A car's petrol** (`VehPart::Tank`) spills when the car blows up (D-30) or its tank is heated
//!   past `TANK_FAILS`, running out over `SPILL_SECS` into a pool `SPILL_DEEP` deep that burns at
//!   a large pool's rate.
//! - **On the wire** a `burn` event, only when a level changes: each fire's flames (anchored to an
//!   object or at a place) by a level of its heat, each object's char by tenths, each burnt box of
//!   the town's; the welcome carries all of it (`fires_json`).
//! - **Heard and seen**: a fire is heard as the page plays its crackle (`fire_noises`, D-179) and is
//!   light to the zombies' eyes (`fire_light_at`).

use super::*;
use std::collections::HashMap;

/// Worked out every this many ticks (0.1 s).
pub(crate) const EVERY: u64 = 6;
/// What each fire reaches is looked for again every this many of those (0.5 s), or as soon as
/// something new catches.
const LOOK_EVERY: u64 = 5;
/// The air (°C).
pub(crate) const AMBIENT: f32 = 20.0;
/// A surface's losses: convection (kW/m²·K, still air over a warm surface), and radiation (its
/// emissivity, Stefan-Boltzmann's constant in kW/m²·K⁴).
const H_CONV: f32 = 0.015;
const EMISS: f32 = 0.9;
const SIGMA: f32 = 5.67e-11;
/// The furthest a fire passes heat (m), and the least flux it is looked for at (kW/m²): under it a
/// surface warms by tens of degrees and no more.
pub(crate) const REACH_MOST: f32 = 15.0;
const FLUX_LEAST: f32 = 2.0;
/// Caught by heat alone (no flame near): this much over its piloted ignition temperature (wood:
/// piloted 350 °C, by heat alone about 500 °C).
const AUTO_OVER: f32 = 150.0;
/// A flame this near a surface (m, between them) pilots its ignition: brands and sparks.
const PILOT_GAP: f32 = 1.0;
/// The most flux anything takes (kW/m²): the hottest flames.
const FLUX_MOST: f32 = 120.0;
/// Thermal doses (Eisenberg et al. 1975's probit: half die at 2,373 (kW/m²)^(4/3)·s): a player, a
/// zombie (undead, it keeps coming until its muscles are cooked: four times), a spider (twice).
pub(crate) const PLAYER_DOSE: f32 = 2373.0;
pub(crate) const ZOMBIE_DOSE: f32 = 4.0 * PLAYER_DOSE;
pub(crate) const SPIDER_DOSE: f32 = 2.0 * PLAYER_DOSE;
/// Flux under this burns no one however long (kW/m²: about the most bare skin bears for long),
/// and a dose heals by this share a second while it is so.
const HURTS_FROM: f32 = 5.0;
const HEALS: f32 = 0.02;
/// Stop, drop and roll: a player on fire crouched (C) and under `ROLL_STILL` m/s this long (s) puts
/// it out.
pub(crate) const ROLL_SECS: f32 = 1.0;
const ROLL_STILL: f32 = 1.0;
/// Spilled petrol: how deep it lies on the road (m: an unconfined spill on asphalt, 1 to 3 mm),
/// how long the tank takes to run out (s), petrol's density (kg/L), how full a tank is, and the
/// heat its seams and lines give at (°C).
pub(crate) const SPILL_DEEP: f32 = 0.002;
pub(crate) const SPILL_SECS: f32 = 4.0;
const PETROL_KG_L: f32 = 0.74;
pub(crate) const TANK_FULL: f32 = 0.5;
pub(crate) const TANK_FAILS: f32 = 250.0;
/// A tank running out of a car still moving leaves a new pool when it is this far (m) past the
/// last (or that pool's own radius, if wider), and at most this many pools (fire2).
const TRAIL_GAP: f32 = 1.0;
const TRAIL_MOST: usize = 12;
/// A crash whose change of velocity within a quarter second (km/h, the ram's window, D-30) is this
/// much starts a fire (the world's `crash_fire`; D-188's addition): one and a half times the speed
/// lost at which a crash kills whoever is in the car (D-77's 40), and under the ram that blows a car
/// up (D-30's 100 km/h, losing half).
pub(crate) const CRASH_FIRE: f32 = 60.0;
/// The crash's window (ticks: D-30's quarter second), and a tick's change of velocity that is a
/// blow (m/s: a dent's, D-25).
const CRASH_TICKS: usize = 15;
const CRASH_TICK_DV: f32 = 0.6;
/// The page is told what changed every this many rounds (1 s).
const SEND_EVERY: u64 = 10;
/// What of another fire's flux reaches a car's tank through its body.
const TANK_SHIELD: f32 = 0.2;
/// A fire barrel's fire (kW): a few kilograms of wood an hour in a drum.
pub(crate) const BARREL_KW: f32 = 100.0;
/// Solid fuels burn this many times as fast as their tables (fire2; the owner, 2026-11-16: "burn
/// faster, maybe spread after a minute"): their fire grows over them and their mass goes this much
/// quicker, so they give off this much more heat while they burn (a crate in about three minutes
/// rather than nine). Petrol burns at its pool's rate and flesh as it did (the owner on a burning
/// zombie dropping in about 50 s: "fine").
pub(crate) const BURN_PACE: f32 = 3.0;
/// A fire passes heat to other things only once it has burned this long (s of fire's clock): the
/// owner's "spread after a minute". Petrol, the barrels and heat on the living are not held back,
/// nor a vehicle's fire on its own parts.
pub(crate) const SPREAD_AFTER: f32 = 60.0;
/// The fire spell on a vehicle lights the part within this of where the look met it (m), and on
/// metal where nothing burns gives this heat (kJ/m²: a flame's 80 kW/m² for 5 s; a car's steel
/// sheet takes about 93 K of it a cast).
pub(crate) const SPELL_NEAR: f32 = 0.6;
pub(crate) const SPELL_HEAT: f32 = 400.0;
/// An electric's pack is crushed and shorts in a crash this many times the world's `crash_fire`
/// (fire2: it sits inside the floor's frame, guarded better than a tank under the rear).
pub(crate) const BATTERY_CRASH: f32 = 1.5;
/// While its pack is hot enough to spark, it sparks every this many rounds (0.5 s).
const SPARK_EVERY: u64 = 5;
/// A motor nearing failure warns once with sparks over this many rounds (1 s, fire3: "it should
/// spark briefly to let you know you are close").
const WARN_BURST: u8 = 10;
/// An engine past `overheat::STRAIN_FROM` is told to the page (`engine_hot`) each this many rounds
/// (0.5 s), its smoke rising this far over its engine bay's middle (m).
const HOT_EVERY: u64 = 5;
const HOT_RISE: f32 = 0.3;
/// A burning player or creature going through the air faster than this (m/s) for `OUT_SECS` goes
/// out (fire2; the owner: "maybe if you go past 8m/s for a while, that can put out a fire"): the
/// wind of it strips the flames from their clothes. Not in a closed car.
pub(crate) const OUT_SPEED: f32 = 8.0;
pub(crate) const OUT_SECS: f32 = 2.0;
/// The share of its surface the spell sets alight.
pub(crate) const SPELL_START: f32 = 0.05;
/// A steel sheet's skin (kJ/m²·K: 1.2 mm of steel, 7,850 kg/m³ at 0.46 kJ/kg·K).
const METAL_SKIN: f32 = 4.3;
/// The town's boxes that burn, by their surface's name: what they burn as and their mass for
/// their size (kg/m³: boxed goods, a counter's cabinet, cartons, a stack of pallets).
pub(crate) const STATIC_FUELS: [(&str, Fuel, f32); 4] = [
    ("crate", Fuel::Wood, 150.0),
    ("counter", Fuel::Wood, 120.0),
    ("carton", Fuel::Paper, 120.0),
    ("pallet", Fuel::Wood, 150.0),
];

/// What something burns as.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum Fuel {
    Wood,
    Paper,
    Cloth,
    Rubber,
    Plastic,
    Petrol,
    Flesh,
    /// An electric car's lithium cells (fire2).
    Cells,
}

/// A fuel's numbers (sources in `Fuel::burns`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Burns {
    /// Its surface's piloted ignition temperature (°C).
    pub(crate) ignite: f32,
    /// Its effective heat of combustion (MJ/kg).
    pub(crate) heat: f32,
    /// Its free-burning rate (kg/m²·s).
    pub(crate) rate: f32,
    /// Its heat of gasification (MJ/kg): heat from outside burns it faster by that over this.
    pub(crate) gasify: f32,
    /// The heat capacity of the skin of it that heats first (kJ/m²·K).
    pub(crate) skin: f32,
    /// The share of its mass left as char.
    pub(crate) char: f32,
    /// Its fire's growth over it (kW/s²: t-squared, slow 0.003, medium 0.012, fast 0.047,
    /// ultra-fast 0.19).
    pub(crate) grow: f32,
    /// Its flames' flux on what is in them (kW/m²).
    pub(crate) flame: f32,
    /// The share of its heat given off as radiation.
    pub(crate) radiant: f32,
}

impl Fuel {
    pub(crate) fn named(s: &str) -> Option<Fuel> {
        Some(match s {
            "wood" => Fuel::Wood,
            "paper" => Fuel::Paper,
            "cloth" => Fuel::Cloth,
            "rubber" => Fuel::Rubber,
            "plastic" => Fuel::Plastic,
            "petrol" => Fuel::Petrol,
            "flesh" => Fuel::Flesh,
            "cells" => Fuel::Cells,
            _ => return None,
        })
    }

    /// Its numbers. From the fire-safety tables (Babrauskas's Ignition Handbook, Drysdale's An
    /// Introduction to Fire Dynamics, Tewarson's tables in the SFPE Handbook, NFPA 72's growth
    /// rates), rounded:
    /// - wood (pine, crates and pallets): piloted ignition 350 °C, 12.4 MJ/kg, 11 g/m²·s, L 1.8
    ///   MJ/kg, a 2 mm skin of 500 kg/m³ at 2.5 kJ/kg·K, 20% char, fast (slatted), 50 kW/m² flames;
    /// - paper (cardboard): 260 °C, 13 MJ/kg, 12 g/m²·s, L 2.2, a thin skin, 10% char, fast;
    /// - cloth (upholstery, polyurethane foam and fabric; a player's clothes): 300 °C, 19 MJ/kg,
    ///   25 g/m²·s, L 1.9, a foam's skin, 5% char, fast, 70 kW/m² flames;
    /// - rubber (tyres): 350 °C, 30 MJ/kg, 15 g/m²·s, L 2.5, a 2 mm skin of 1,150 kg/m³ at 2
    ///   kJ/kg·K, 30% char (carbon and steel cord), medium, sooty;
    /// - plastic (a car's inside and engine bay): 370 °C, 28 MJ/kg, 20 g/m²·s, L 2.0, 10% char,
    ///   fast;
    /// - petrol: flash point −43 °C (any flame over it lights it; 40 °C here so heat from afar
    ///   alone does not), 43.7 MJ/kg, a large pool's 55 g/m²·s (kβ 2.1 /m), flames over the whole
    ///   pool at once;
    /// - flesh (a body's clothes and fat: what of a body burns): 300 °C, 20 MJ/kg, 8 g/m²·s;
    /// - cells (an electric car's lithium-ion pack, fire2; the reviews of electric-vehicle fires,
    ///   Sun et al. 2020 in Fire Technology, the cell tests of Larsson et al. 2014): thermal runaway
    ///   from 150 °C, 25 MJ/kg of what burns (the electrolyte, separators and plastics: a pack's
    ///   few GJ in all), 18 g/m²·s from the pack's face, a case and cells slow to heat (40 kJ/m²·K),
    ///   60% left (metal, electrodes), the venting cells' jet flames 100 kW/m²; it burns hot and
    ///   long, on its own oxygen: nothing puts it out but its end.
    /// How many times as fast as its tables it burns (`BURN_PACE`).
    pub(crate) fn pace(self) -> f32 {
        match self {
            Fuel::Petrol | Fuel::Flesh | Fuel::Cells => 1.0,
            _ => BURN_PACE,
        }
    }

    pub(crate) fn burns(self) -> Burns {
        match self {
            Fuel::Wood => Burns {
                ignite: 350.0,
                heat: 12.4,
                rate: 0.011,
                gasify: 1.8,
                skin: 2.5,
                char: 0.2,
                grow: 0.047,
                flame: 50.0,
                radiant: 0.3,
            },
            Fuel::Paper => Burns {
                ignite: 260.0,
                heat: 13.0,
                rate: 0.012,
                gasify: 2.2,
                skin: 0.6,
                char: 0.1,
                grow: 0.047,
                flame: 40.0,
                radiant: 0.25,
            },
            Fuel::Cloth => Burns {
                ignite: 300.0,
                heat: 19.0,
                rate: 0.025,
                gasify: 1.9,
                skin: 0.5,
                char: 0.05,
                grow: 0.047,
                flame: 70.0,
                radiant: 0.35,
            },
            Fuel::Rubber => Burns {
                ignite: 350.0,
                heat: 30.0,
                rate: 0.015,
                gasify: 2.5,
                skin: 4.6,
                char: 0.3,
                grow: 0.012,
                flame: 60.0,
                radiant: 0.4,
            },
            Fuel::Plastic => Burns {
                ignite: 370.0,
                heat: 28.0,
                rate: 0.02,
                gasify: 2.0,
                skin: 2.0,
                char: 0.1,
                grow: 0.047,
                flame: 60.0,
                radiant: 0.35,
            },
            Fuel::Petrol => Burns {
                ignite: 40.0,
                heat: 43.7,
                rate: 0.055,
                gasify: 0.33,
                skin: 0.2,
                char: 0.0,
                grow: 50.0,
                flame: 80.0,
                radiant: 0.3,
            },
            Fuel::Cells => Burns {
                ignite: 150.0,
                heat: 25.0,
                rate: 0.018,
                gasify: 3.0,
                skin: 40.0,
                char: 0.6,
                grow: 0.047,
                flame: 100.0,
                radiant: 0.35,
            },
            Fuel::Flesh => Burns {
                ignite: 300.0,
                heat: 20.0,
                rate: 0.008,
                gasify: 2.5,
                skin: 1.0,
                char: 0.0,
                grow: 0.047,
                flame: 50.0,
                radiant: 0.3,
            },
        }
    }
}

/// What an object is to the fire: nothing, metal that heats, or a fuel.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Burnable {
    #[default]
    No,
    Metal,
    Fuel(Fuel),
}

impl Burnable {
    /// A thing's, by its file's `fuel` and `material`.
    pub(crate) fn of(fuel: Option<&str>, material: &str) -> Burnable {
        match fuel.and_then(Fuel::named) {
            Some(f) => Burnable::Fuel(f),
            None if material == "metal" => Burnable::Metal,
            None => Burnable::No,
        }
    }
}

/// A flame thrower's fuel (D-207): it lights a vehicle's part that burns within this of where it
/// lands (m); on the ground it joins a sprayed pool within this (m); and the tank its pools are
/// from (no tank's: `Key::Pool` numbers start at 1).
pub(crate) const SPRAY_NEAR: f32 = 1.0;
pub(crate) const SPRAY_JOIN: f32 = 0.75;
pub(crate) const SPRAYED: Key = Key::Pool(0);

/// A vehicle's parts that burn or heat.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum VehPart {
    Tyre(u8),
    Inside,
    Engine,
    Tank,
    Body,
    /// An electric's pack under its floor (fire2).
    Battery,
    /// An electric's motor at its driven axle (fire3).
    Motor,
}

/// What an entry is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Key {
    /// A thing (its object).
    Obj(usize),
    /// A fire barrel (`Game::barrels`'s index): its fire is its own (D-29), a heat source here.
    Barrel(usize),
    /// A box of the town's (`STATIC_FUELS`), by its corners.
    Static([i32; 6]),
    /// A zombie, the dead it becomes, a player's body, a piece: its first part.
    Flesh(BodyId),
    Spider(usize),
    /// A player, by id.
    Player(u32),
    Veh(usize, VehPart),
    /// Spilled petrol.
    Pool(u32),
}

/// Something heating or burning.
#[derive(Clone, Debug)]
pub(crate) struct Entry {
    pub(crate) key: Key,
    /// Its number on the page.
    pub(crate) id: u32,
    pub(crate) fuel: Option<Fuel>,
    pub(crate) skin: f32,
    /// Its middle, its half width across and its half height (m).
    pub(crate) at: Vec3,
    pub(crate) r: f32,
    pub(crate) h: f32,
    /// Its surface that burns (m²), and what of it can burn (kg) to begin with and now.
    pub(crate) area: f32,
    /// The share of that open to the air (faces against a neighbour or the ground burn little).
    pub(crate) exposed: f32,
    pub(crate) mass0: f32,
    pub(crate) mass: f32,
    /// Its surface's temperature (°C).
    pub(crate) temp: f32,
    /// The share of its surface burning (0: not burning), and its fire's clock (s).
    pub(crate) lit: f32,
    pub(crate) since: f32,
    /// How long it has burned since it was lit (s of fire's clock): it passes heat to other things
    /// from `SPREAD_AFTER`.
    pub(crate) burned: f32,
    /// The heat it gives off now (kW), the flux on it from outside this round (kW/m²), and whether
    /// a flame was near enough to light it.
    pub(crate) heat: f32,
    pub(crate) q: f32,
    pub(crate) pilot: bool,
    /// The thermal dose taken ((kW/m²)^(4/3)·s), for the living.
    pub(crate) dose: f32,
    /// Burnt out: only char is left.
    pub(crate) out: bool,
    /// Who set it alight, as far as anyone did (the fire spell's caster, passed on as it spreads).
    pub(crate) by: Option<u32>,
    /// The levels last sent: its flames' and its char's.
    pub(crate) sent: (u8, u8),
    /// The body it rides (it goes when that does), where it sits in that body's frame, and the
    /// object its flames hang on.
    pub(crate) body: Option<BodyId>,
    pub(crate) local: Vec3,
    pub(crate) anchor: Option<usize>,
    /// A spider's deaths when it was made (a spider made again is a new one).
    pub(crate) tag: u32,
    /// A player's seconds crouched and still while burning.
    pub(crate) rolled: f32,
    /// Its char has weakened what holds it.
    pub(crate) weakened: bool,
    /// A tank: what is still in it (L), how fast it runs out once torn (L/s), and whether it has
    /// given.
    pub(crate) spill: f32,
    pub(crate) flow: f32,
    pub(crate) spilled: bool,
    /// A creature it killed.
    pub(crate) killed: bool,
    /// A spider's command before it fled.
    pub(crate) told: Option<Option<(Vec3, f32)>>,
    /// The living: where it was last round, and how long it has gone through the air faster than
    /// `OUT_SPEED` while burning (s, fire2).
    pub(crate) last: Option<Vec3>,
    pub(crate) fast: f32,
    /// A pool: the tank it ran out of (it never moves, fire2).
    pub(crate) from: Option<Key>,
}

impl Entry {
    fn new(key: Key, fuel: Option<Fuel>, at: Vec3, r: f32, h: f32, area: f32, mass: f32) -> Entry {
        Entry {
            key,
            id: 0,
            fuel,
            skin: fuel.map_or(METAL_SKIN, |f| f.burns().skin),
            at,
            r: r.max(0.05),
            h: h.max(0.01),
            area: area.max(0.01),
            exposed: 1.0,
            mass0: mass.max(0.0),
            mass: mass.max(0.0),
            temp: AMBIENT,
            lit: 0.0,
            since: 0.0,
            burned: 0.0,
            heat: 0.0,
            q: 0.0,
            pilot: false,
            dose: 0.0,
            out: false,
            by: None,
            sent: (0, 0),
            body: None,
            local: Vec3::ZERO,
            anchor: None,
            tag: 0,
            rolled: 0.0,
            weakened: false,
            spill: 0.0,
            flow: 0.0,
            spilled: false,
            killed: false,
            told: None,
            from: None,
            last: None,
            fast: 0.0,
        }
    }

    /// Burning now.
    pub(crate) fn burning(&self) -> bool {
        self.lit > 0.0
    }

    /// Its whole surface's heat (kW) at its free rate.
    fn full_heat(&self) -> f32 {
        match self.fuel {
            Some(f) => {
                let b = f.burns();
                self.area * self.exposed * b.rate * self.pool_k() * b.heat * 1000.0
            }
            None => 0.0,
        }
    }

    /// A pool burns at a large pool's rate times this (Babrauskas: 1 − e^(−kβD), kβ 2.1 /m).
    fn pool_k(&self) -> f32 {
        if self.fuel == Some(Fuel::Petrol) {
            1.0 - (-2.1 * 2.0 * self.r).exp()
        } else {
            1.0
        }
    }

    /// The share of what can burn of it that has (0 to 1).
    pub(crate) fn burnt(&self) -> f32 {
        let c = self.fuel.map_or(0.0, |f| f.burns().char);
        let can = (1.0 - c) * self.mass0;
        if can <= 0.0 {
            return 0.0;
        }
        ((self.mass0 - self.mass) / can).clamp(0.0, 1.0)
    }

    /// Its flames' level on the page: 0 none, then two a doubling of its heat from 25 kW.
    pub(crate) fn flame_level(&self) -> u8 {
        if !self.burning() || self.heat < 10.0 {
            return 0;
        }
        (2.0 * (self.heat / 25.0).log2() + 1.0)
            .round()
            .clamp(1.0, 40.0) as u8
    }

    /// Its char's level on the page, in tenths (a creature darkens with its dose too).
    pub(crate) fn char_level(&self) -> u8 {
        let mut k = self.burnt();
        if let Key::Flesh(_) | Key::Spider(_) = self.key {
            k = k.max((self.dose / ZOMBIE_DOSE).min(1.0) * 0.6);
        }
        if self.out {
            k = k.max(0.9);
        }
        (k * 9.0).floor().clamp(0.0, 9.0) as u8
    }
}

/// A box of the town's that burns.
#[derive(Clone, Copy, Debug)]
struct StaticFuel {
    b: [f32; 6],
    fuel: Fuel,
    density: f32,
}

/// What a body is to the fire.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Owner {
    Obj(usize),
    Veh(usize),
    /// A zombie, a corpse or a piece: its first part.
    Flesh(BodyId),
    Spider(usize),
}

/// The world's fires.
#[derive(Default)]
pub(crate) struct Fires {
    pub(crate) entries: Vec<Entry>,
    index: HashMap<Key, usize>,
    /// Each burning entry's neighbours, as last looked for.
    near: Vec<(usize, Vec<usize>)>,
    rounds: u64,
    looked: u64,
    fresh: bool,
    next_id: u32,
    next_pool: u32,
    statics: Vec<StaticFuel>,
    statics_made: bool,
    by_body: HashMap<BodyId, Owner>,
    /// Off for a test's comparison: nothing heats or burns.
    pub(crate) off: bool,
    /// Its cost: the most one round took and all of them (µs), and how many rounds.
    pub(crate) cost: (f64, f64, u64),
    /// The most each part of a round took (µs): places, the look, heat and burning, what burning
    /// does, what the page is told; and the look's own parts (the bodies, the town's boxes, the
    /// queries, the neighbours).
    pub(crate) phases: [f64; 5],
    pub(crate) look_phases: [f64; 4],
    /// What the `burn` events carried (bytes of JSON), for the measure.
    pub(crate) bytes: u64,
    /// Each vehicle's velocity over the crash's window, by slot (D-188's addition).
    vels: Vec<std::collections::VecDeque<Vec3>>,
    /// Entries and their page anchors' that went (told the page once).
    gone_flames: Vec<u32>,
}

impl Fires {
    pub(crate) fn get(&self, key: Key) -> Option<&Entry> {
        self.index.get(&key).map(|&i| &self.entries[i])
    }

    /// How many entries burn now.
    pub(crate) fn burning(&self) -> usize {
        self.entries.iter().filter(|e| e.burning()).count()
    }

    fn reindex(&mut self) {
        self.index = self
            .entries
            .iter()
            .enumerate()
            .map(|(i, e)| (e.key, i))
            .collect();
    }

    fn add(&mut self, mut e: Entry) -> usize {
        if let Some(&i) = self.index.get(&e.key) {
            return i;
        }
        self.next_id += 1;
        e.id = self.next_id;
        self.entries.push(e);
        let i = self.entries.len() - 1;
        self.index.insert(self.entries[i].key, i);
        i
    }
}

/// The flame's height over a fire of `q` kW across `d` m (Heskestad: 0.235 Q^0.4 − 1.02 D).
pub(crate) fn flame_height(q: f32, d: f32) -> f32 {
    (0.235 * q.max(0.0).powf(0.4) - 1.02 * d).max(0.0)
}

/// A surface at `t` °C loses this (kW/m²) to the air about it.
fn loss(t: f32) -> f32 {
    let k = t + 273.15;
    let a = AMBIENT + 273.15;
    H_CONV * (t - AMBIENT) + EMISS * SIGMA * (k.powi(4) - a.powi(4))
}

/// The plume's hot gas `z` m over a fire's virtual origin with `qc` kW in it: the excess
/// temperature on its centreline (Heskestad: 25 Qc^(2/3) z^(−5/3) K, at most a flame's 900 K) and
/// the flux it gives a surface in it (convection and the hot gas's radiation).
fn plume_flux(qc: f32, z: f32) -> f32 {
    let dt = (25.0 * qc.max(0.0).powf(2.0 / 3.0) * z.max(0.1).powf(-5.0 / 3.0)).min(900.0);
    let k = AMBIENT + 273.15;
    0.025 * dt + EMISS * SIGMA * ((k + dt).powi(4) - k.powi(4))
}

/// How far a fire giving `heat` kW with a radiant share `chi` and flames `top` m high reaches.
fn reach(e: &Entry) -> f32 {
    let chi = e.fuel.map_or(0.3, |f| f.burns().radiant);
    let rad = (chi * e.heat / (4.0 * std::f32::consts::PI * FLUX_LEAST)).sqrt();
    let top = flame_height(e.heat, 2.0 * e.r * e.lit.sqrt()) + e.h * 2.0;
    (rad.max(top) + e.r + 0.5).min(REACH_MOST)
}

/// The flux (kW/m²) source `s` gives target `t`, and whether its flames pilot `t`'s ignition.
pub(crate) fn flux(s: &Entry, t: &Entry) -> (f32, bool) {
    let Some(f) = s.fuel else { return (0.0, false) };
    let b = f.burns();
    if s.heat <= 0.0 {
        return (0.0, false);
    }
    let d = t.at - s.at;
    let across = d.with_y(0.0).length();
    let gap_across = (across - s.r - t.r).max(0.0);
    let s_bottom = s.at.y - s.h;
    let s_top = s.at.y + s.h;
    let t_bottom = t.at.y - t.h;
    let t_top = t.at.y + t.h;
    // its flames: from its bottom to its top and on up the flame's height, as wide as its burning
    let lit_r = s.r * s.lit.sqrt().max(0.3);
    let height = flame_height(s.heat, 2.0 * lit_r);
    let flame_top = s_top + height;
    let in_flames = gap_across < 0.05 + 0.15 * s.lit
        && across < lit_r + t.r + 0.2
        && t_bottom < flame_top
        && t_top > s_bottom;
    let engulf = if in_flames {
        b.flame * s.lit.sqrt().max(0.3)
    } else {
        0.0
    };
    // radiation, from its middle to the nearest of the target's box
    let near = Vec3::new(
        (d.x.abs() - t.r).max(0.0),
        (d.y.abs() - t.h).max(0.0),
        (d.z.abs() - t.r).max(0.0),
    );
    let dist = near.length().max(s.r.max(0.3));
    let rad = (b.radiant * s.heat / (4.0 * std::f32::consts::PI * dist * dist)).min(b.flame * 0.5);
    // the plume over it: straight over (as wide as it, widening as it rises)
    let over = t_bottom.max(s_top) - s_top;
    let plume = if t_top > s_top && across < s.r + t.r + 0.2 * over.max(0.0) + 0.1 {
        let z0 = -1.02 * 2.0 * lit_r + 0.083 * s.heat.powf(0.4);
        plume_flux(
            0.7 * s.heat,
            (t.at.y.max(s_top) - s_top) + height * 0.5 - z0.min(0.0),
        )
    } else {
        0.0
    };
    let q = engulf.max(rad + plume).min(FLUX_MOST);
    let pilot = in_flames
        || plume > 5.0
        || (gap_across < PILOT_GAP && (t.at.y - s.at.y).abs() < s.h + t.h + PILOT_GAP);
    (q, pilot)
}

impl Game {
    /// The fires, every `EVERY` ticks (after the world's step): where each entry is, what reaches
    /// what, each surface's heat, what catches, burns and goes out, what that does to the living,
    /// the dead and vehicles, and what the page is told.
    /// Fire off: a test's (`fire.off`), or the world's `fire` setting off (triage, D-214).
    pub(crate) fn fire_off(&self) -> bool {
        self.fire.off || !self.settings.on(settings::K::Fire)
    }

    pub(crate) fn fire_tick(&mut self) {
        if self.fire_off() || self.tick % EVERY != 0 {
            return;
        }
        // (the world's `engine_heat` off, triage, D-214: no engine or motor heats)
        if self.settings.on(settings::K::EngineHeat) {
            self.fire_motors();
            self.fire_engines();
        }
        // (nothing burning and no barrel alight: nothing to do; the barrels are sources always)
        let barrels = self.barrels.iter().any(|b| b.burning);
        if self.fire.entries.is_empty() && !barrels {
            return;
        }
        let t0 = std::time::Instant::now();
        let dt = EVERY as f32 * DT * self.settings.get(settings::K::FirePace);
        self.fire.rounds += 1;
        let mut lap = std::time::Instant::now();
        let mut phase = |f: &mut Fires, k: usize| {
            let us = lap.elapsed().as_secs_f64() * 1e6;
            f.phases[k] = f.phases[k].max(us);
            lap = std::time::Instant::now();
        };
        self.fire_places();
        phase(&mut self.fire, 0);
        if self.fire.fresh || self.fire.rounds >= self.fire.looked + LOOK_EVERY {
            self.fire.fresh = false;
            self.fire.looked = self.fire.rounds;
            self.fire_look();
        }
        phase(&mut self.fire, 1);
        self.fire_heat();
        self.fire_burn(dt);
        phase(&mut self.fire, 2);
        self.fire_effects(dt);
        phase(&mut self.fire, 3);
        // (the page told once a second: a message carrying an event carries the vehicles' list
        // too, and fire's levels change slowly)
        if self.fire.rounds % SEND_EVERY == 0 {
            self.fire_send();
        }
        phase(&mut self.fire, 4);
        let us = t0.elapsed().as_secs_f64() * 1e6;
        let c = &mut self.fire.cost;
        c.0 = c.0.max(us);
        c.1 += us;
        c.2 += 1;
    }

    /// Every electric car's motor and pack (fire3; the owner: "the electric engine fire, couldn't be
    /// the same algorithm as the battery, it should be tied to engine heat basically, so only
    /// sustained 95% full throttle should make it overheat. it should spark briefly to let you know
    /// you are close"): the motor heats with its load and cools at all times (`Battery::motor_warm`);
    /// nearing failure it gives one brief burst of sparks (`WARN_BURST` rounds), and failing it
    /// catches; its fire may spread to the pack by heat, as any fire does. A crushed pack heats by its
    /// short (fire2) and sparks, then runs away.
    fn fire_motors(&mut self) {
        let secs = EVERY as f32 * DT;
        let ticks = self.tick / EVERY;
        // (`FIRE_MOTOR_TRACE`: every electric's hottest motor so far, each 30 s, for the measures)
        if self.tick % (30 * 60) == 0 && std::env::var("FIRE_MOTOR_TRACE").is_ok() {
            for v in self.vehs.iter().filter(|v| v.file.engine.electric) {
                println!(
                    "FIRE_MOTOR {} at {:.0} s: its motor at most {:.0} °C ({:.0} now)",
                    v.model,
                    self.tick as f32 * DT,
                    v.battery.motor_most,
                    v.battery.motor
                );
            }
        }
        for slot in 0..self.vehs.len() {
            let v = &mut self.vehs[slot];
            if !v.file.engine.electric || v.file.kind == "bike" {
                continue;
            }
            let rated = v.file.engine.power;
            v.battery.warm(secs, rated);
            v.battery.motor_warm(secs);
            let (heat, motor, model) = (v.battery.heat, v.battery.motor, v.model);
            let Some((p, q)) = pose(&self.world, self.vehs[slot].built.chassis) else {
                continue;
            };
            let (lo, hi) = self.vehs[slot].bounds;
            let under = p + q * Vec3::new((lo.x + hi.x) / 2.0, lo.y + 0.1, (lo.z + hi.z) / 2.0);
            // the motor
            let motor_lit = self
                .fire
                .get(Key::Veh(slot, VehPart::Motor))
                .is_some_and(|e| e.burning() || e.out);
            if !motor_lit {
                let b = &mut self.vehs[slot].battery;
                if motor < battery::MOTOR_WARN - battery::MOTOR_REARM {
                    b.warned = false;
                }
                if motor >= battery::MOTOR_WARN && !b.warned {
                    b.warned = true;
                    b.burst = WARN_BURST;
                    println!("play: a {model}'s motor sparks at {motor:.0} °C: it is near failing");
                }
                let spark = b.burst > 0;
                b.burst = b.burst.saturating_sub(1);
                if spark {
                    // (out over it at the motor's axle, venting through its body, where they are
                    // seen from any side)
                    let m = self.fire_part_at(slot, VehPart::Motor).unwrap_or(under);
                    let local = q.inverse() * (m - p);
                    let at = p + q * Vec3::new((lo.x + hi.x) / 2.0, hi.y + 0.1, local.z);
                    self.event("motor_sparks", at, json!({}));
                }
                if motor >= battery::MOTOR_FAILS {
                    self.fire_light_part(slot, VehPart::Motor, motor);
                    println!("play: a {model}'s motor caught at {motor:.0} °C");
                }
            }
            // the pack (crushed)
            if heat < battery::SPARKS_AT {
                self.vehs[slot].battery.sparked = false;
                continue;
            }
            let pack_lit = self
                .fire
                .get(Key::Veh(slot, VehPart::Battery))
                .is_some_and(|e| e.burning() || e.out);
            if pack_lit {
                continue;
            }
            if !self.vehs[slot].battery.sparked {
                self.vehs[slot].battery.sparked = true;
                println!("play: a {model}'s battery sparks at {heat:.0} °C");
            }
            if ticks % SPARK_EVERY == 0 {
                self.event("smoke", under, json!({"battery": true}));
            }
            if heat >= battery::RUNAWAY_AT {
                self.fire_light_part(slot, VehPart::Battery, heat);
                println!("play: a {model}'s battery caught at {heat:.0} °C");
            }
        }
    }

    /// Every petrol engine's heat (D-188's fourth addition; the owner: "i think it needs a similar
    /// fire effect instead of explosion / similar over heating based on red lining. and it should
    /// get smoke as it gets hot instead of sparks"): it heats as it is worked near its red line and
    /// cools at all times (`overheat::Heat::warm`); from `STRAIN_FROM` of the way to failing its
    /// strain is heard and from `SMOKE_FROM` it smokes (`engine_hot`, each `HOT_EVERY` rounds), and
    /// failing it catches in its engine bay and dies (a beam car's, which nothing burns in, dies
    /// smoking with a flare under its bonnet).
    fn fire_engines(&mut self) {
        let secs = EVERY as f32 * DT;
        let ticks = self.tick / EVERY;
        let now = self.tick as f32 * DT;
        // (`FIRE_ENGINE_TRACE`: every petrol engine's hottest so far that has been warm, each 30 s)
        if self.tick % (30 * 60) == 0 && std::env::var("FIRE_ENGINE_TRACE").is_ok() {
            for v in self.vehs.iter().filter(|v| !v.file.engine.electric) {
                if v.heat.most > AMBIENT + 1.0 {
                    println!(
                        "FIRE_ENGINE {} at {now:.0} s: its engine at most {:.0} °C, {:.2} of the way ({:.0} now)",
                        v.model,
                        v.heat.most,
                        overheat::share_of(v.heat.most, overheat::ENGINE_FAILS),
                        v.heat.temp
                    );
                }
            }
        }
        let driver = |g: &Game, slot: usize| {
            g.players
                .iter()
                .find(|p| p.mode == crate::Mode::Drive { veh: slot })
                .map(|p| p.id)
        };
        for slot in 0..self.vehs.len() {
            let v = &mut self.vehs[slot];
            if v.file.engine.electric || v.heat.failed {
                continue;
            }
            v.heat.warm(secs);
            let (share, temp, model) = (v.heat.share(), v.heat.temp, v.model);
            if share < overheat::SMOKE_FROM {
                v.heat.smoked = None;
            } else if v.heat.smoked.is_none() {
                v.heat.smoked = Some(now);
                println!("play: a {model}'s engine smokes at {temp:.0} °C: it is overheating");
            }
            if share < overheat::STRAIN_FROM {
                continue;
            }
            if share >= 1.0 {
                self.vehs[slot].heat.failed = true;
                self.vehs[slot].engine = 0.0;
                println!("play: a {model}'s engine overheated and caught at {temp:.0} °C");
                let id = driver(self, slot);
                self.tally(id, "engines_blown", 1.0);
                self.fire_light_part(slot, VehPart::Engine, temp);
                if let Some(&i) = self.fire.index.get(&Key::Veh(slot, VehPart::Engine)) {
                    self.fire.entries[i].by = id;
                }
                continue;
            }
            if ticks % HOT_EVERY != 0 {
                continue;
            }
            let chassis = self.vehs[slot].built.chassis;
            let Some((p, q)) = pose(&self.world, chassis) else {
                continue;
            };
            let Some(m) = self.fire_part_at(slot, VehPart::Engine) else {
                continue;
            };
            let o = self.vehs[slot].by_body.get(&chassis).copied();
            let local = q.inverse() * (m - p) + Vec3::Y * HOT_RISE;
            self.engine_hot(p + q * local, o, local, share, false);
        }
        for car in 0..self.beams.len() {
            let c = &mut self.beams[car];
            if c.gone {
                continue;
            }
            let was = c.heat.failed;
            c.heat.warm(secs);
            let (share, temp, model, o) = (c.heat.share(), c.heat.temp, c.model, c.obj);
            if !was && share >= overheat::SMOKE_FROM && c.heat.smoked.is_none() {
                c.heat.smoked = Some(now);
                println!("play: a {model}'s engine smokes at {temp:.0} °C: it is overheating");
            } else if share < overheat::SMOKE_FROM {
                c.heat.smoked = None;
            }
            let b = &c.body;
            let (p, q) = b.frame();
            let at = if b.engine_nodes.is_empty() {
                p
            } else {
                b.engine_nodes
                    .iter()
                    .map(|&i| b.nodes[i as usize].x)
                    .sum::<Vec3>()
                    / b.engine_nodes.len() as f32
            };
            if !was && share >= 1.0 {
                let c = &mut self.beams[car];
                c.heat.failed = true;
                c.body.blown = true;
                println!("play: a {model}'s engine overheated and died at {temp:.0} °C");
                let id = c.driver;
                self.tally(id, "engines_blown", 1.0);
                self.event("engine_fire", at, json!({"beam": true}));
                continue;
            }
            // (dead, it smokes on as it cools)
            let least = if was {
                overheat::SMOKE_FROM
            } else {
                overheat::STRAIN_FROM
            };
            if share < least || ticks % HOT_EVERY != 0 {
                continue;
            }
            let local = q.inverse() * (at - p) + Vec3::Y * HOT_RISE;
            self.engine_hot(p + q * local, Some(o), local, share.min(1.0), was);
        }
    }

    /// An engine near failing, for the page and the zombies' ears (`engine_hot`): at `at`, on object
    /// `o` at `local` in its frame, `share` of the way to failing; `dead` an engine that died and
    /// smokes on (no strain heard).
    fn engine_hot(&mut self, at: Vec3, o: Option<usize>, local: Vec3, share: f32, dead: bool) {
        let r2 = |x: f32| (x * 100.0).round() / 100.0;
        let mut more = json!({"h": r2(share), "l": [r2(local.x), r2(local.y), r2(local.z)]});
        if let Some(o) = o {
            more["o"] = json!(o);
        }
        if dead {
            more["dead"] = json!(true);
        }
        self.event("engine_hot", at, more);
    }

    /// Where vehicle `slot`'s `part` is now, if it is an entry or can be made one.
    fn fire_part_at(&self, slot: usize, part: VehPart) -> Option<Vec3> {
        self.fire
            .get(Key::Veh(slot, part))
            .map(|e| e.at)
            .or_else(|| self.fire_vehicle_part(slot, part).map(|e| e.at))
    }

    /// Vehicle `slot`'s `part` catches at `temp` °C (its motor failing, its pack running away).
    fn fire_light_part(&mut self, slot: usize, part: VehPart, temp: f32) {
        if self.fire.entries.is_empty() {
            self.fire_bodies();
        }
        self.fire_vehicle(slot);
        if let Some(&i) = self.fire.index.get(&Key::Veh(slot, part)) {
            let e = &mut self.fire.entries[i];
            e.temp = e.temp.max(temp);
            light_up(e, SPELL_START);
            self.fire.fresh = true;
            let at = e.at;
            // (a pack's cells venting as they run away, hissing and popping; a motor's whoosh as the
            // spell's, fire4)
            if part == VehPart::Battery {
                self.event("cells_vent", at, json!({}));
            } else if part == VehPart::Engine {
                // (an overheated engine's bay catching: a whump, D-188's fourth addition)
                self.event("engine_fire", at, json!({}));
            } else {
                self.event("ignite", at, json!({"part": format!("{part:?}")}));
            }
        }
    }

    /// Where each entry is now; those whose thing has gone go.
    fn fire_places(&mut self) {
        let mut keep = vec![true; self.fire.entries.len()];
        for i in 0..self.fire.entries.len() {
            let e = &self.fire.entries[i];
            let place = self.fire_place(e);
            match place {
                Some(p) => self.fire.entries[i].at = p,
                None => keep[i] = false,
            }
        }
        if keep.iter().all(|&k| k) {
            return;
        }
        let mut k = 0;
        let mut gone = Vec::new();
        self.fire.entries.retain(|e| {
            let stay = keep[k];
            k += 1;
            if !stay && e.sent.0 > 0 {
                gone.push(e.id);
            }
            stay
        });
        self.fire.gone_flames.extend(gone);
        self.fire.reindex();
        self.fire.fresh = true;
    }

    /// Where entry `e`'s thing is now, if it is still there.
    fn fire_place(&self, e: &Entry) -> Option<Vec3> {
        match e.key {
            Key::Obj(o) => {
                let ob = self.objs.get(o)?;
                if !ob.alive || ob.body != e.body {
                    return None;
                }
                let (p, q) = pose(&self.world, ob.body?)?;
                Some(p + q * e.local)
            }
            Key::Barrel(i) => {
                let b = self.barrels.get(i)?;
                let (p, q) = pose(&self.world, b.body)?;
                Some(p + q * Vec3::Y * 0.0)
            }
            Key::Static(_) | Key::Pool(_) => Some(e.at),
            Key::Flesh(b) => {
                let (p, _) = pose(&self.world, b)?;
                Some(p + Vec3::Y * e.local.y)
            }
            Key::Spider(i) => {
                let s = self.spiders.get(i)?;
                // (killed, it lies burning while it lies dead; made again, it is a new one)
                if (e.killed && s.dead.is_none()) || (!e.killed && s.deaths != e.tag) {
                    return None;
                }
                Some(s.spider.torso_state(&self.world).0)
            }
            Key::Player(id) => {
                let k = self.players.iter().position(|p| p.id == id)?;
                if matches!(self.players[k].mode, Mode::Dead { .. }) {
                    return None;
                }
                self.player_at(k).map(|p| p + Vec3::Y * 0.9)
            }
            Key::Veh(slot, _) => {
                let v = self.vehs.get(slot)?;
                if Some(v.built.chassis) != e.body {
                    return None;
                }
                let (p, q) = pose(&self.world, v.built.chassis)?;
                Some(p + q * e.local)
            }
        }
    }

    /// Every body's owner to the fire (things, vehicles, zombies, the dead and pieces, spiders).
    pub(crate) fn fire_bodies(&mut self) {
        let mut m: HashMap<BodyId, Owner> = HashMap::new();
        for (i, o) in self.objs.iter().enumerate() {
            if let (true, Some(b)) = (o.alive, o.body) {
                m.insert(b, Owner::Obj(i));
            }
        }
        for (s, v) in self.vehs.iter().enumerate() {
            m.insert(v.built.chassis, Owner::Veh(s));
            for p in &v.built.panels {
                m.insert(p.body, Owner::Veh(s));
            }
        }
        for body in self
            .zombies
            .iter()
            .map(|z| &z.body)
            .chain(self.corpses.iter())
            .chain(self.pieces.iter())
        {
            let Some(&first) = body.parts.first() else {
                continue;
            };
            for &p in &body.parts {
                m.insert(p, Owner::Flesh(first));
            }
        }
        for (i, s) in self.spiders.iter().enumerate() {
            let sp = &s.spider;
            for b in [sp.torso, sp.abdomen].iter().chain(sp.segments.iter()) {
                m.insert(*b, Owner::Spider(i));
            }
        }
        // (the witch is flesh to the fire: what burns can catch her, D-213)
        if let (Some(first), Some(w)) = (self.witch_first(), self.witch.witch.as_ref()) {
            for &p in &w.body.parts {
                m.insert(p, Owner::Flesh(first));
            }
            // (and her cloak dragging behind her: what burns under it catches her, D-213's second
            // addition)
            for &(_, b) in w.cloak.strips.iter().flatten() {
                m.insert(b, Owner::Flesh(first));
            }
        }
        self.fire.by_body = m;
    }

    /// The town's boxes that burn, made the first time asked (and again after a plot is re-made).
    fn fire_statics(&mut self) {
        if self.fire.statics_made {
            return;
        }
        self.fire.statics_made = true;
        let mut out = Vec::new();
        let parts = self
            .city
            .parts
            .iter()
            .chain(self.city.plots.iter().flat_map(|f| f.parts.iter()));
        for p in parts {
            if let city::Part::Box { b, s, .. } = p {
                if let Some(&(_, fuel, density)) =
                    STATIC_FUELS.iter().find(|(n, _, _)| *n == s.as_str())
                {
                    out.push(StaticFuel {
                        b: *b,
                        fuel,
                        density,
                    });
                }
            }
        }
        self.fire.statics = out;
    }

    /// The entry for `key`, made if new (its size, fuel and mass from what it is); none for
    /// something that does not heat or burn.
    pub(crate) fn fire_entry(&mut self, key: Key) -> Option<usize> {
        if let Some(&i) = self.fire.index.get(&key) {
            return Some(i);
        }
        let e = self.fire_make(key)?;
        self.fire.fresh = true;
        Some(self.fire.add(e))
    }

    fn fire_make(&self, key: Key) -> Option<Entry> {
        match key {
            Key::Obj(o) => {
                let ob = self.objs.get(o)?;
                let fuel = match ob.burns {
                    Burnable::No => return None,
                    Burnable::Metal => None,
                    Burnable::Fuel(f) => Some(f),
                };
                let b = ob.body?;
                let (p, q) = pose(&self.world, b)?;
                // its parts' box in its body's frame
                let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
                // (its surface is its parts' own: a canvas's slanted sheet is not its box)
                let mut skin = 0.0f32;
                for v in &ob.parts {
                    let half = match v.kind {
                        "box" => Vec3::from(v.dims),
                        "cyl" => Vec3::new(v.dims[1], v.dims[0], v.dims[1]),
                        _ => continue,
                    };
                    if half.min_element() <= 0.0 {
                        continue;
                    }
                    skin += 8.0 * (half.x * half.y + half.y * half.z + half.x * half.z);
                    for c in 0..8 {
                        let s = Vec3::new(
                            if c & 1 == 0 { -1.0 } else { 1.0 },
                            if c & 2 == 0 { -1.0 } else { 1.0 },
                            if c & 4 == 0 { -1.0 } else { 1.0 },
                        );
                        let w = v.at + v.rot * (half * s);
                        lo = lo.min(w);
                        hi = hi.max(w);
                    }
                }
                if lo.x > hi.x {
                    return None;
                }
                let mid = (lo + hi) / 2.0;
                let half = (hi - lo) / 2.0;
                let area = (8.0 * (half.x * half.y + half.y * half.z + half.x * half.z)).min(skin);
                let mass = self
                    .world
                    .body(b)
                    .ok()
                    .and_then(|b| b.mass())
                    .unwrap_or(10.0);
                let mut e = Entry::new(
                    key,
                    fuel,
                    p + q * mid,
                    half.x.max(half.z),
                    half.y,
                    area,
                    mass,
                );
                e.body = Some(b);
                e.local = mid;
                e.anchor = Some(o);
                Some(e)
            }
            Key::Barrel(i) => {
                let br = self.barrels.get(i)?;
                let (p, _) = pose(&self.world, br.body)?;
                let mut e = Entry::new(key, Some(Fuel::Wood), p, 0.36, 0.45, 1.6, f32::MAX);
                e.body = Some(br.body);
                Some(e)
            }
            Key::Static(c) => {
                let s = self
                    .fire
                    .statics
                    .iter()
                    .find(|s| static_key(&s.b) == c)
                    .copied()?;
                let lo = Vec3::new(s.b[0], s.b[1], s.b[2]);
                let hi = Vec3::new(s.b[3], s.b[4], s.b[5]);
                let half = (hi - lo).abs() / 2.0;
                let vol = 8.0 * half.x * half.y * half.z;
                let area = 8.0 * (half.x * half.y + half.y * half.z + half.x * half.z);
                Some(Entry::new(
                    key,
                    Some(s.fuel),
                    (lo + hi) / 2.0,
                    half.x.max(half.z),
                    half.y,
                    area,
                    vol * s.density,
                ))
            }
            Key::Flesh(first) => {
                let (p, _) = pose(&self.world, first)?;
                // a zombie (its size), a player's body, or a piece (a limb: less of it)
                let (size, whole) = if let Some(z) = self
                    .zombies
                    .iter()
                    .find(|z| z.body.parts.first() == Some(&first))
                {
                    (z.var.size, true)
                } else if self.corpses.iter().any(|c| c.parts.first() == Some(&first))
                    || self.witch_first() == Some(first)
                {
                    (1.0, true)
                } else if self.pieces.iter().any(|c| c.parts.first() == Some(&first)) {
                    (1.0, false)
                } else {
                    return None;
                };
                let (area, mass) = if whole {
                    (1.8 * size * size, 4.0 * size.powi(3))
                } else {
                    (0.4, 0.6)
                };
                let mut e = Entry::new(
                    key,
                    Some(Fuel::Flesh),
                    p - Vec3::Y * 0.1 * size,
                    0.25 * size,
                    0.8 * size,
                    area,
                    mass,
                );
                e.local = Vec3::Y * (-0.1 * size);
                e.body = Some(first);
                e.anchor = self.obj_of_body(first);
                Some(e)
            }
            Key::Spider(i) => {
                let s = self.spiders.get(i)?;
                if s.dead.is_some() {
                    return None;
                }
                let p = s.spider.torso_state(&self.world).0;
                let mut e = Entry::new(key, Some(Fuel::Flesh), p, 1.2, 0.5, 6.0, 12.0);
                e.tag = s.deaths;
                e.anchor = self.obj_of_body(s.spider.torso);
                Some(e)
            }
            Key::Player(id) => {
                let k = self.players.iter().position(|p| p.id == id)?;
                let p = self.player_at(k)?;
                // (their clothes: 0.6 m² of them alight at once, 2 kg)
                let e = Entry::new(
                    key,
                    Some(Fuel::Cloth),
                    p + Vec3::Y * 0.9,
                    0.3,
                    0.9,
                    0.6,
                    2.0,
                );
                Some(e)
            }
            Key::Veh(slot, part) => self.fire_vehicle_part(slot, part),
            Key::Pool(_) => None,
        }
    }

    /// The object whose body is `b`, if any.
    fn obj_of_body(&self, b: BodyId) -> Option<usize> {
        match self.fire.by_body.get(&b) {
            Some(Owner::Obj(o)) => Some(*o),
            _ => self.objs.iter().position(|o| o.alive && o.body == Some(b)),
        }
    }

    /// A vehicle's part as an entry: its tyres (rubber, at its wheels), its inside (plastic and
    /// foam, a thirtieth of its mass, at its middle), its engine bay (plastic and oil, a hundredth,
    /// at its front), its petrol tank (half full, a litre for every 30 kg of it; none in an
    /// electric) and its body (metal).
    fn fire_vehicle_part(&self, slot: usize, part: VehPart) -> Option<Entry> {
        let v = self.vehs.get(slot)?;
        let chassis = v.built.chassis;
        let (p, q) = pose(&self.world, chassis)?;
        let mass = self
            .world
            .body(chassis)
            .ok()
            .and_then(|b| b.mass())
            .unwrap_or(1000.0);
        let (lo, hi) = v.bounds;
        let mid = (lo + hi) / 2.0;
        let half = (hi - lo).abs() / 2.0;
        let electric = v.file.engine.electric;
        let anchor = v.by_body.get(&chassis).copied();
        let key = Key::Veh(slot, part);
        let mut e = match part {
            VehPart::Tyre(i) => {
                let (w, _) = *v.wheels0.get(i as usize)?;
                let r = v.file.wheels.radius.max(0.15);
                let local = w - Vec3::Y * (r * 0.6);
                let tyre = 9.0 * (r / 0.33).powi(2);
                let mut e = Entry::new(
                    key,
                    Some(Fuel::Rubber),
                    p + q * local,
                    r,
                    r,
                    10.5 * r * r,
                    tyre,
                );
                e.local = local;
                e
            }
            VehPart::Inside => {
                let m = (mass / 30.0).clamp(5.0, 400.0);
                let local = mid + Vec3::Y * 0.1;
                let mut e = Entry::new(
                    key,
                    Some(Fuel::Plastic),
                    p + q * local,
                    half.x.min(half.z) * 0.8,
                    half.y * 0.6,
                    m / 6.0,
                    m,
                );
                e.local = local;
                e
            }
            VehPart::Engine => {
                let m = (mass / 100.0).clamp(3.0, 120.0);
                let local = Vec3::new(mid.x, mid.y, hi.z - 0.7_f32.min(half.z));
                let mut e = Entry::new(
                    key,
                    Some(Fuel::Plastic),
                    p + q * local,
                    0.5,
                    0.3,
                    m / 6.0,
                    m,
                );
                e.local = local;
                e
            }
            VehPart::Tank => {
                if electric {
                    return None;
                }
                // (where its file says, else under the rear of its floor)
                let (litres, local) = match &v.file.tank {
                    Some(t) => (t.litres * TANK_FULL, Vec3::from(t.at)),
                    None => (
                        (mass / 30.0).clamp(15.0, 400.0) * TANK_FULL,
                        Vec3::new(mid.x, lo.y + 0.25, lo.z + 0.8_f32.min(half.z)),
                    ),
                };
                // (its steel: it heats and gives, it does not burn where it is)
                let mut e = Entry::new(
                    key,
                    None,
                    p + q * local,
                    0.4,
                    0.15,
                    1.0,
                    litres * PETROL_KG_L,
                );
                e.local = local;
                e.spill = litres;
                e
            }
            VehPart::Battery => {
                if !electric || v.file.kind == "bike" {
                    return None;
                }
                // (under the floor between the axles, a quarter of the car's mass, its face the
                // floor's)
                let local = Vec3::new(mid.x, lo.y + 0.2, mid.z);
                let (w, l) = (1.6 * half.x, 1.2 * half.z);
                let mut e = Entry::new(
                    key,
                    Some(Fuel::Cells),
                    p + q * local,
                    0.5 * w.max(l),
                    0.08,
                    w * l,
                    mass / 4.0,
                );
                e.local = local;
                e
            }
            VehPart::Motor => {
                if !electric || v.file.kind == "bike" {
                    return None;
                }
                // (at its driven axle, the rear one for all four: its windings' insulation, its
                // oil and its inverter's plastics, a hundredth of the car's mass)
                let z = if v.file.wheels.drive == "front" {
                    hi.z - 0.7_f32.min(half.z)
                } else {
                    lo.z + 0.7_f32.min(half.z)
                };
                let local = Vec3::new(mid.x, lo.y + 0.35, z);
                let m = (mass / 100.0).clamp(3.0, 60.0);
                let mut e = Entry::new(
                    key,
                    Some(Fuel::Plastic),
                    p + q * local,
                    0.35,
                    0.25,
                    m / 6.0,
                    m,
                );
                e.local = local;
                e
            }
            VehPart::Body => {
                let mut e = Entry::new(
                    key,
                    None,
                    p + q * mid,
                    half.x.max(half.z),
                    half.y,
                    10.0,
                    mass,
                );
                e.local = mid;
                e
            }
        };
        e.body = Some(chassis);
        e.anchor = anchor;
        Some(e)
    }

    /// Every part of vehicle `slot` as entries.
    fn fire_vehicle(&mut self, slot: usize) {
        let n = self.vehs.get(slot).map_or(0, |v| v.wheels0.len());
        for i in 0..n {
            self.fire_entry(Key::Veh(slot, VehPart::Tyre(i as u8)));
        }
        for part in [
            VehPart::Inside,
            VehPart::Engine,
            VehPart::Tank,
            VehPart::Body,
            VehPart::Battery,
            VehPart::Motor,
        ] {
            self.fire_entry(Key::Veh(slot, part));
        }
    }

    /// What each burning entry reaches: the bodies near it (things, vehicles, zombies, the dead,
    /// spiders), players, the town's boxes that burn and the pools, each an entry; and its list
    /// of neighbours.
    fn fire_look(&mut self) {
        let mut lap = std::time::Instant::now();
        let mut phase = |f: &mut Fires, k: usize| {
            let us = lap.elapsed().as_secs_f64() * 1e6;
            f.look_phases[k] = f.look_phases[k].max(us);
            lap = std::time::Instant::now();
        };
        self.fire_bodies();
        phase(&mut self.fire, 0);
        self.fire_statics();
        phase(&mut self.fire, 1);
        // the barrels alight are fires always
        for i in 0..self.barrels.len() {
            if self.barrels[i].burning {
                if let Some(e) = self.fire_entry(Key::Barrel(i)) {
                    let e = &mut self.fire.entries[e];
                    e.lit = 1.0;
                    e.heat = BARREL_KW;
                    e.temp = 600.0;
                }
            } else if let Some(&e) = self.fire.index.get(&Key::Barrel(i)) {
                let e = &mut self.fire.entries[e];
                e.lit = 0.0;
                e.heat = 0.0;
            }
        }
        let sources: Vec<usize> = (0..self.fire.entries.len())
            .filter(|&i| self.fire.entries[i].burning())
            .collect();
        for &s in &sources {
            let (at, far) = {
                let e = &self.fire.entries[s];
                (e.at, reach(e))
            };
            // bodies within its reach, nearest first (never by their ids, D-160)
            let mut found: Vec<(f32, Vec3, Key)> = Vec::new();
            if let Ok(shape) = Shape::new_sphere(far) {
                let q = oxijolt::CollideShape::new(&shape, v3(at), Quat::IDENTITY.into());
                // (what moves only: the town's static compounds answer a hit for every child)
                let layers = [
                    oxijolt::ObjectLayer::MOVING,
                    vehicle::PANEL,
                    vehicle::CABIN,
                    vehicle::FLESH,
                ];
                if let Ok(hits) = self
                    .world
                    .collide_shape(&q, &QueryFilter::new().object_layers(&layers))
                {
                    for h in hits {
                        let Some(&owner) = self.fire.by_body.get(&h.body) else {
                            continue;
                        };
                        let p = self.body_at(h.body);
                        let key = match owner {
                            Owner::Obj(o) => {
                                if self.objs[o].burns == Burnable::No {
                                    continue;
                                }
                                // (a barrel is its own)
                                if let Some(b) = self.barrels.iter().position(|b| b.obj == o) {
                                    Key::Barrel(b)
                                } else {
                                    Key::Obj(o)
                                }
                            }
                            Owner::Veh(slot) => Key::Veh(slot, VehPart::Body),
                            Owner::Flesh(first) => Key::Flesh(first),
                            Owner::Spider(i) => Key::Spider(i),
                        };
                        found.push((p.distance(at), p, key));
                    }
                }
            }
            for (k, p) in self.players.iter().enumerate() {
                if matches!(p.mode, Mode::Dead { .. }) {
                    continue;
                }
                if let Some(pp) = self.player_at(k) {
                    if pp.distance(at) < far + 1.0 {
                        found.push((pp.distance(at), pp, Key::Player(p.id)));
                    }
                }
            }
            for st in &self.fire.statics {
                let mid = Vec3::new(
                    (st.b[0] + st.b[3]) / 2.0,
                    (st.b[1] + st.b[4]) / 2.0,
                    (st.b[2] + st.b[5]) / 2.0,
                );
                let r = Vec3::new(st.b[3] - st.b[0], st.b[4] - st.b[1], st.b[5] - st.b[2]).length()
                    / 2.0;
                if mid.distance(at) < far + r {
                    found.push((mid.distance(at), mid, Key::Static(static_key(&st.b))));
                }
            }
            found.sort_by(|a, b| {
                a.0.total_cmp(&b.0)
                    .then(a.1.x.total_cmp(&b.1.x))
                    .then(a.1.y.total_cmp(&b.1.y))
                    .then(a.1.z.total_cmp(&b.1.z))
            });
            for (_, _, key) in found {
                match key {
                    Key::Veh(slot, _) => self.fire_vehicle(slot),
                    _ => {
                        self.fire_entry(key);
                    }
                }
            }
        }
        phase(&mut self.fire, 2);
        // what of each surface is open to the air: a face against a neighbour (a box within
        // `TOUCH` of it) or on the ground burns little, a sixth of a box's surface each
        self.fire_exposure();
        // each burning entry's neighbours
        let mut near = Vec::new();
        for s in 0..self.fire.entries.len() {
            let e = &self.fire.entries[s];
            if !e.burning() {
                continue;
            }
            let far = reach(e);
            let list: Vec<usize> = (0..self.fire.entries.len())
                .filter(|&t| t != s)
                .filter(|&t| {
                    let o = &self.fire.entries[t];
                    o.at.distance(e.at) < far + o.r
                })
                .collect();
            near.push((s, list));
        }
        self.fire.near = near;
        phase(&mut self.fire, 3);
    }

    /// Each solid entry's share of its surface open to the air: less a sixth for each neighbour
    /// box against it and for the ground under it (what is in the flames' reach is looked at only).
    fn fire_exposure(&mut self) {
        let solid = |e: &Entry| matches!(e.key, Key::Obj(_) | Key::Static(_)) && e.fuel.is_some();
        let n = self.fire.entries.len();
        let mut out = vec![1.0f32; n];
        for a in 0..n {
            let ea = &self.fire.entries[a];
            if !solid(ea) || (!ea.burning() && ea.temp < AMBIENT + 50.0) {
                continue;
            }
            let (lo, hi) = (
                ea.at - Vec3::new(ea.r, ea.h, ea.r) - Vec3::splat(TOUCH),
                ea.at + Vec3::new(ea.r, ea.h, ea.r) + Vec3::splat(TOUCH),
            );
            let mut faces = 0.0f32;
            for b in 0..n {
                let eb = &self.fire.entries[b];
                if a == b || !matches!(eb.key, Key::Obj(_) | Key::Static(_)) {
                    continue;
                }
                let (blo, bhi) = (
                    eb.at - Vec3::new(eb.r, eb.h, eb.r),
                    eb.at + Vec3::new(eb.r, eb.h, eb.r),
                );
                if lo.cmple(bhi).all() && hi.cmpge(blo).all() {
                    faces += 1.0;
                }
            }
            let floor = self.floor_at(ea.at.x, ea.at.z, ea.at.y);
            if ea.at.y - ea.h < floor + TOUCH {
                faces += 1.0;
            }
            out[a] = (1.0 - faces / 6.0).max(EXPOSED_LEAST);
        }
        for (e, x) in self.fire.entries.iter_mut().zip(out) {
            e.exposed = x;
        }
    }

    /// The flux on every entry from the fires near it.
    fn fire_heat(&mut self) {
        for e in &mut self.fire.entries {
            e.q = 0.0;
            e.pilot = false;
        }
        let near = std::mem::take(&mut self.fire.near);
        let mut add: Vec<(usize, f32, bool, Option<u32>)> = Vec::new();
        for (s, list) in &near {
            let Some(src) = self.fire.entries.get(*s) else {
                continue;
            };
            if !src.burning() {
                continue;
            }
            for &t in list {
                let Some(tgt) = self.fire.entries.get(t) else {
                    continue;
                };
                // (a fire passes heat to other things only once it has burned a minute, fire2)
                if !spreads(src, tgt) {
                    continue;
                }
                let (mut q, pilot) = flux(src, tgt);
                // (a tank under a car's floor is shielded by its body from all but its own car's
                // fires and what burns under it)
                if let Key::Veh(slot, VehPart::Tank | VehPart::Battery) = tgt.key {
                    let own = matches!(src.key, Key::Veh(s, _) if s == slot);
                    if !own && !matches!(src.key, Key::Pool(_)) {
                        q *= TANK_SHIELD;
                    }
                }
                if q > 0.0 || pilot {
                    add.push((t, q, pilot, src.by));
                }
            }
        }
        self.fire.near = near;
        for (t, q, pilot, by) in add {
            let e = &mut self.fire.entries[t];
            e.q = (e.q + q).min(FLUX_MOST);
            e.pilot |= pilot;
            if e.by.is_none() {
                e.by = by;
            }
        }
    }

    /// Each entry's surface heats and cools, catches, burns and goes out.
    fn fire_burn(&mut self, dt: f32) {
        let mut caught = Vec::new();
        for e in &mut self.fire.entries {
            if step_entry(e, dt) {
                caught.push(e.at);
            }
        }
        if !caught.is_empty() {
            self.fire.fresh = true;
        }
        // (each catching by heat is heard: a soft whump, fire4; the owner, "most things should have
        // a sound effect")
        for at in caught {
            self.event("catch", at, json!({}));
        }
    }

    /// What burning does: zombies and spiders die, spiders flee, players die or put it out, a
    /// vehicle's tank gives and its engine dies, char weakens welds, pools spread.
    fn fire_effects(&mut self, dt: f32) {
        self.fire_wind();
        let mut i = 0;
        while i < self.fire.entries.len() {
            let key = self.fire.entries[i].key;
            match key {
                Key::Flesh(first) => self.fire_on_flesh(i, first),
                Key::Spider(s) => self.fire_on_spider(i, s),
                Key::Player(id) => self.fire_on_player(i, id, dt),
                Key::Veh(slot, part) => self.fire_on_vehicle(i, slot, part, dt),
                Key::Obj(o) => self.fire_on_thing(i, o),
                _ => {}
            }
            i += 1;
        }
        // what has cooled and never caught goes (it is made again when heat reaches it)
        let before = self.fire.entries.len();
        let gone_ids: Vec<u32> = self
            .fire
            .entries
            .iter()
            .filter(|e| cold(e))
            .filter(|e| e.sent.0 > 0)
            .map(|e| e.id)
            .collect();
        self.fire.entries.retain(|e| !cold(e));
        if self.fire.entries.len() != before {
            self.fire.gone_flames.extend(gone_ids);
            self.fire.reindex();
            self.fire.fresh = true;
        }
    }

    /// The living on fire going fast through the open air: past `OUT_SPEED` for `OUT_SECS` their
    /// fire goes out (fire2). Their speed is how far they went since the last round.
    fn fire_wind(&mut self) {
        let secs = EVERY as f32 * DT;
        for i in 0..self.fire.entries.len() {
            let (key, at, last, burning) = {
                let e = &self.fire.entries[i];
                (e.key, e.at, e.last, e.burning())
            };
            // (and loose things, fire3: the owner, "speed/wind should affect creates but not cars
            // since that is more of a gas/electric fire")
            if !matches!(
                key,
                Key::Player(_) | Key::Flesh(_) | Key::Spider(_) | Key::Obj(_)
            ) {
                continue;
            }
            self.fire.entries[i].last = Some(at);
            let speed = last.map_or(0.0, |l| l.distance(at) / secs);
            let open = match key {
                Key::Player(id) => self
                    .players
                    .iter()
                    .position(|p| p.id == id)
                    .is_some_and(|k| self.in_open_air(k)),
                _ => true,
            };
            let e = &mut self.fire.entries[i];
            if !burning || !open || speed <= OUT_SPEED {
                e.fast = 0.0;
                continue;
            }
            e.fast += secs;
            if e.fast < OUT_SECS {
                continue;
            }
            e.fast = 0.0;
            e.lit = 0.0;
            e.heat = 0.0;
            e.since = 0.0;
            e.rolled = 0.0;
            e.temp = AMBIENT + 40.0;
            let dose = e.dose;
            println!("play: {key:?}'s fire blew out at {speed:.1} m/s (a dose of {dose:.0})");
            let who = match key {
                Key::Player(id) => json!(id),
                _ => Value::Null,
            };
            self.event("fire_out", at, json!({"who": who, "wind": true}));
        }
    }

    /// Whether player `k` is in the open air: on foot, thrown, on a bike, in an open car or one whose
    /// roof is gone; not in a closed car.
    pub(crate) fn in_open_air(&self, k: usize) -> bool {
        let slot = match self.players[k].mode {
            Mode::Drive { veh } => veh,
            Mode::Ride {
                car: seats::Car::Jolt(s),
            } => s,
            Mode::Dead { .. } => return false,
            _ => return true,
        };
        let Some(v) = self.vehs.get(slot) else {
            return true;
        };
        if v.file.open || v.file.kind == "bike" {
            return true;
        }
        let mut roofs = v
            .built
            .panels
            .iter()
            .filter(|p| p.id.contains("roof"))
            .peekable();
        roofs.peek().is_some() && roofs.all(|p| p.weld.is_none())
    }

    fn fire_on_flesh(&mut self, i: usize, first: BodyId) {
        let e = &self.fire.entries[i];
        if e.killed {
            return;
        }
        let consumed = e.fuel.is_some() && e.mass0 > 0.0 && e.mass <= 0.0;
        let dose = e.dose;
        let by = e.by;
        // (the witch: a dose of her own kills her, D-213)
        if self.witch_first() == Some(first) {
            let (burning, at) = (e.burning(), e.at);
            self.witch_burns(dose, burning, at);
            if self.witch_first().is_none() {
                self.fire.entries[i].killed = true;
            }
            return;
        }
        let Some(z) = self
            .zombies
            .iter()
            .position(|z| z.body.parts.first() == Some(&first))
        else {
            return;
        };
        if self.zombies[z].brain.is_none() {
            self.fire.entries[i].killed = true;
            return;
        }
        if dose >= ZOMBIE_DOSE || consumed {
            let was = self.zombie_alive(z);
            if let Ok(mut r) = self.world.ragdoll_mut(self.zombies[z].body.id) {
                r.stop_motors();
            }
            let zb = &mut self.zombies[z];
            zb.brain = None;
            zb.settle = 0;
            self.fire.entries[i].killed = true;
            self.tally_zombie(z, was, "zombies_other", by);
            let at = self.fire.entries[i].at;
            println!(
                "play: a zombie burnt to death (a dose of {:.0}) at {at:.1?}",
                dose
            );
            self.event("burnt", at, json!({"what": "zombie"}));
        }
    }

    fn fire_on_spider(&mut self, i: usize, s: usize) {
        let (burning, dose, at, killed) = {
            let e = &self.fire.entries[i];
            (e.burning(), e.dose, e.at, e.killed)
        };
        if killed || self.spiders.get(s).is_none_or(|h| h.dead.is_some()) {
            return;
        }
        // on fire it flees: away from the nearest other fire, or from where it stands now
        if burning && self.fire.entries[i].told.is_none() {
            let was = self.spiders[s].told;
            self.fire.entries[i].told = Some(was);
            let from = self
                .fire
                .entries
                .iter()
                .filter(|o| o.burning() && o.key != Key::Spider(s))
                .min_by(|a, b| a.at.distance(at).total_cmp(&b.at.distance(at)))
                .map(|o| o.at);
            let away = match from {
                Some(f) => (at - f).with_y(0.0).normalize_or(Vec3::Z),
                None => self.spiders[s].dir.with_y(0.0).normalize_or(Vec3::Z) * -1.0,
            };
            self.spiders[s].told = Some((away, 1.0));
            println!("play: a spider caught fire and flees at {at:.1?}");
        }
        if dose >= SPIDER_DOSE {
            let by = self.fire.entries[i].by;
            let told = self.fire.entries[i].told.take().flatten();
            self.spiders[s].told = told;
            self.fire.entries[i].killed = true;
            println!("play: a spider burnt to death (a dose of {dose:.0}) at {at:.1?}");
            self.spider_dies(s, Vec3::ZERO, 0.0, json!(by));
        }
    }

    fn fire_on_player(&mut self, i: usize, id: u32, dt: f32) {
        let Some(k) = self.players.iter().position(|p| p.id == id) else {
            return;
        };
        let (burning, dose) = {
            let e = &self.fire.entries[i];
            (e.burning(), e.dose)
        };
        // stop, drop and roll: crouched and still a second puts it out
        if burning {
            let p = &self.players[k];
            let still = p.vel.with_y(0.0).length() < ROLL_STILL;
            let e = &mut self.fire.entries[i];
            if p.mode == Mode::Walk && p.input.roll && still {
                e.rolled += dt;
                if e.rolled >= ROLL_SECS {
                    e.lit = 0.0;
                    e.heat = 0.0;
                    e.since = 0.0;
                    e.rolled = 0.0;
                    e.temp = AMBIENT + 40.0;
                    let at = e.at;
                    println!("play: player {id} put their fire out (a dose of {dose:.0})");
                    self.event("fire_out", at, json!({"who": id}));
                    return;
                }
            } else {
                e.rolled = 0.0;
            }
        }
        if dose >= PLAYER_DOSE {
            let (lit, by) = {
                let e = &self.fire.entries[i];
                (e.lit, e.by)
            };
            if self.fire.entries[i].killed {
                return;
            }
            self.fire.entries[i].killed = true;
            println!("play: player {id} burnt to death (a dose of {dose:.0})");
            let corpses = self.corpses.len();
            // (wherever they are: in a seat they die in it, D-171; `kill` alone did nothing to
            // someone in a vehicle, who has no body on foot, fire2)
            self.kill_aboard(k, stats::Cause::Other);
            // their body burns on where it fell
            if self.corpses.len() > corpses && lit > 0.0 {
                if let Some(&first) = self.corpses.last().and_then(|c| c.parts.first()) {
                    self.fire_bodies();
                    if let Some(c) = self.fire_entry(Key::Flesh(first)) {
                        let ce = &mut self.fire.entries[c];
                        light_up(ce, lit);
                        ce.by = by;
                        ce.dose = PLAYER_DOSE;
                    }
                }
            }
        }
    }

    fn fire_on_vehicle(&mut self, i: usize, slot: usize, part: VehPart, dt: f32) {
        let (temp, burnt, spilled, at) = {
            let e = &self.fire.entries[i];
            (e.temp, e.burnt(), e.spilled, e.at)
        };
        if part == VehPart::Tank && spilled {
            self.fire_pour(i, dt);
        }
        match part {
            VehPart::Tank if !spilled && temp >= TANK_FAILS => {
                println!(
                    "play: a {}'s tank gave at {temp:.0} °C",
                    self.vehs[slot].model
                );
                self.fire_spill(i, false);
            }
            // (its pack alight: its motor is dead, fire2; not `burning`, which is a blown-up car's,
            // D-30, and draws its engine bay's flames)
            VehPart::Battery | VehPart::Motor
                if self.fire.entries[i].burning() && self.vehs[slot].engine > 0.0 =>
            {
                self.vehs[slot].engine = 0.0;
                println!(
                    "play: a {}'s {} burns: its motor is dead",
                    self.vehs[slot].model,
                    if part == VehPart::Motor {
                        "motor"
                    } else {
                        "battery"
                    }
                );
            }
            // (its engine bay burnt out: dead, as a blown-up car's, D-30; a wreck to the tidying)
            VehPart::Engine if burnt > 0.5 && !self.vehs[slot].burning => {
                self.vehs[slot].burning = true;
                self.vehs[slot].engine = 0.0;
                println!("play: a {}'s engine burnt out", self.vehs[slot].model);
                let _ = at;
            }
            VehPart::Inside if burnt > 0.5 && !self.fire.entries[i].weakened => {
                self.fire.entries[i].weakened = true;
                // (its panels' welds hold less: their mounts and seams burnt)
                for p in &mut self.vehs[slot].built.panels {
                    p.breaks *= CHAR_HOLDS;
                    p.twist *= CHAR_HOLDS;
                }
            }
            _ => {}
        }
    }

    fn fire_on_thing(&mut self, i: usize, o: usize) {
        let e = &self.fire.entries[i];
        if e.weakened || e.burnt() < 0.5 {
            return;
        }
        self.fire.entries[i].weakened = true;
        if let Some(f) = self.things.iter_mut().find(|f| f.obj == o) {
            if let Some((b, t)) = f.hold {
                f.hold = Some((b * CHAR_HOLDS, t * CHAR_HOLDS));
            }
        }
    }

    /// A torn tank still running out (fire2): what leaves it this round lands on the road under it,
    /// in the pool it lies over if the tank is still over that pool, else in a new pool there; a
    /// pool never moves (the owner, on the first rear-end film: "the fire starts but then the cars
    /// leave the fire and then fire jumps back to the cars. odd."). A car still moving leaves a
    /// trail of pools, `TRAIL_GAP` apart, at most `TRAIL_MOST`.
    fn fire_pour(&mut self, i: usize, dt: f32) {
        let (tank, at, by, flow) = {
            let e = &self.fire.entries[i];
            if !e.spilled || e.spill <= 0.0 {
                return;
            }
            (e.key, e.at, e.by, e.flow)
        };
        let l = {
            let e = &mut self.fire.entries[i];
            let l = (flow * dt).min(e.spill);
            e.spill -= l;
            l
        };
        let ground = self.floor_at(at.x, at.z, at.y + 0.5);
        let under = Vec3::new(at.x, ground + 0.01, at.z);
        // (the newest pool of this tank's, if the tank still stands over it)
        let mine: Vec<usize> = (0..self.fire.entries.len())
            .filter(|&p| self.fire.entries[p].from == Some(tank))
            .collect();
        let last = mine
            .iter()
            .copied()
            .max_by_key(|&p| self.fire.entries[p].id);
        let join = last.filter(|&p| {
            let e = &self.fire.entries[p];
            e.at.with_y(0.0).distance(under.with_y(0.0)) < e.r.max(TRAIL_GAP)
                || mine.len() >= TRAIL_MOST
        });
        match join {
            Some(p) => {
                let e = &mut self.fire.entries[p];
                e.mass += l * PETROL_KG_L;
                e.mass0 += l * PETROL_KG_L;
                let area = (e.mass0 / PETROL_KG_L / 1000.0) / SPILL_DEEP;
                e.r = (area / std::f32::consts::PI).sqrt().max(e.r);
                e.area = std::f32::consts::PI * e.r * e.r;
                e.out = false;
            }
            None => {
                self.fire_new_pool(tank, under, l, by, false);
            }
        }
        self.fire.fresh = true;
    }

    /// A new pool of `litres` at `at` (on the road) from `tank`, alight if `lit`.
    fn fire_new_pool(
        &mut self,
        tank: Key,
        at: Vec3,
        litres: f32,
        by: Option<u32>,
        lit: bool,
    ) -> usize {
        self.fire.next_pool += 1;
        let key = Key::Pool(self.fire.next_pool);
        let mass = litres * PETROL_KG_L;
        let area = (litres / 1000.0) / SPILL_DEEP;
        let r = (area / std::f32::consts::PI).sqrt();
        let mut e = Entry::new(key, Some(Fuel::Petrol), at, r, 0.01, area, mass);
        e.by = by;
        e.from = Some(tank);
        let p = self.fire.add(e);
        self.fire.fresh = true;
        if lit {
            light_up(&mut self.fire.entries[p], 1.0);
        }
        p
    }

    /// Tank entry `i` gives: its petrol runs out over `SPILL_SECS` onto the road under it
    /// (`fire_pour`), the first of it lit at once if `lit` (a blast, a crash's sparks), the rest when
    /// a flame meets it.
    pub(crate) fn fire_spill(&mut self, i: usize, lit: bool) {
        let tank = self.fire.entries[i].key;
        let (litres, at, by) = {
            let e = &mut self.fire.entries[i];
            e.spilled = true;
            e.mass = 0.0;
            (e.spill, e.at, e.by)
        };
        if litres <= 0.0 {
            return;
        }
        // (the tank tearing open and the petrol gushing out, heard, fire4)
        self.event("tank_tore", at, json!({"lit": lit}));
        let flow = litres / SPILL_SECS;
        let first = (flow * EVERY as f32 * DT).min(litres);
        {
            let e = &mut self.fire.entries[i];
            e.flow = flow;
            e.spill = litres - first;
        }
        let ground = self.floor_at(at.x, at.z, at.y + 0.5);
        self.fire_new_pool(tank, Vec3::new(at.x, ground + 0.01, at.z), first, by, lit);
        println!(
            "play: {litres:.1} L of petrol spilled at ({:.1}, {:.1}){}",
            at.x,
            at.z,
            if lit { ", alight" } else { "" }
        );
    }

    /// Vehicle `slot` after the world's step (D-188's addition), its velocity `v`, its turn `rot`,
    /// its change of velocity this tick `change`: a bad crash starts a fire. The crash's change of
    /// velocity (its velocity against the most different within the ram's window, D-30's quarter
    /// second, km/h) past the world's `crash_fire`, struck at its front: its engine bay catches
    /// (its fluids over the hot engine); at its back or a side, its tank tears and the crash's sparks
    /// light the petrol. A tank its file places (`[tank]`, the hatchback's behind its rear axle)
    /// tears instead when a crumple panel round it and no higher has been pushed in its `guard`.
    /// Once each.
    pub(crate) fn fire_crash_check(&mut self, slot: usize, v: Vec3, rot: Quat, change: Vec3) {
        if self.fire_off() {
            return;
        }
        if self.fire.vels.len() <= slot {
            self.fire
                .vels
                .resize(slot + 1, std::collections::VecDeque::new());
        }
        let h = &mut self.fire.vels[slot];
        h.push_back(v);
        if h.len() > CRASH_TICKS {
            h.pop_front();
        }
        let dv = change.length();
        let veh = &self.vehs[slot];
        if dv <= CRASH_TICK_DV || veh.burning || veh.file.kind == "bike" {
            return;
        }
        let delta = h.iter().map(|w| (v - *w).length()).fold(0.0f32, f32::max) * 3.6;
        let toward = rot.inverse() * -(change / dv);
        let model = veh.model;
        // a tank its file places: torn when the crumple round it reaches it
        if let Some(t) = veh.file.tank.clone() {
            let at = Vec3::from(t.at);
            let pushed = veh
                .built
                .panels
                .iter()
                .filter(|p| p.weld.is_some())
                .filter(|p| p.at.distance(at) < gmat::vehicle::TANK_NEAR && p.at.y <= at.y + 0.25)
                .map(|p| (p.crushed(&self.world), p.id.clone()))
                .max_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((c, id)) = pushed {
                if c >= t.guard {
                    self.fire_vehicle(slot);
                    if let Some(&e) = self.fire.index.get(&Key::Veh(slot, VehPart::Tank)) {
                        if !self.fire.entries[e].spilled {
                            println!(
                                "play: a {model}'s tank tore: its {id} pushed in {c:.2} m (a crash of {delta:.0} km/h)"
                            );
                            self.fire_spill(e, true);
                        }
                    }
                }
            }
        }
        // an electric's pack, crushed in a crash past `BATTERY_CRASH` times the world's
        // `crash_fire`: its cells short and heat (fire2), sparking, then running away
        let electric = self.vehs[slot].file.engine.electric;
        if electric
            && delta >= BATTERY_CRASH * self.settings.get(settings::K::CrashFire)
            && self.vehs[slot].battery.fault == 0.0
        {
            let rated = self.vehs[slot].file.engine.power;
            self.vehs[slot].battery.fault = battery::short_heat(rated);
            println!(
                "play: a {model} crashed ({delta:.0} km/h): its battery is crushed and shorting"
            );
        }
        if delta < self.settings.get(settings::K::CrashFire) {
            return;
        }
        self.fire_vehicle(slot);
        if toward.z > 0.5 {
            let Some(&e) = self.fire.index.get(&Key::Veh(slot, VehPart::Engine)) else {
                return;
            };
            let en = &mut self.fire.entries[e];
            if en.burning() || en.out {
                return;
            }
            light_up(en, 0.2);
            self.fire.fresh = true;
            let at = en.at;
            println!("play: a {model} crashed ({delta:.0} km/h): its engine bay caught");
            self.event("ignite", at, json!({"crash": true}));
        } else if self.vehs[slot].file.tank.is_none() {
            if let Some(&t) = self.fire.index.get(&Key::Veh(slot, VehPart::Tank)) {
                if self.fire.entries[t].spilled {
                    return;
                }
                println!("play: a {model} crashed ({delta:.0} km/h): its tank tore");
                self.fire_spill(t, true);
            }
        }
    }

    /// Vehicle `slot`'s engines shot out (the attack helicopter's, D-205): its engine bay catches,
    /// `share` of it alight.
    pub(crate) fn fire_engine_shot(&mut self, slot: usize, share: f32) {
        if self.fire_off() {
            return;
        }
        self.fire_bodies();
        self.fire_vehicle(slot);
        if let Some(&e) = self.fire.index.get(&Key::Veh(slot, VehPart::Engine)) {
            light_up(&mut self.fire.entries[e], share);
        }
        self.fire.fresh = true;
    }

    /// The attack helicopter's fuel cell shot through (D-205, the owner's word of 2026-11-27): its
    /// engine bay a `share` alight and its tank torn open, the fuel running out alight; `by` who
    /// shot it.
    pub(crate) fn fire_fuel_shot(&mut self, slot: usize, share: f32, by: Option<u32>) {
        if self.fire_off() {
            return;
        }
        self.fire_bodies();
        self.fire_vehicle(slot);
        if let Some(&e) = self.fire.index.get(&Key::Veh(slot, VehPart::Engine)) {
            light_up(&mut self.fire.entries[e], share);
            self.fire.entries[e].by = by;
        }
        if let Some(&t) = self.fire.index.get(&Key::Veh(slot, VehPart::Tank))
            && !self.fire.entries[t].spilled
        {
            self.fire.entries[t].by = by;
            self.fire_spill(t, true);
        }
        self.fire.fresh = true;
    }

    /// Vehicle `slot` blew up (D-30): its engine bay catches and its tank gives, the blast lighting
    /// what spills.
    pub(crate) fn fire_blown(&mut self, slot: usize, by: Option<u32>) {
        if self.fire_off() {
            return;
        }
        self.fire_bodies();
        self.fire_vehicle(slot);
        if let Some(&e) = self.fire.index.get(&Key::Veh(slot, VehPart::Engine)) {
            light_up(&mut self.fire.entries[e], 0.5);
            self.fire.entries[e].by = by;
        }
        if let Some(&t) = self.fire.index.get(&Key::Veh(slot, VehPart::Tank)) {
            self.fire.entries[t].by = by;
            if !self.fire.entries[t].spilled {
                self.fire_spill(t, true);
            }
        }
        self.fire.fresh = true;
    }

    /// A flame thrower's burning fuel met `body` at `point` (D-207): what it is catches as the
    /// spell lights it, if it burns: a thing, a zombie or the dead, a spider, a vehicle at the
    /// nearest part of it that burns within `SPRAY_NEAR`. Whether it caught or burns already
    /// (false: the fuel runs off it). `fire_bodies` first, once a tick.
    pub(crate) fn fire_touch(&mut self, body: BodyId, point: Vec3, by: Option<u32>) -> bool {
        if self.fire_off() {
            return false;
        }
        let key = match self.fire.by_body.get(&body).copied() {
            Some(Owner::Obj(o)) => {
                if self.barrels.iter().any(|b| b.obj == o) {
                    return true;
                }
                Key::Obj(o)
            }
            Some(Owner::Flesh(first)) => Key::Flesh(first),
            Some(Owner::Spider(i)) => Key::Spider(i),
            Some(Owner::Veh(slot)) => {
                self.fire_vehicle(slot);
                let near = self
                    .fire
                    .entries
                    .iter()
                    .filter(
                        |e| matches!(e.key, Key::Veh(s, p) if s == slot && p != VehPart::Battery),
                    )
                    .filter(|e| e.fuel.is_some() && !e.out)
                    .map(|e| (self.fire_part_gap(slot, e, point), e.key))
                    .min_by(|a, b| a.0.total_cmp(&b.0));
                match near {
                    Some((d, key)) if d < SPRAY_NEAR => key,
                    _ => return false,
                }
            }
            None => return false,
        };
        self.ignite(key, by)
    }

    /// `litres` of a flame thrower's burning fuel landed at `at` on something that does not burn
    /// (D-207): a box of the town's that burns there catches; else it burns on the ground under
    /// it as a pool (D-188's spilled petrol), joined to a sprayed pool within `SPRAY_JOIN` of it,
    /// alight. Nothing from more than 4 m over the ground (it burns out as it falls).
    pub(crate) fn fire_splash(&mut self, at: Vec3, litres: f32, by: Option<u32>) {
        if self.fire_off() || litres <= 0.0 {
            return;
        }
        self.fire_statics();
        let st = self
            .fire
            .statics
            .iter()
            .find(|s| {
                let m = 0.05;
                at.x >= s.b[0].min(s.b[3]) - m
                    && at.x <= s.b[0].max(s.b[3]) + m
                    && at.y >= s.b[1].min(s.b[4]) - m
                    && at.y <= s.b[1].max(s.b[4]) + m
                    && at.z >= s.b[2].min(s.b[5]) - m
                    && at.z <= s.b[2].max(s.b[5]) + m
            })
            .map(|s| Key::Static(static_key(&s.b)));
        if let Some(k) = st {
            self.ignite(k, by);
            return;
        }
        let ground = self.floor_at(at.x, at.z, at.y + 0.3);
        if at.y - ground > 4.0 {
            return;
        }
        let at = Vec3::new(at.x, ground + 0.01, at.z);
        let join = self.fire.entries.iter().position(|e| {
            e.from == Some(SPRAYED)
                && (e.at.y - at.y).abs() < 0.5
                && e.at.with_y(0.0).distance(at.with_y(0.0)) < e.r.max(SPRAY_JOIN)
        });
        match join {
            Some(p) => {
                let e = &mut self.fire.entries[p];
                e.mass += litres * PETROL_KG_L;
                e.mass0 = e.mass0.max(e.mass);
                let area = (e.mass / PETROL_KG_L / 1000.0) / SPILL_DEEP;
                e.r = (area / std::f32::consts::PI).sqrt().max(e.r);
                e.area = std::f32::consts::PI * e.r * e.r;
                e.out = false;
                if !e.burning() {
                    light_up(e, 1.0);
                }
            }
            None => {
                self.fire_new_pool(SPRAYED, at, litres, by, true);
            }
        }
        self.fire.fresh = true;
    }

    /// Lights `key` (made an entry if new) as the spell does: a share of it alight, if it can burn
    /// and is not burnt out. Whether it caught.
    pub(crate) fn ignite(&mut self, key: Key, by: Option<u32>) -> bool {
        if self.fire.entries.is_empty() {
            self.fire_bodies();
        }
        self.fire_statics();
        if let Key::Veh(slot, _) = key {
            self.fire_vehicle(slot);
        }
        let Some(i) = self.fire_entry(key) else {
            return false;
        };
        let e = &mut self.fire.entries[i];
        let Some(f) = e.fuel else { return false };
        if e.out || e.burning() || e.mass <= f.burns().char * e.mass0 + 1e-3 {
            return e.burning();
        }
        light_up(e, SPELL_START);
        e.by = by;
        self.fire.fresh = true;
        true
    }

    /// The fire spell (D-188; fire2, the owner: "fire spells should work on almost everything,
    /// eventually even walls but let's wait on that"): the first thing the look meets within the
    /// spell's reach catches if it can burn (a player too), a vehicle at the part where the look met
    /// it (a tyre, its engine bay, its inside), and metal where nothing burns heats
    /// (`SPELL_HEAT`); the ground, walls and buildings still do not.
    pub(crate) fn cast_fire(
        &mut self,
        k: usize,
        eye: Vec3,
        look: Vec3,
    ) -> Result<(), &'static str> {
        let hit = self.spell_ray(k, eye, look);
        let far = hit.map_or(crate::spells::REACH, |h| h.3);
        self.fire_bodies();
        self.fire_statics();
        let id = self.players[k].id;
        let from = self.wand_tip(k).unwrap_or(eye + look * 0.6);
        // a player nearer than what the look meets: they catch
        if let Some((j, d)) = self.player_on_look(k, eye, look, far) {
            let who = self.players[j].id;
            if !self.ignite(Key::Player(who), Some(id)) {
                return Err("burns already");
            }
            let point = eye + look * d;
            println!("play: the fire spell lit player {who}");
            self.event(
                "ignite",
                point,
                json!({"by": id, "from": [from.x, from.y, from.z]}),
            );
            return Ok(());
        }
        let Some((body, point, _, _)) = hit else {
            return Err("nothing there within reach");
        };
        // a bat: it drops, burnt (twenty grams in a flame)
        if let Some(b) = self.bat_of_body(body) {
            self.bat_dies(b, "burnt");
            self.event(
                "ignite",
                point,
                json!({"by": id, "from": [from.x, from.y, from.z]}),
            );
            return Ok(());
        }
        let key = match self.fire.by_body.get(&body).copied() {
            Some(Owner::Obj(o)) => match self.barrels.iter().position(|b| b.obj == o) {
                Some(_) => return Err("it burns already"),
                None => Key::Obj(o),
            },
            Some(Owner::Flesh(first)) => Key::Flesh(first),
            Some(Owner::Spider(i)) => Key::Spider(i),
            Some(Owner::Veh(slot)) => {
                // the part of it where the look met it: a tyre, its engine bay or its inside if
                // one is within `SPELL_NEAR`, else its metal there heats (its tank, its battery,
                // its body)
                self.fire_vehicle(slot);
                let gap = |g: &Game, e: &Entry| g.fire_part_gap(slot, e, point);
                let burns = self
                    .fire
                    .entries
                    .iter()
                    .filter(
                        |e| matches!(e.key, Key::Veh(s, p) if s == slot && p != VehPart::Battery),
                    )
                    .filter(|e| e.fuel.is_some() && !e.out)
                    .map(|e| (gap(self, e), e.key))
                    .min_by(|a, b| a.0.total_cmp(&b.0));
                match burns {
                    Some((d, key)) if d < SPELL_NEAR => key,
                    _ => {
                        let metal = self
                            .fire
                            .entries
                            .iter()
                            .filter(|e| {
                                matches!(e.key, Key::Veh(s, VehPart::Tank | VehPart::Battery) if s == slot)
                                    && !e.spilled
                            })
                            .map(|e| (gap(self, e), e.key))
                            .filter(|(d, _)| *d < SPELL_NEAR)
                            .min_by(|a, b| a.0.total_cmp(&b.0))
                            .map_or(Key::Veh(slot, VehPart::Body), |m| m.1);
                        return self.fire_heat_metal(metal, point, id, from);
                    }
                }
            }
            None => {
                // a box of the town's that burns, or petrol on the ground
                let pool = self
                    .fire
                    .entries
                    .iter()
                    .find(|e| {
                        matches!(e.key, Key::Pool(_))
                            && e.at.with_y(0.0).distance(point.with_y(0.0)) < e.r + 0.2
                    })
                    .map(|e| e.key);
                let st = self
                    .fire
                    .statics
                    .iter()
                    .find(|s| {
                        let m = 0.03;
                        point.x >= s.b[0].min(s.b[3]) - m
                            && point.x <= s.b[0].max(s.b[3]) + m
                            && point.y >= s.b[1].min(s.b[4]) - m
                            && point.y <= s.b[1].max(s.b[4]) + m
                            && point.z >= s.b[2].min(s.b[5]) - m
                            && point.z <= s.b[2].max(s.b[5]) + m
                    })
                    .map(|s| Key::Static(static_key(&s.b)));
                match pool.or(st) {
                    Some(k) => k,
                    None => return Err("that does not burn"),
                }
            }
        };
        // (a thing of metal heats)
        if let Key::Obj(o) = key {
            if self.objs[o].burns == Burnable::Metal {
                return self.fire_heat_metal(key, point, id, from);
            }
        }
        if !self.ignite(key, Some(id)) {
            return Err(match self.fire.get(key) {
                Some(e) if e.out => "burnt out",
                _ => "that does not burn",
            });
        }
        println!("play: the fire spell lit {key:?} at {point:.2?}");
        self.event(
            "ignite",
            point,
            json!({"by": id, "from": [from.x, from.y, from.z]}),
        );
        Ok(())
    }

    /// The spell on metal (fire2): entry `key` (made if new) takes `SPELL_HEAT` (kJ/m²) over its
    /// skin; a tank heated past `TANK_FAILS` gives, a battery past its runaway catches.
    fn fire_heat_metal(
        &mut self,
        key: Key,
        point: Vec3,
        id: u32,
        from: Vec3,
    ) -> Result<(), &'static str> {
        let Some(i) = self.fire_entry(key) else {
            return Err("that does not burn");
        };
        let e = &mut self.fire.entries[i];
        e.temp += SPELL_HEAT / e.skin.max(0.1);
        e.by = e.by.or(Some(id));
        let t = e.temp;
        println!("play: the fire spell heated {key:?} to {t:.0} °C at {point:.2?}");
        self.event(
            "ignite",
            point,
            json!({"by": id, "from": [from.x, from.y, from.z], "heat": true}),
        );
        Ok(())
    }

    /// How far `p` is from vehicle `slot`'s part entry `e` (m): its inside by the cabin's box in the
    /// vehicle's frame, the rest by their round size.
    fn fire_part_gap(&self, slot: usize, e: &Entry, p: Vec3) -> f32 {
        if let (Key::Veh(_, VehPart::Inside), Some(v)) = (e.key, self.vehs.get(slot)) {
            if let Some((c, q)) = pose(&self.world, v.built.chassis) {
                let (lo, hi) = v.bounds;
                let l = q.inverse() * (p - c);
                let mid = (lo + hi) / 2.0;
                let half = (hi - lo).abs() / 2.0;
                let cabin_lo = Vec3::new(lo.x, lo.y + 0.3 * (hi.y - lo.y), mid.z - 0.55 * half.z);
                let cabin_hi = Vec3::new(hi.x, hi.y, mid.z + 0.55 * half.z);
                let out = (cabin_lo - l).max(l - cabin_hi).max(Vec3::ZERO);
                return out.length();
            }
        }
        (e.at.distance(p) - e.r).max(0.0)
    }

    /// What the page is told: each fire's flames whose level changed, each object's char that
    /// changed, each burnt box of the town's.
    fn fire_send(&mut self) {
        let mut flames: Vec<Value> = std::mem::take(&mut self.fire.gone_flames)
            .into_iter()
            .map(|id| json!([id, -1, 0, 0, 0, 0, 0, 0]))
            .collect();
        let mut chars: Vec<Value> = Vec::new();
        let mut boxes: Vec<Value> = Vec::new();
        for i in 0..self.fire.entries.len() {
            let (f, c) = {
                let e = &self.fire.entries[i];
                if let Key::Barrel(_) = e.key {
                    continue;
                }
                (e.flame_level(), e.char_level())
            };
            let sent = self.fire.entries[i].sent;
            // (two levels, twice the heat, before it is told again: not every flicker)
            let f = if f != 0 && sent.0 != 0 && f.abs_diff(sent.0) < 2 {
                sent.0
            } else {
                f
            };
            if f != sent.0 {
                flames.push(self.flame_json(i, f));
            }
            if c != sent.1 {
                let e = &self.fire.entries[i];
                match e.key {
                    Key::Static(_) => {
                        let lo = e.at - Vec3::new(e.r, e.h, e.r);
                        let st = self
                            .fire
                            .statics
                            .iter()
                            .find(|s| Key::Static(static_key(&s.b)) == e.key);
                        let b = st.map_or(
                            [lo.x, lo.y, lo.z, e.at.x + e.r, e.at.y + e.h, e.at.z + e.r],
                            |s| s.b,
                        );
                        boxes.push(json!([e.id, b[0], b[1], b[2], b[3], b[4], b[5], c]));
                    }
                    _ => {
                        for o in self.fire_char_objs(i) {
                            chars.push(json!([o, c]));
                        }
                    }
                }
            }
            self.fire.entries[i].sent = (f, c);
        }
        if flames.is_empty() && chars.is_empty() && boxes.is_empty() {
            return;
        }
        let mut e = json!({});
        if !flames.is_empty() {
            e["f"] = json!(flames);
        }
        if !chars.is_empty() {
            e["c"] = json!(chars);
        }
        if !boxes.is_empty() {
            e["x"] = json!(boxes);
        }
        self.fire.bytes += e.to_string().len() as u64 + 24;
        self.event_unheard("burn", Vec3::ZERO, e);
    }

    /// A fire's flames for the page: its number, the object they hang on (−1: at a place; −2 less a
    /// player's id: on that player), where
    /// (in that object's frame, or the world), its half width and half height, its level.
    fn flame_json(&self, i: usize, f: u8) -> Value {
        let e = &self.fire.entries[i];
        let r2 = |x: f32| (x * 100.0).round() / 100.0;
        // hung on its object, in that object's frame
        let on = e.anchor.and_then(|o| {
            let ob = self.objs.get(o)?;
            if !ob.alive {
                return None;
            }
            let (p, q) = pose(&self.world, ob.body?)?;
            Some((o, q.inverse() * (e.at - p)))
        });
        // (a player's hang on them where the page has them: −2 less their id)
        let (o, at) = match (e.key, on) {
            (Key::Player(id), _) => (-2 - id as i64, Vec3::Y * 0.9),
            (_, Some((o, l))) => (o as i64, l),
            (_, None) => (-1, e.at),
        };
        json!([e.id, o, r2(at.x), r2(at.y), r2(at.z), r2(e.r), r2(e.h), f])
    }

    /// The objects entry `i`'s char darkens: a thing's own, a body's parts, a vehicle's all.
    fn fire_char_objs(&self, i: usize) -> Vec<usize> {
        let e = &self.fire.entries[i];
        let parts_objs = |parts: &[BodyId]| -> Vec<usize> {
            parts.iter().filter_map(|&b| self.obj_of_body(b)).collect()
        };
        match e.key {
            Key::Obj(o) => vec![o],
            Key::Flesh(first) => self
                .zombies
                .iter()
                .map(|z| &z.body)
                .chain(self.corpses.iter())
                .chain(self.pieces.iter())
                // (the witch's too, D-213)
                .chain(self.witch.witch.as_ref().map(|w| &w.body))
                .find(|b| b.parts.first() == Some(&first))
                .map(|b| parts_objs(&b.parts))
                .unwrap_or_default(),
            Key::Spider(s) => self.spiders.get(s).map_or(Vec::new(), |h| {
                let sp = &h.spider;
                let mut all = vec![sp.torso, sp.abdomen];
                all.extend(sp.segments.iter().copied());
                parts_objs(&all)
            }),
            // (a vehicle darkens by its inside: what burns most of it)
            Key::Veh(slot, VehPart::Inside) => {
                self.vehs.get(slot).map_or(Vec::new(), |v| v.objs.clone())
            }
            _ => Vec::new(),
        }
    }

    /// Everything burning and charred now, for a page joining (the welcome's `fires`).
    pub(crate) fn fires_json(&self) -> Value {
        let mut flames = Vec::new();
        let mut chars = Vec::new();
        let mut boxes = Vec::new();
        for i in 0..self.fire.entries.len() {
            let e = &self.fire.entries[i];
            if let Key::Barrel(_) = e.key {
                continue;
            }
            let (f, c) = e.sent;
            if f > 0 {
                flames.push(self.flame_json(i, f));
            }
            if c > 0 {
                match e.key {
                    Key::Static(_) => {
                        if let Some(s) = self
                            .fire
                            .statics
                            .iter()
                            .find(|s| Key::Static(static_key(&s.b)) == e.key)
                        {
                            let b = s.b;
                            boxes.push(json!([e.id, b[0], b[1], b[2], b[3], b[4], b[5], c]));
                        }
                    }
                    _ => {
                        for o in self.fire_char_objs(i) {
                            chars.push(json!([o, c]));
                        }
                    }
                }
            }
        }
        json!({"f": flames, "c": chars, "x": boxes})
    }

    /// Spider `i` taken out of the list (a spawned one gone, D-177's addition): its own fire goes
    /// with it, the spiders after it are a place nearer the front, and every body's owner is read
    /// again.
    pub(crate) fn fire_spider_gone(&mut self, i: usize) {
        let mut gone = Vec::new();
        self.fire.entries.retain(|e| {
            let mine = e.key == Key::Spider(i);
            if mine && e.sent.0 > 0 {
                gone.push(e.id);
            }
            !mine
        });
        for e in self.fire.entries.iter_mut() {
            if let Key::Spider(j) = e.key
                && j > i
            {
                e.key = Key::Spider(j - 1);
            }
        }
        self.fire.gone_flames.extend(gone);
        self.fire.reindex();
        self.fire.near.clear();
        self.fire.fresh = true;
        self.fire_bodies();
    }

    /// A plot re-made (D-176): the fires on it go, and the town's boxes that burn are found again.
    pub(crate) fn fire_plot_gone(&mut self, area: &[Vec<[f32; 2]>]) {
        // (and the town's surfaces a round meets, D-198)
        self.flight.town_changed();
        let before = self.fire.entries.len();
        let mut gone = Vec::new();
        self.fire.entries.retain(|e| {
            let on = matches!(e.key, Key::Static(_) | Key::Pool(_)) && daily::on_area(area, e.at);
            if on {
                gone.push((e.id, e.key, e.sent));
            }
            !on
        });
        for (id, key, sent) in gone {
            if sent.0 > 0 {
                self.fire.gone_flames.push(id);
            }
            if let (Key::Static(_), true) = (key, sent.1 > 0) {
                self.event_unheard(
                    "burn",
                    Vec3::ZERO,
                    json!({"x": [[id, 0, 0, 0, 0, 0, 0, -1]]}),
                );
            }
        }
        if self.fire.entries.len() != before {
            self.fire.reindex();
            self.fire.fresh = true;
        }
        self.fire.statics_made = false;
    }

    /// Whether a person may start again at `feet` (fire3: a respawn beside a burning car burned the
    /// player to death again and again): no fire's heat there reaches `HURTS_FROM`, and no flame is
    /// near enough to light their clothes. Walls are not counted (heat passes them here, as
    /// everywhere in fire), so a spot behind a wall from a big fire is too hot too.
    pub(crate) fn fire_cool_at(&self, feet: Vec3) -> bool {
        let probe = Entry::new(
            Key::Player(u32::MAX),
            Some(Fuel::Cloth),
            feet + Vec3::Y * 0.9,
            0.3,
            0.9,
            0.6,
            2.0,
        );
        let (mut q, mut pilot) = (0.0f32, false);
        for e in &self.fire.entries {
            if !e.burning() || e.at.distance(probe.at) > REACH_MOST + e.r {
                continue;
            }
            let (f, p) = flux(e, &probe);
            q += f;
            pilot |= p;
        }
        q < HURTS_FROM && !pilot
    }

    /// The fires the zombies hear (D-179): each giving off more than 50 kW, its crackle as the page
    /// plays it.
    pub(crate) fn fire_noises(&self) -> Vec<Vec3> {
        self.fire
            .entries
            .iter()
            .filter(|e| e.burning() && e.heat >= 50.0 && !matches!(e.key, Key::Barrel(_)))
            .map(|e| e.at)
            .collect()
    }

    /// The fires' light on the ground at `p` (the light map's units, `dark`): each lights as a fire
    /// barrel's light does (2.0 strong, 15 m), stronger and further the more heat it gives off.
    pub(crate) fn fire_light_at(&self, p: Vec3) -> f32 {
        let mut sum = 0.0;
        for e in &self.fire.entries {
            if !e.burning() || matches!(e.key, Key::Barrel(_)) || e.heat < 10.0 {
                continue;
            }
            let k = (e.heat / BARREL_KW).max(0.1);
            let i = 2.0 * k.sqrt().clamp(0.3, 4.0) * 1.9 * 0.55;
            let r = 15.0 * k.powf(0.25).clamp(0.6, 2.5) * 1.15;
            let l = e.at + Vec3::Y * (e.h + 0.5);
            let d2 = l.distance_squared(p);
            if d2 >= r * r {
                continue;
            }
            let k2 = (r / 1.15 * 0.62).powi(2);
            let q = 1.0 - d2 / (r * r);
            sum += i * q * q / (1.0 + d2 / k2);
        }
        sum
    }
}

/// A box this near another (m) has that face against it, and burns at least this share of its
/// surface however packed in it is.
const TOUCH: f32 = 0.08;
const EXPOSED_LEAST: f32 = 0.25;

/// Heat from outside burns a surface faster, by at most this many times its free rate more (a
/// large pool's free rate already has its own flames' heat in it).
pub(crate) const BOOST_MOST: f32 = 1.0;

/// A fire goes out with this share of what can burn of it left (its embers, counted as char).
pub(crate) const OUT_AT: f32 = 0.05;

/// A charred thing's weld, and a burnt car's panels' welds, hold this share of what they did.
pub(crate) const CHAR_HOLDS: f32 = 0.3;

/// Entry `e` over `dt` s of fire's time, with the flux on it (`Entry::q`) as worked out: its
/// surface heats and cools, it catches (true when it does), burns and goes out; the living take a
/// dose.
pub(crate) fn step_entry(e: &mut Entry, dt: f32) -> bool {
    let mut lit_now = false;
    if let Key::Barrel(_) = e.key {
        return false;
    }
    match e.fuel {
        Some(f) if e.burning() => {
            let b = f.burns();
            e.burned += dt;
            // (its own burning on its own clock, `BURN_PACE` times fire's for a solid)
            let pace = f.pace();
            let pdt = dt * pace;
            let keep = b.char * e.mass0;
            let left = ((e.mass - keep) / ((1.0 - b.char) * e.mass0).max(1e-6)).clamp(0.0, 1.0);
            let share = e.lit * (left / 0.25).min(1.0);
            let boost = (e.q / (b.gasify * 1000.0)).min(BOOST_MOST * b.rate);
            let rate = b.rate * e.pool_k() + boost;
            let mdot = share * e.area * e.exposed * rate;
            e.mass = (e.mass - mdot * pdt).max(keep);
            e.heat = mdot * pace * b.heat * 1000.0;
            // its fire grows over it (faster under heat from outside)
            e.since += pdt * (1.0 + e.q / 10.0);
            let full = e.full_heat().max(1.0);
            e.lit = (b.grow * e.since * e.since / full).clamp(SPELL_START.min(e.lit), 1.0);
            e.temp = e.temp.max(b.ignite + 300.0);
            // (its flames die with the last of it: embers, then char)
            if e.mass <= keep + OUT_AT * (1.0 - b.char) * e.mass0 {
                e.mass = keep;
                e.out = true;
                e.lit = 0.0;
                e.heat = 0.0;
            }
        }
        Some(f) if !e.out => {
            let b = f.burns();
            e.temp = (e.temp + (e.q - loss(e.temp)) / e.skin * dt).max(AMBIENT);
            let catches = e.mass > b.char * e.mass0 + 1e-3
                && (e.temp >= b.ignite + AUTO_OVER || (e.temp >= b.ignite && e.pilot));
            if catches {
                light_up(e, SPELL_START);
                lit_now = true;
            }
        }
        _ => {
            e.temp = (e.temp + (e.q - loss(e.temp)) / e.skin * dt).max(AMBIENT);
        }
    }
    // the living and the dead: a dose from their own flames and from outside (their own clothes'
    // flames are on their skin from the moment they catch)
    if let Key::Flesh(_) | Key::Spider(_) | Key::Player(_) = e.key {
        let own = match e.fuel {
            Some(f) if e.burning() => f.burns().flame,
            _ => 0.0,
        };
        let qs = e.q + own;
        if qs > HURTS_FROM {
            e.dose += qs.powf(4.0 / 3.0) * dt;
        } else {
            e.dose *= 1.0 - HEALS * dt;
        }
    }
    lit_now
}

/// A lone surface of `fuel` (a 1 m² slab of 10 kg) as an entry, for the measures.
#[cfg(test)]
pub(crate) fn slab(fuel: Fuel) -> Entry {
    Entry::new(Key::Pool(0), Some(fuel), Vec3::ZERO, 0.5, 0.05, 1.0, 10.0)
}

/// Sets entry `e` alight over `share` of its surface.
pub(crate) fn light_up(e: &mut Entry, share: f32) {
    let Some(f) = e.fuel else { return };
    let b = f.burns();
    if !e.burning() {
        e.burned = 0.0;
    }
    e.lit = share.clamp(0.01, 1.0);
    e.since = (e.lit * e.full_heat().max(1.0) / b.grow).sqrt();
    e.temp = e.temp.max(b.ignite);
    e.out = false;
}

/// Whether burning `s` passes heat to `t` yet: after `SPREAD_AFTER` of burning, at once from petrol
/// or a barrel, to the living and to petrol, and within one vehicle.
pub(crate) fn spreads(s: &Entry, t: &Entry) -> bool {
    if s.burned >= SPREAD_AFTER {
        return true;
    }
    match (s.key, t.key) {
        (Key::Pool(_) | Key::Barrel(_), _) => true,
        (_, Key::Pool(_) | Key::Flesh(_) | Key::Spider(_) | Key::Player(_)) => true,
        (Key::Veh(a, _), Key::Veh(b, _)) => a == b,
        _ => false,
    }
}

/// Gone cold and never alight: nothing to keep.
fn cold(e: &Entry) -> bool {
    !e.burning()
        && !e.out
        && e.temp < AMBIENT + 5.0
        && e.q <= 0.0
        && e.dose < 1.0
        && e.mass >= e.mass0 * 0.999
        && e.sent == (0, 0)
        && !matches!(e.key, Key::Barrel(_) | Key::Pool(_))
        && !(matches!(e.key, Key::Veh(_, VehPart::Tank)) && e.spilled)
}

/// A box of the town's, by its corners to the millimetre.
fn static_key(b: &[f32; 6]) -> [i32; 6] {
    b.map(|x| (x * 1000.0).round() as i32)
}
