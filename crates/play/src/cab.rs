//! The cybercabs (D-148; the owner, 2026-11-10: "and self driving tesla cybercabs that can take you
//! places on command (menu) (no steering wheel)"). Their body is `vehicles/cab.toml`; their driver
//! is `autodrive.rs`'s, on the whole town's roads (`Roads::whole`).
//!
//! - **At a rank** each waits, parked at the kerb over its rank's pad, which fills its battery. E
//!   gets you in (a second rider takes the other seat); the screen in the middle of its dash, where
//!   a wheel would be, lists the places it goes, and a number picks one (`PLACES`): it drives you
//!   there by road and stops at the kerb. A pick on the way plans again from where it is; X has it
//!   pull over at the kerb ahead. Nobody can steer it: it has no wheel and no pedals.
//! - **E gets you out**: stopped, at once; moving, it pulls over and lets you out once stopped.
//! - **Empty**, it drives back to its rank. **Wrecked**, or stuck `STUCK` s with nobody in it, a
//!   fresh one stands at its rank `AGAIN` s on with nobody near (the wreck goes, as the trash trucks'
//!   do, D-143); erased, it comes back to its rank as every erased vehicle comes home.
//! - **How many**: the world's `cabs` (0 to 4; 2), live, at the ranks in turn (`RANKS`: the
//!   fountain's, downtown's, then each one's second place). A test's game makes none unless it sets
//!   `cabs.on` before its first step.
//! - **The screen** is rows of text a page draws on it (`screen::ink`'s colours), sent to every page
//!   when they change (a `cabscreen` event, and every cab's in the welcome): anyone near sees where
//!   it is going.
//! - **Nobody in the town** (D-168's additions; the owner, 2026-11-14: "maybe the cabs should sleep
//!   to the side until it senses players in the city needing a ride"): a cab nobody has hired pulls
//!   over at the kerb ahead, out of its lane (`Job::Park`), and sleeps there (`Job::Doze`); one at its
//!   rank or resting at a kerb sleeps where it is. A player in the town on foot, not offered a ride
//!   since they came into it, wakes the dozing cab nearest them, which comes to the kerb beside them
//!   as a hailed one does (`cab_summoned`); the others doze on until someone is offered one or hails
//!   them. A cab woken so and turned down goes about as before (cruising for a fare).

use super::*;
use crate::autodrive::{Command, Driver, Goal, Roads};
use crate::screen::{Row, ink};

/// The model's name, as its file and the game call it.
pub(crate) const MODEL: &str = "cab";
/// Its paint: a pale champagne, the real one's, in D-144's look.
pub(crate) const PAINT: &str = "#cdbb8e";
/// Its speeds (m/s): on the streets, the most on the highway (its roads' own), and into a corner of
/// more than 35 and 12 degrees; how far right of a street's middle it keeps (m: 3, clear of the cars
/// parked at a kerb, whose middles stand 5.6 m out).
pub(crate) const CRUISE: f32 = 40.0 / 3.6;
pub(crate) const TOP: f32 = 80.0 / 3.6;
pub(crate) const HIGHWAY: f32 = 80.0 / 3.6;
pub(crate) const CORNER: [(f32, f32); 2] = [(35.0, 5.0), (12.0, 8.0)];
pub(crate) const KEEP_RIGHT: f32 = 3.0;
/// A wrecked or stuck one is replaced at its rank this long after (s); stuck means this long (s)
/// with nobody in it; with riders, it plans again after `REPLAN` s stuck.
pub(crate) const AGAIN: f32 = 60.0;
pub(crate) const STUCK: f32 = 30.0;
const REPLAN: f32 = 12.0;
/// Its riders gone this long (s), it goes back to cruising.
const EMPTY_FOR: f32 = 3.0;
/// Hailing (D-148's third addition; the owner, 2026-11-12: "you should be able to stand on a
/// sidewalk or road and look in the direction of a cyber cab to hail it, they otherwise drive
/// around or pull over and keep themselves busy"): a player on foot on a street (its road or its
/// sidewalks) looking within `HAIL_CONE` degrees of a cab's middle, `HAIL_FAR` m off at most, with
/// nothing standing between, for `HAIL_HOLD` s, looked for every `HAIL_EVERY` ticks.
pub(crate) const HAIL_CONE: f32 = 15.0;
pub(crate) const HAIL_FAR: f32 = 60.0;
pub(crate) const HAIL_HOLD: f32 = 1.0;
const HAIL_EVERY: u64 = 3;
/// Hailed, it gives up getting to them after this long (s); stopped beside them, it waits this
/// long (s) for them to get in, or until they have walked this far (m) away.
const FETCH_MOST: f32 = 150.0;
const GREET_WAIT: f32 = 40.0;
const GREET_AWAY: f32 = 30.0;
/// A dozing cab sent to a player this near them (m) offers the ride where it stands (D-168's
/// additions): the kerb beside them would have it go round the block to come at it the right way
/// (one 18 m off, 4 m from that kerb, took 37.5 s to get there).
pub(crate) const GREET_HERE: f32 = 25.0;
/// Not hired: at its rank this long first (s, from and to); at a kerb it pulled over at, this long.
const RANK_WAIT: [f32; 2] = [5.0, 25.0];
const REST: [f32; 2] = [15.0, 60.0];
/// A kerb it cruises to is this far from a junction's middle at least (m), on a street this long.
const CRUISE_SHORT: f32 = 16.0;
/// Stopped this long (s) nearer what stays in its way than `BACK_NEAR` (m), it backs `BACK_BY` m
/// before it goes on.
const BACK_OFF: f32 = 4.0;
const BACK_NEAR: f32 = 2.0;
const BACK_BY: f32 = 6.0;
/// Pulling over: a kerb this far on (m), and no nearer a junction's middle than this (m).
const OVER_AHEAD: f32 = 25.0;
const OVER_SHORT: f32 = 14.0;
/// Pulling over, stopped this long (s) behind what is in its way, it has pulled over there.
const OVER_WAIT: f32 = 3.0;
/// It counts as stopped, to let a rider out, under this (m/s).
const STOPPED: f32 = 0.6;
/// Resting at its rank or at a kerb, held and empty, under this (m/s) its bodies may sleep in Jolt
/// (D-166's second round: awake, its 37 bodies were stepped every tick for nothing).
const SLEEP_UNDER: f32 = 0.05;
/// The screen's cells, and how often its rows are made again (ticks).
pub(crate) const COLS: usize = 36;
pub(crate) const LINES: usize = 14;
const LOOK_EVERY: u64 = 15;

/// A place a cab goes to: its key on the screen, its name, the kerb it stops at (its middle there)
/// and the way along the street it comes (so that kerb is on its right).
pub(crate) struct Place {
    pub(crate) key: &'static str,
    pub(crate) name: &'static str,
    pub(crate) at: [f32; 3],
    pub(crate) way: [f32; 3],
}

/// The places (the streets' middles at x and z −123, −41, 41 and 123; the road's kerb 8 m out, the
/// sidewalks beyond it, the cab's middle 6.7): the hospital's back doors on the east street; the fountain where players start, on
/// the street you start in; the dealership's kerb across that street, 20 m past its door
/// (the factory's deliveries turn in at the door, D-149); the race track's pits, by
/// the gate to them under the bridge on the north-east street; the factory's west wall on the same
/// street; the works yard and the trash depot on the west side of the first street's run south; the
/// corner building downtown on the main street, past the cars parked at its kerb; the court house's plot beside it (x −110 to −54,
/// z −28 to −2), on the street south of it: its limo stands at its front kerb (D-155); the junk yard's plot on the street east out of town (x 170 to 230, z 136 to 236).
pub(crate) const PLACES: [Place; 10] = [
    Place {
        key: "1",
        name: "THE HOSPITAL",
        at: [34.3, 0.0, 166.0],
        way: [0.0, 0.0, 1.0],
    },
    Place {
        key: "2",
        name: "THE FOUNTAIN",
        at: [-34.3, 0.0, 166.0],
        way: [0.0, 0.0, -1.0],
    },
    Place {
        key: "3",
        name: "THE DEALERSHIP",
        at: [-47.7, 0.0, 172.0],
        way: [0.0, 0.0, 1.0],
    },
    Place {
        key: "4",
        name: "THE RACE TRACK PITS",
        at: [34.3, 0.0, 245.0],
        way: [0.0, 0.0, 1.0],
    },
    Place {
        key: "5",
        name: "THE FACTORY",
        at: [47.7, 0.0, 225.0],
        way: [0.0, 0.0, -1.0],
    },
    Place {
        key: "6",
        name: "THE WORKS YARD",
        at: [-129.7, 0.0, -230.0],
        way: [0.0, 0.0, 1.0],
    },
    Place {
        key: "7",
        name: "THE TRASH DEPOT",
        at: [-129.7, 0.0, -190.0],
        way: [0.0, 0.0, 1.0],
    },
    Place {
        key: "8",
        name: "DOWNTOWN",
        at: [24.0, 0.0, -34.3],
        way: [1.0, 0.0, 0.0],
    },
    Place {
        key: "9",
        name: "THE COURT HOUSE",
        at: [-72.0, 0.0, -34.3],
        way: [1.0, 0.0, 0.0],
    },
    Place {
        key: "0",
        name: "THE JUNK YARD",
        at: [200.0, 0.0, 129.7],
        way: [1.0, 0.0, 0.0],
    },
];

/// The ranks' places, each a kerb stop as a place's (its middle, the way it faces): the fountain's
/// (on the street you start in, north of the hospital's car park, facing south), downtown's (on the
/// east main street between the town's middle streets, facing north), then each one's second place
/// behind its first.
pub(crate) const RANKS: [([f32; 3], [f32; 3]); 4] = [
    ([-34.3, 0.0, 187.0], [0.0, 0.0, -1.0]),
    ([34.3, 0.0, -10.0], [0.0, 0.0, 1.0]),
    ([-34.3, 0.0, 194.0], [0.0, 0.0, -1.0]),
    ([34.3, 0.0, -17.0], [0.0, 0.0, 1.0]),
];

/// The ranks as they stand (D-180's stage 4): downtown's two set down with the middle block, on the
/// kerb of the street east of it, where its site has moved it.
pub(crate) fn ranks(c: &city::City) -> [([f32; 3], [f32; 3]); 4] {
    let mut r = RANKS;
    for k in [1, 3] {
        let site = c.sites.middle;
        r[k] = (site.at(r[k].0), site.way(Vec3::from(r[k].1)).into());
    }
    // (the fountain's two with the hospital's block, D-180's stage 4b addition)
    for k in [0, 2] {
        let site = c.sites.hospital;
        r[k] = (site.at(r[k].0), site.way(Vec3::from(r[k].1)).into());
    }
    r
}

/// Place `i`'s kerb stop as it stands (D-180's stage 4): downtown's and the court house's set down
/// with the middle block and the court house's block where their sites (and the town's turn) took
/// them, the hospital's and the fountain's with the hospital's block; the rest beyond the town,
/// where they always stood.
pub(crate) fn place_at(c: &city::City, i: usize) -> ([f32; 3], [f32; 3]) {
    let p = &PLACES[i];
    let site = match p.key {
        "1" | "2" => c.sites.hospital,
        "8" => c.sites.middle,
        "9" => c.sites.court,
        _ => return (p.at, p.way),
    };
    (site.at(p.at), site.way(Vec3::from(p.way)).into())
}

/// A rider's pick from a cab's screen, as the page sends it (`{"cab": "3"}`, or `"stop"`).
#[derive(Deserialize)]
pub(crate) struct Pick {
    pub(crate) cab: String,
}

/// What a cab is doing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Job {
    /// Parked at its rank, where it was made, until the tick: then off to cruise.
    Rank(u64),
    /// Cruising the town to a kerb it picked, for a fare (D-148's third addition).
    Cruise,
    /// Pulled over at a kerb a while, until the tick.
    Rest(u64),
    /// Hailed by player `id` at the tick: on its way to the kerb beside them.
    Fetch(u32, u64),
    /// Stopped beside player `id`, who hailed it, since the tick: waiting for them to get in.
    Greet(u32, u64),
    /// Taking its riders to place `i`.
    Ride(usize),
    /// Pulling over at the kerb ahead.
    Over,
    /// Stopped where it was taken (place `i`, or none: pulled over), its riders in it.
    Wait(Option<usize>),
    /// Driving to its driver's goal as told (a scene's, a test's).
    #[cfg_attr(not(test), allow(dead_code))]
    Told,
    /// Nobody in the town: pulling over at the kerb ahead to doze there (D-168's additions).
    Park,
    /// Nobody in the town when it stopped: asleep at a kerb until a player in the town is offered
    /// it, or someone hails it.
    Doze,
}

pub(crate) struct Cab {
    /// Its rank (an index into `RANKS`) and its vehicle's slot (none until made).
    pub(crate) rank: usize,
    pub(crate) slot: Option<usize>,
    pub(crate) driver: Driver,
    pub(crate) job: Job,
    /// The tick it was first found wrecked or stuck; since when it has been empty.
    pub(crate) bad: Option<u64>,
    empty_since: Option<u64>,
    /// Riders who asked to be let out once it stops (their ids).
    pub(crate) out: Vec<u32>,
    /// Its screen's rows as last sent.
    pub(crate) rows: Vec<Row>,
    /// Its screen's welcome as a rider gets in (D-178), and as last sent; the riders it has
    /// welcomed while they ride.
    pub(crate) play: Option<crate::screen::Play>,
    play_sent: Option<crate::screen::Play>,
    welcomed: Vec<u32>,
    /// Rides finished and fresh ones made at its rank.
    pub(crate) rides: u32,
    pub(crate) fresh: u32,
}

/// What the cabs keep.
#[derive(Default)]
pub(crate) struct Cabs {
    /// Whether the game makes them at all: a server does; a test's game only if it sets this.
    pub(crate) on: bool,
    pub(crate) cabs: Vec<Cab>,
    pub(crate) roads: Roads,
    /// Who is looking at which cab, since when (a player's id, the cab, the tick): held for
    /// `HAIL_HOLD` s, a hail.
    pub(crate) looks: Vec<(u32, usize, u64)>,
    /// Hails and pick-ups (the tick hailed, when stopped beside them), for the measure.
    pub(crate) hails: Vec<(u64, Option<u64>)>,
    /// For a measure: resting cabs kept awake, as before D-166's second round.
    #[cfg(test)]
    pub(crate) no_sleep: bool,
    /// The players offered a ride since they came into the town (their ids, D-168's additions):
    /// each is offered once until they leave it.
    pub(crate) offered: Vec<u32>,
    /// Dozing cabs sent for (the tick, the cab, the player's id), for the measure.
    pub(crate) summons: Vec<(u64, usize, u32)>,
    /// For a comparison: no cab dozes, as before D-168's additions.
    #[cfg(test)]
    pub(crate) no_doze: bool,
}

/// A number from 0 to 1 for cab `n` at `tick` (`salt` for each thing it picks): the same each run.
pub(crate) fn roll(tick: u64, n: u64, salt: u64) -> f32 {
    let mut x = tick
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(n.wrapping_mul(0xBF58_476D_1CE4_E5B9))
        .wrapping_add(salt.wrapping_mul(0x94D0_49BB_1331_11EB));
    x ^= x >> 30;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    (x >> 40) as f32 / (1u64 << 24) as f32
}

/// A time from `range` (s, from and to) by `k` (0 to 1), in ticks.
fn secs(k: f32, range: [f32; 2]) -> u64 {
    ((range[0] + k * (range[1] - range[0])) / DT) as u64
}

/// A rank's or a place's kerb stop as a driver's goal.
pub(crate) fn stop(at: [f32; 3], way: [f32; 3]) -> Goal {
    // (a kerb stop the road driver backs into between parked cars, else drives into as before,
    // D-201's phase 3)
    Goal::Park {
        at: Vec3::from(at),
        way: Vec3::from(way),
    }
}

/// The place picked by key `key` ("1" to "9", "0").
pub(crate) fn place_of(key: &str) -> Option<usize> {
    PLACES.iter().position(|p| p.key == key)
}

/// What a part of the cab is drawn in beyond its file's colour: the bumpers, the grille and the
/// its bumpers a dark charcoal (D-144's look).
pub(crate) fn colour(model: &str, part: &str) -> Option<Value> {
    if model != MODEL {
        return None;
    }
    match part {
        "front_bumper" | "rear_bumper" => Some(json!({"hex": "#26282e"})),
        _ => None,
    }
}

/// Whether a steel panel of the cab is drawn as smoked glass: its canopy.
pub(crate) fn canopy(model: &str, part: &str) -> bool {
    model == MODEL && part == "roof"
}

/// Whether a glass panel of the cab is smoked: every pane but the windscreen.
pub(crate) fn smoked(model: &str, part: &str) -> bool {
    model == MODEL && part != "windscreen"
}

/// What `part` of the cab (its middle `centre` against the chassis's) is drawn with beyond its box:
/// lamp bars the width of the car across its nose and its tail, wrapped round onto its wings and
/// quarters; its wheels under dark aero covers; its share of the one-piece shell, in
/// place of the box it hides (`cabshell`), with a glowing cyan line along each side's crease.
pub(crate) fn dress(model: &str, part: &str, centre: Vec3, veh: usize) -> Option<Vec<Vis>> {
    if model != MODEL {
        return None;
    }
    let lamp = |kind: &str| json!({"lamp": kind, "veh": veh});
    let boxed = |at: [f32; 3], size: [f32; 3], colour: Value| Vis {
        kind: "box",
        dims: [size[0] / 2.0, size[1] / 2.0, size[2] / 2.0],
        at: Vec3::from(at) - centre,
        rot: Quat::IDENTITY,
        colour,
    };
    let own = |at: [f32; 3], size: [f32; 3], colour: Value| Vis {
        kind: "box",
        dims: [size[0] / 2.0, size[1] / 2.0, size[2] / 2.0],
        at: Vec3::from(at),
        rot: Quat::IDENTITY,
        colour,
    };
    let black = || json!({"p": 6});
    let mut v = Vec::new();
    match part {
        // the wheels under dark charcoal aero covers, a black cap at the middle, the tyre round them
        // (in the car's paint they read as cream wheels against the gold shell)
        "wheel" => {
            let (w, r) = (0.23, 0.34);
            for s in [1.0f32, -1.0] {
                for (out, radius, thick, colour) in [
                    (0.003, 0.6 * r, 0.006, json!({"hex": "#2c2e33"})),
                    (0.008, 0.14 * r, 0.012, black()),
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
        // the nose's lamp bar wrapped round onto the wings
        "headlight_l" | "headlight_r" => {
            let s = if part == "headlight_l" { 1.0 } else { -1.0 };
            v.push(boxed(
                [s * 0.882, 0.13, 1.96],
                [0.012, 0.04, 0.24],
                lamp("head"),
            ));
        }
        // the tail's lamp bar wrapped round onto the quarters
        "tail" => {
            for x in [0.882f32, -0.882] {
                v.push(boxed([x, 0.27, -1.95], [0.012, 0.08, 0.24], lamp("tail")));
            }
            v.push(boxed([0.0, 0.27, -2.092], [1.5, 0.05, 0.006], lamp("tail")));
        }
        // the screen's bezel: a thin frame round its glass (its picture is the page's)
        "screen" => {
            v.push(own([0.0, 0.0, 0.016], [0.5, 0.012, 0.004], black()));
        }
        _ => {}
    }
    // (its share of the one-piece shell, D-148's second addition)
    if let Some(shell) = crate::cabshell::dress(part) {
        v.extend(shell);
    }
    Some(v)
}

impl Game {
    /// The cabs' world setting: how many (D-148), none in a test's game that did not ask.
    pub(crate) fn cabs_wanted(&self) -> usize {
        if !self.cabs.on {
            return 0;
        }
        (self.settings.n(settings::K::Cabs) as usize).min(RANKS.len())
    }

    /// The ranks' paint and the cabs the setting asks for, at the first step after everything
    /// else: every body made before is made as it was.
    pub(crate) fn make_cabs(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if !self.cabs.on || std::env::var_os("PLAY_NO_CABS").is_some() {
            return Ok(());
        }
        self.cabs.roads = Roads::whole(&self.city, HIGHWAY);
        self.make_ranks();
        for (n, _) in RANKS.iter().enumerate() {
            let mut driver =
                Driver::whole(Goal::Halt, CRUISE, TOP, KEEP_RIGHT, CORNER, 11 + n as u32);
            driver.kerb_in = 1.3;
            // (the dead lying in the road it drives over, as it drives through the living, D-148's
            // addition)
            driver.through_dead = true;
            // (its rear axle 1.4 m behind its middle, stopping 0.3 m short of its line's end)
            driver.stop_short = 1.1;
            // (the planner: backing into a gap at the kerb, turning round, D-201's phase 3)
            // (`PLAY_CAB_PLANS=0`: as before, for a comparison)
            driver.plans = std::env::var("PLAY_CAB_PLANS").map_or(true, |v| v != "0");
            self.cabs.cabs.push(Cab {
                rank: n,
                slot: None,
                driver,
                job: Job::Rank(0),
                bad: None,
                empty_since: None,
                out: Vec::new(),
                rows: Vec::new(),
                play: None,
                play_sent: None,
                welcomed: Vec::new(),
                rides: 0,
                fresh: 0,
            });
        }
        for n in 0..self.cabs_wanted() {
            self.make_cab(n)?;
        }
        Ok(())
    }

    /// The ranks' paint, drawn and never a body (as the trash trucks' depot): a yellow box at the
    /// kerb round each place, and the pad that fills a cab's battery, a dark square with a cyan
    /// ring.
    fn make_ranks(&mut self) {
        for (at, way) in ranks(&self.city) {
            let at = Vec3::from(at);
            let floor = self.floor_at(at.x, at.z, 2.0);
            let flat = |x: f32, z: f32, hx: f32, hz: f32, y: f32, colour: Value| Vis {
                kind: "box",
                dims: [hx, 0.01, hz],
                at: Vec3::new(x, y, z),
                rot: Quat::IDENTITY,
                colour,
            };
            let yellow = json!({"hex": "#d6b02a"});
            let along_z = way[2].abs() > 0.5;
            // (in the rank's own frame turned so its length is along z)
            let mut parts = Vec::new();
            for s in [-1.0f32, 1.0] {
                parts.push(flat(s * 1.15, 0.0, 0.06, 3.2, 0.03, yellow.clone()));
                parts.push(flat(0.0, s * 3.2, 1.15, 0.06, 0.03, yellow.clone()));
            }
            parts.push(flat(0.0, 0.0, 0.7, 1.0, 0.025, json!({"hex": "#1c1e22"})));
            for s in [-1.0f32, 1.0] {
                parts.push(flat(
                    s * 0.62,
                    0.0,
                    0.04,
                    0.92,
                    0.035,
                    json!({"glow": "#19d3e0"}),
                ));
                parts.push(flat(
                    0.0,
                    s * 0.92,
                    0.62,
                    0.04,
                    0.035,
                    json!({"glow": "#19d3e0"}),
                ));
            }
            let rot = if along_z {
                Quat::IDENTITY
            } else {
                Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)
            };
            let id = self.add_obj(None, None, parts);
            self.objs[id].fixed = Some((at.with_y(floor), rot));
            self.objs[id].mat = "concrete";
        }
    }

    /// A rank's place as a home a vehicle is made at.
    fn rank_home(&self, n: usize) -> city::Home {
        let (at, way) = ranks(&self.city)[n];
        city::Home {
            model: MODEL,
            name: "cybercab",
            kind: city::HomeKind::Showroom,
            at,
            heading: way[0].atan2(way[2]).to_degrees(),
            late: true,
        }
    }

    /// Cab `n` made at its rank (in its slot if it had one), running, parked; its rank watched for
    /// an erased one.
    pub(crate) fn make_cab(&mut self, n: usize) -> Result<(), Box<dyn std::error::Error>> {
        let rank = self.cabs.cabs[n].rank;
        let h = self.rank_home(rank);
        let slot = self.cabs.cabs[n].slot.unwrap_or(self.vehs.len());
        if slot < self.vehs.len() && self.standing(slot) {
            self.despawn_vehicle(slot);
        }
        let slot = self.lot_vehicle(&h.bay(), slot)?;
        let at = Vec3::from(h.at);
        let floor = self.floor_at(at.x, at.z, at.y + 1.5);
        if self.homes.len() <= slot {
            self.homes.resize(slot + 1, None);
        }
        self.homes[slot] = Some((at.with_y(floor), h.heading));
        self.cab_ready(n, slot);
        println!(
            "play: a cybercab at its rank at ({:.0}, {:.0}), slot {slot}",
            at.x, at.z
        );
        Ok(())
    }

    /// Cab `n` set down at `at` facing `heading` (degrees), running, its driver holding (for a scene
    /// or a test): its slot.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn place_cab(
        &mut self,
        n: usize,
        at: Vec3,
        heading: f32,
    ) -> Result<usize, Box<dyn std::error::Error>> {
        let slot = self.cabs.cabs[n].slot.unwrap_or(self.vehs.len());
        if slot < self.vehs.len() && self.standing(slot) {
            self.despawn_vehicle(slot);
        }
        let mut file =
            vehicle::load(&self.root.join(vehicle::model_path(MODEL))).map_err(|e| e.join("; "))?;
        tune(&mut file);
        let floor = self.floor_at(at.x, at.z, at.y + 3.0);
        let slot = self.spawn_vehicle(
            MODEL,
            file,
            slot as u32 + 1,
            at.with_y(floor),
            heading,
            false,
            crate::fastcars::paint_of(MODEL),
        )?;
        self.cab_ready(n, slot);
        Ok(slot)
    }

    /// Cab `n` in `slot`: running, in drive, driving itself whoever sits in it, holding where it is.
    fn cab_ready(&mut self, n: usize, slot: usize) {
        let v = &mut self.vehs[slot];
        v.ign.run = ignition::Run::On;
        v.ign.parked = false;
        self.set_gear(slot, 1);
        self.allow_self_drive(slot, true);
        let until = self.tick + secs(roll(self.tick, n as u64, 1), RANK_WAIT);
        let c = &mut self.cabs.cabs[n];
        c.slot = Some(slot);
        c.job = Job::Rank(until);
        c.bad = None;
        c.empty_since = None;
        c.out.clear();
        c.driver.set(Goal::Halt);
        c.driver.replan();
    }

    /// The players in cab `slot`: in its seat, and riding beside them.
    pub(crate) fn cab_riders(&self, slot: usize) -> Vec<u32> {
        let mut out: Vec<u32> = self
            .players
            .iter()
            .filter(|p| p.mode == Mode::Drive { veh: slot })
            .map(|p| p.id)
            .collect();
        out.extend(
            self.riders
                .iter()
                .filter(|r| r.car == seats::Car::Jolt(slot))
                .map(|r| r.id),
        );
        out
    }

    /// The cab player `k` is in, by its index in `cabs`.
    fn cab_of(&self, k: usize) -> Option<usize> {
        let slot = match self.players.get(k)?.mode {
            Mode::Drive { veh } => veh,
            Mode::Ride {
                car: seats::Car::Jolt(s),
            } => s,
            _ => return None,
        };
        self.cabs.cabs.iter().position(|c| c.slot == Some(slot))
    }

    /// A rider's pick from the screen (`Pick`: a place's key, or "stop"): there by road,
    /// or pulled over at the kerb ahead.
    pub(crate) fn cab_pick(&mut self, k: usize, place: &str) {
        let Some(n) = self.cab_of(k) else {
            return;
        };
        let id = self.players[k].id;
        if place == "stop" {
            self.cab_pull_over(n);
            println!("play: player {id} asked a cybercab to pull over");
            return;
        }
        let Some(i) = place_of(place) else {
            return;
        };
        let (at, way) = place_at(&self.city, i);
        let c = &mut self.cabs.cabs[n];
        c.job = Job::Ride(i);
        c.driver.set(stop(at, way));
        c.driver.replan();
        c.bad = None;
        println!(
            "play: player {id} took a cybercab to {}",
            PLACES[i].name.to_lowercase()
        );
        if let Some(slot) = c.slot {
            let at = self.body_at(self.vehs[slot].built.chassis);
            self.event("cabpick", at, json!({"veh": slot, "place": place}));
            self.cab_demo(slot);
        }
    }

    /// Cab `n` pulled over at the kerb ahead: along its street 20 m on and over to its kerb, or,
    /// off the roads, where it is.
    fn cab_pull_over(&mut self, n: usize) {
        let Some(slot) = self.cabs.cabs[n].slot else {
            return;
        };
        let Some((pos, rot)) = pose(&self.world, self.vehs[slot].built.chassis) else {
            return;
        };
        let f = (rot * Vec3::Z).with_y(0.0).normalize_or_zero();
        let roads = &self.cabs.roads;
        let c = &mut self.cabs.cabs[n];
        c.job = Job::Over;
        // (a kerb stop 25 m on along its street, short of the junction at its end; past it, 25 m
        // along the street straight on; none long enough, it stops where it is)
        let goal = roads.on_road(pos).and_then(|(e, along, _)| {
            let [a, b] = roads.edges[e];
            let (mut a, mut b, mut along) = (a, b, along);
            let mut u = (roads.nodes[b] - roads.nodes[a])
                .with_y(0.0)
                .normalize_or_zero();
            if u.dot(f) < 0.0 {
                u = -u;
                std::mem::swap(&mut a, &mut b);
                along = roads.nodes[a]
                    .with_y(0.0)
                    .distance(roads.nodes[b].with_y(0.0))
                    - along;
            }
            let len = roads.nodes[a]
                .with_y(0.0)
                .distance(roads.nodes[b].with_y(0.0));
            let kerb = |e: usize| roads.half[e] - c.driver.kerb_in;
            if along + OVER_AHEAD <= len - OVER_SHORT {
                let at =
                    roads.nodes[a] + u * (along + OVER_AHEAD) + autodrive::right_of(u) * kerb(e);
                // (X pulls over at the kerb ahead now: driven in, never backed into a gap)
                return Some(Goal::Stop { at, way: u });
            }
            // (the street straight on past the junction ahead)
            let next = roads
                .next_to(b)
                .into_iter()
                .filter(|&n| n != a)
                .map(|n| (n, (roads.nodes[n] - roads.nodes[b]).with_y(0.0)))
                .filter(|(_, d)| d.length() > OVER_AHEAD + OVER_SHORT)
                .max_by(|x, y| x.1.normalize().dot(u).total_cmp(&y.1.normalize().dot(u)))?;
            let u2 = next.1.normalize();
            let e2 = roads
                .edges
                .iter()
                .position(|x| *x == [b, next.0] || *x == [next.0, b])?;
            let at = roads.nodes[b] + u2 * OVER_AHEAD + autodrive::right_of(u2) * kerb(e2);
            Some(Goal::Stop { at, way: u2 })
        });
        let goal = goal.unwrap_or(Goal::Halt);
        c.driver.set(goal);
        c.driver.replan();
    }

    /// E from a cab's seat (`usable`): stopped, out at once; moving, it pulls over and lets them out
    /// once stopped (true: they wait).
    pub(crate) fn cab_let_out(&mut self, k: usize) -> bool {
        let Some(n) = self.cab_of(k) else {
            return false;
        };
        let Some(slot) = self.cabs.cabs[n].slot else {
            return false;
        };
        let speed = self
            .world
            .body(self.vehs[slot].built.chassis)
            .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
        if speed < STOPPED {
            return false;
        }
        let id = self.players[k].id;
        if !self.cabs.cabs[n].out.contains(&id) {
            self.cabs.cabs[n].out.push(id);
        }
        if !matches!(self.cabs.cabs[n].job, Job::Over | Job::Wait(_)) {
            self.cab_pull_over(n);
        }
        true
    }

    /// Each tick: the setting's cabs made or let go, each cab's job and its driver's inputs (with
    /// riders in it or not: it drives itself, `autodrive::AutoSeat::On`), its screen.
    pub(crate) fn cabs_tick(&mut self) {
        if !self.cabs.on || self.cabs.cabs.is_empty() {
            return;
        }
        if self.tick % 60 == 0 {
            self.cab_count();
        }
        // (nobody in the town: they doze at a kerb; someone come into it on foot: one comes)
        self.cab_town();
        for n in 0..self.cabs.cabs.len() {
            let Some(slot) = self.cabs.cabs[n].slot else {
                continue;
            };
            if !self.standing(slot) || self.vehs[slot].model != MODEL {
                self.cab_gone(n);
                continue;
            }
            // (taken over by a robot in termination, D-191: driven by `police.rs` meanwhile)
            if self.police.hijacked(slot) {
                continue;
            }
            if self.wrecked(slot) || self.vehs[slot].burning {
                self.cab_bad(n, slot);
                continue;
            }
            // (it drives itself whoever sits in it, and never stays switched off)
            self.allow_self_drive(slot, true);
            self.vehs[slot].ign.parked = false;
            self.cab_job(n, slot);
            self.cab_sleep(n, slot);
            if self.tick % LOOK_EVERY == (n as u64 * 4) % LOOK_EVERY {
                self.cab_screen(n, slot);
            }
        }
        if self.tick % HAIL_EVERY == 0 {
            self.cab_hails();
        }
    }

    /// Cab `n` asleep while it rests (D-166's second round; the owner: "either sleeping vehicles,
    /// or sleeping sections"): at its rank or pulled over at a kerb, nobody in it, held where it is
    /// and stopped, its bodies may sleep in Jolt as the lot's parked cars' do (`park_asleep`), and it
    /// is not driven each tick meanwhile (`ign.parked`: driving would wake it, `rouse` in
    /// `drive_with`), its brakes held as last set. Anything else (off to cruise, hailed, someone
    /// getting in, picked, backing off) and it is woken (`rouse`) and driven again. A touch, a shot
    /// or a shove wakes its bodies in Jolt as any sleeping body's.
    fn cab_sleep(&mut self, n: usize, slot: usize) {
        let c = &self.cabs.cabs[n];
        let idle = matches!(c.job, Job::Rank(_) | Job::Rest(_) | Job::Doze)
            && c.driver.goal == Goal::Halt
            && !c.driver.backing()
            && c.out.is_empty();
        #[cfg(test)]
        let idle = idle && !self.cabs.no_sleep;
        let still = idle
            && self.cab_riders(slot).is_empty()
            && self
                .world
                .body(self.vehs[slot].built.chassis)
                .is_ok_and(|b| Vec3::from(b.linear_velocity()).length() < SLEEP_UNDER);
        if still {
            if !self.vehs[slot].file.chassis.sleeps {
                self.park_asleep(slot);
            }
            self.vehs[slot].ign.parked = true;
        } else if self.vehs[slot].file.chassis.sleeps {
            self.vehs[slot].ign.parked = false;
            self.rouse(slot);
        }
    }

    /// The cabs and the town, each tick (D-168's additions; the module's note): nobody in it, every
    /// cab nobody has hired dozes at a kerb; a player in it on foot not yet offered a ride is sent
    /// the dozing cab nearest them.
    fn cab_town(&mut self) {
        #[cfg(test)]
        if self.cabs.no_doze {
            return;
        }
        let tick = self.tick;
        // (offered once until they leave the town; the dead keep theirs)
        let mut offered = std::mem::take(&mut self.cabs.offered);
        offered.retain(|id| {
            self.players
                .iter()
                .position(|p| p.id == *id)
                .is_some_and(|k| {
                    matches!(self.players[k].mode, Mode::Dead { .. })
                        || self.sleep.town.people.iter().any(|p| p.0 == k)
                })
        });
        let free = |g: &Game, n: usize| {
            let c = &g.cabs.cabs[n];
            c.bad.is_none()
                && c.out.is_empty()
                && c.slot
                    .is_some_and(|s| g.standing(s) && g.cab_riders(s).is_empty())
        };
        if !self.sleep.town.anyone {
            for n in 0..self.cabs.cabs.len() {
                if !free(self, n) {
                    continue;
                }
                match self.cabs.cabs[n].job {
                    Job::Rank(_) | Job::Rest(_) => {
                        let c = &mut self.cabs.cabs[n];
                        c.job = Job::Doze;
                        c.driver.set(Goal::Halt);
                    }
                    Job::Cruise => self.cab_park(n),
                    _ => {}
                }
            }
        }
        let walkers: Vec<(usize, Vec3)> = self
            .sleep
            .town
            .people
            .iter()
            .filter(|p| p.2)
            .map(|p| (p.0, p.1))
            .collect();
        for (k, feet) in walkers {
            let id = self.players[k].id;
            if offered.contains(&id) {
                continue;
            }
            offered.push(id);
            // (the nearest by road: how far it would drive to the kerb beside them, or straight
            // there if it would greet them where it stands)
            let near = (0..self.cabs.cabs.len())
                .filter(|&n| {
                    free(self, n) && matches!(self.cabs.cabs[n].job, Job::Doze | Job::Park)
                })
                .filter_map(|n| {
                    let slot = self.cabs.cabs[n].slot?;
                    let (p, r) = pose(&self.world, self.vehs[slot].built.chassis)?;
                    let straight = (p - feet).with_y(0.0).length();
                    if straight < GREET_HERE {
                        return Some((n, straight));
                    }
                    let c = &self.cabs.cabs[n];
                    let goal = self.kerb_beside(feet, c.driver.kerb_in)?;
                    let f = (r * Vec3::Z).with_y(0.0).normalize_or_zero();
                    Some((n, c.driver.way_to(&self.cabs.roads, p, f, goal)))
                })
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((n, _)) = near {
                self.cab_summoned(n, k, feet);
                self.cabs.summons.push((tick, n, id));
            }
        }
        self.cabs.offered = offered;
    }

    /// Cab `n` pulling over at the kerb ahead to doze there (`Job::Park`).
    fn cab_park(&mut self, n: usize) {
        self.cab_pull_over(n);
        self.cabs.cabs[n].job = Job::Park;
    }

    /// Dozing cab `n` sent to player `k` standing at `feet`, come into the town on foot: it wakes,
    /// says so, and comes to the kerb beside them as a hailed one does, to offer them a ride; one
    /// within `GREET_HERE` m of them offers it where it stands.
    fn cab_summoned(&mut self, n: usize, k: usize, feet: Vec3) {
        let Some(slot) = self.cabs.cabs[n].slot else {
            return;
        };
        let at = self.body_at(self.vehs[slot].built.chassis);
        if (at - feet).with_y(0.0).length() < GREET_HERE {
            let id = self.players[k].id;
            let tick = self.tick;
            let c = &mut self.cabs.cabs[n];
            c.job = Job::Greet(id, tick);
            c.driver.set(Goal::Halt);
            self.cabs.hails.push((tick, Some(tick)));
            println!(
                "play: a dozing cybercab woke for player {id}, come into the town ({:.0} m off), and offers a ride where it stands",
                at.distance(feet)
            );
            self.event(
                "say",
                at + Vec3::Y * 1.2,
                json!({"text": "Hello! E to get in.", "robot": format!("cab{n}")}),
            );
            return;
        }
        let kerb_in = self.cabs.cabs[n].driver.kerb_in;
        let Some(goal) = self.kerb_beside(feet, kerb_in) else {
            return;
        };
        let id = self.players[k].id;
        let tick = self.tick;
        let c = &mut self.cabs.cabs[n];
        c.job = Job::Fetch(id, tick);
        c.driver.set(goal);
        c.driver.replan();
        self.cabs.hails.push((tick, None));
        let at = self.body_at(self.vehs[slot].built.chassis);
        println!(
            "play: a dozing cybercab woke for player {id}, come into the town ({:.0} m off)",
            at.distance(feet)
        );
        self.event(
            "say",
            at + Vec3::Y * 1.2,
            json!({"text": "On my way!", "robot": format!("cab{n}")}),
        );
    }

    /// Cab `n` off cruising: to a kerb it picks on the town's streets.
    pub(crate) fn cab_cruise(&mut self, n: usize) {
        let mut goal = self.cruise_goal(n);
        // (for pictures, `PLAY_CAB_DEMO=hail`: the first cab's first cruise down the street you
        // start in, past the sidewalk south of its rank)
        static HAIL_DEMO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if n == 0
            && std::env::var("PLAY_CAB_DEMO").is_ok_and(|v| v == "hail")
            && !HAIL_DEMO.swap(true, std::sync::atomic::Ordering::Relaxed)
        {
            goal = stop([-34.3, 0.0, 60.0], [0.0, 0.0, -1.0]);
        }
        if let Goal::Stop { at, .. } | Goal::Park { at, .. } = goal
            && std::env::var_os("CAB_TRACE").is_some()
        {
            println!("play: cab {n} off cruising to ({:.0}, {:.0})", at.x, at.z);
        }
        let c = &mut self.cabs.cabs[n];
        c.job = Job::Cruise;
        c.driver.set(goal);
        c.driver.replan();
    }

    /// A kerb somewhere on the town's streets for cab `n` to cruise to: a street picked at random
    /// (not the highway's), long enough, a place along it `CRUISE_SHORT` m from its ends at least,
    /// either way along it.
    fn cruise_goal(&self, n: usize) -> Goal {
        let roads = &self.cabs.roads;
        let kerb_in = self.cabs.cabs[n].driver.kerb_in;
        let streets: Vec<usize> = (0..roads.edges.len())
            .filter(|&e| {
                let [a, b] = roads.edges[e];
                roads.speed[e].is_none()
                    && roads.nodes[a].y.abs() < 0.5
                    && roads.nodes[b].y.abs() < 0.5
                    && roads.nodes[a]
                        .with_y(0.0)
                        .distance(roads.nodes[b].with_y(0.0))
                        > 2.0 * CRUISE_SHORT + 10.0
            })
            .collect();
        if streets.is_empty() {
            return Goal::Halt;
        }
        let pick = |salt: u64| roll(self.tick, n as u64, salt);
        let e = streets[((pick(3) * streets.len() as f32) as usize).min(streets.len() - 1)];
        let [mut a, mut b] = roads.edges[e];
        if pick(4) < 0.5 {
            std::mem::swap(&mut a, &mut b);
        }
        let (pa, pb) = (roads.nodes[a].with_y(0.0), roads.nodes[b].with_y(0.0));
        let u = (pb - pa).normalize_or_zero();
        let along = CRUISE_SHORT + pick(5) * (pa.distance(pb) - 2.0 * CRUISE_SHORT);
        Goal::Park {
            at: pa + u * along + autodrive::right_of(u) * (roads.half[e] - kerb_in),
            way: u,
        }
    }

    /// The kerb beside `p` (a player standing on a street, its road or its sidewalk) as a cab's
    /// stop: on the nearest street, on `p`'s side of it, its way along it so that side is on its
    /// right, kept `OVER_SHORT` m from the junctions at its ends.
    pub(crate) fn kerb_beside(&self, p: Vec3, kerb_in: f32) -> Option<Goal> {
        let roads = &self.cabs.roads;
        let p0 = p.with_y(0.0);
        let (e, _) = (0..roads.edges.len())
            .filter(|&e| roads.speed[e].is_none())
            .map(|e| {
                let [a, b] = roads.edges[e];
                let (pa, pb) = (roads.nodes[a].with_y(0.0), roads.nodes[b].with_y(0.0));
                let d = pb - pa;
                let t = ((p0 - pa).dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0);
                (e, (pa + d * t).distance(p0))
            })
            .min_by(|x, y| x.1.total_cmp(&y.1))?;
        let [mut a, mut b] = roads.edges[e];
        let (mut pa, mut pb) = (roads.nodes[a].with_y(0.0), roads.nodes[b].with_y(0.0));
        let mut u = (pb - pa).normalize_or_zero();
        if (p0 - pa).dot(autodrive::right_of(u)) < 0.0 {
            std::mem::swap(&mut a, &mut b);
            std::mem::swap(&mut pa, &mut pb);
            u = -u;
        }
        let len = pa.distance(pb);
        let along = if len > 2.0 * OVER_SHORT {
            (p0 - pa).dot(u).clamp(OVER_SHORT, len - OVER_SHORT)
        } else {
            len / 2.0
        };
        Some(Goal::Park {
            at: pa + u * along + autodrive::right_of(u) * (roads.half[e] - kerb_in),
            way: u,
        })
    }

    /// Whether `p` (a player's feet) is on a street: its road or its sidewalks.
    fn on_street(&self, p: Vec3) -> bool {
        let roads = &self.cabs.roads;
        let p0 = p.with_y(0.0);
        (0..roads.edges.len()).any(|e| {
            let [a, b] = roads.edges[e];
            let (pa, pb) = (roads.nodes[a], roads.nodes[b]);
            let d = (pb - pa).with_y(0.0);
            let t = ((p0 - pa.with_y(0.0)).dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0);
            let on = pa + (pb - pa) * t;
            on.with_y(0.0).distance(p0) < roads.half[e] + city::SIDEWALK + 0.5
                && (p.y - on.y).abs() < 2.5
        })
    }

    /// Players on foot on a street looking at a cab for hire (`HAIL_CONE`, `HAIL_FAR`, nothing
    /// standing between) for `HAIL_HOLD` s: hailed, it comes to the kerb beside them.
    fn cab_hails(&mut self) {
        let tick = self.tick;
        let free: Vec<(usize, Vec3)> = (0..self.cabs.cabs.len())
            .filter_map(|n| {
                let c = &self.cabs.cabs[n];
                let slot = c.slot?;
                (matches!(
                    c.job,
                    Job::Rank(_) | Job::Cruise | Job::Rest(_) | Job::Park | Job::Doze
                ) && c.bad.is_none()
                    && self.standing(slot)
                    && self.cab_riders(slot).is_empty())
                .then(|| (n, self.body_at(self.vehs[slot].built.chassis)))
            })
            .collect();
        let mut looks = std::mem::take(&mut self.cabs.looks);
        looks.retain(|l| self.players.iter().any(|p| p.id == l.0));
        for k in 0..self.players.len() {
            let id = self.players[k].id;
            let feet = self.players[k]
                .character
                .and_then(|c| self.world.character(c).ok())
                .map(|c| Vec3::from(c.position()));
            let seen = (self.players[k].mode == Mode::Walk)
                .then_some(feet)
                .flatten()
                .filter(|&f| self.on_street(f))
                .and_then(|_| self.look_of(k))
                .and_then(|(eye, dir)| {
                    free.iter()
                        .filter_map(|&(n, at)| {
                            let to = at + Vec3::Y * 0.4 - eye;
                            let d = to.length();
                            let cone = dir
                                .dot(to / d.max(1e-3))
                                .clamp(-1.0, 1.0)
                                .acos()
                                .to_degrees();
                            (d < HAIL_FAR
                                && cone < HAIL_CONE
                                && self.clear_between(eye, at + Vec3::Y * 0.4))
                            .then_some((n, cone))
                        })
                        .min_by(|a, b| a.1.total_cmp(&b.1))
                        .map(|(n, _)| n)
                });
            let was = looks.iter().position(|l| l.0 == id);
            match (seen, was) {
                (None, Some(i)) => {
                    looks.remove(i);
                }
                (Some(n), Some(i)) if looks[i].1 != n => looks[i] = (id, n, tick),
                (Some(n), None) => looks.push((id, n, tick)),
                _ => {}
            }
            if let Some(i) = looks.iter().position(|l| l.0 == id)
                && (tick - looks[i].2) as f32 * DT >= HAIL_HOLD
            {
                let n = looks.remove(i).1;
                if let Some(f) = feet {
                    self.cab_hailed(n, k, f);
                }
            }
        }
        self.cabs.looks = looks;
    }

    /// Whether nothing static stands between `a` and `b` (the town's walls, the ground).
    fn clear_between(&self, a: Vec3, b: Vec3) -> bool {
        let d = b - a;
        let ray =
            oxijolt::RayCast::new(RVec3::new(a.x, a.y, a.z), oxijolt::Vec3::new(d.x, d.y, d.z));
        let layers = [oxijolt::ObjectLayer::NON_MOVING];
        !self
            .world
            .cast_ray(&ray, &QueryFilter::new().object_layers(&layers))
            .ok()
            .flatten()
            .is_some_and(|h| h.fraction < 0.97)
    }

    /// Cab `n` hailed by player `k` standing at `feet`: it says so, and comes to the kerb beside them.
    fn cab_hailed(&mut self, n: usize, k: usize, feet: Vec3) {
        let Some(slot) = self.cabs.cabs[n].slot else {
            return;
        };
        let kerb_in = self.cabs.cabs[n].driver.kerb_in;
        let Some(goal) = self.kerb_beside(feet, kerb_in) else {
            return;
        };
        let id = self.players[k].id;
        let tick = self.tick;
        let c = &mut self.cabs.cabs[n];
        c.job = Job::Fetch(id, tick);
        c.driver.set(goal);
        c.driver.replan();
        self.cabs.hails.push((tick, None));
        let at = self.body_at(self.vehs[slot].built.chassis);
        println!(
            "play: player {id} hailed a cybercab ({:.0} m off)",
            at.distance(feet)
        );
        self.event("cabhail", at, json!({"veh": slot, "by": id}));
        self.event(
            "say",
            at + Vec3::Y * 1.2,
            json!({"text": "On my way!", "robot": format!("cab{n}")}),
        );
    }

    /// Cab `n`'s job this tick, and its driver's inputs.
    fn cab_job(&mut self, n: usize, slot: usize) {
        let tick = self.tick;
        let riders = self.cab_riders(slot);
        let speed = self
            .world
            .body(self.vehs[slot].built.chassis)
            .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
        let pos = self.body_at(self.vehs[slot].built.chassis);
        // riders who asked out, out once it stops
        if speed < STOPPED && !self.cabs.cabs[n].out.is_empty() {
            for id in std::mem::take(&mut self.cabs.cabs[n].out) {
                if let Some(k) = self.players.iter().position(|p| p.id == id)
                    && riders.contains(&id)
                {
                    match self.players[k].mode {
                        Mode::Drive { .. } => self.quit_vehicle(k),
                        Mode::Ride { .. } => self.leave_shotgun(k),
                        _ => {}
                    }
                }
            }
        }
        let riders = self.cab_riders(slot);
        if tick % 30 == 0 && std::env::var_os("CAB_TRACE").is_some() {
            let c = &self.cabs.cabs[n];
            let modes: Vec<String> = self
                .players
                .iter()
                .map(|p| format!("{}", mode_name(&p.mode)))
                .collect();
            println!(
                "play: cab {n} t={:.1} at ({:.1}, {:.1}) {speed:.1} m/s {:?} riders {riders:?} players {modes:?} goal {:?} left {:.0} stuck {:.1} blocked {:.1} passing {:?} ahead {:?}",
                tick as f32 * DT,
                pos.x,
                pos.z,
                c.job,
                c.driver.goal,
                c.driver.left,
                c.driver.stuck,
                c.driver.blocked(),
                c.driver.passing(),
                c.driver.ahead.map(|a| (a.what, a.dist, a.at, a.moving))
            );
        }
        // (a rider just in is welcomed on the screen before its places, D-178)
        let new = riders
            .iter()
            .find(|id| !self.cabs.cabs[n].welcomed.contains(id))
            .copied();
        if let Some(id) = new {
            let name = self
                .players
                .iter()
                .find(|p| p.id == id)
                .map_or(String::new(), |p| p.name.to_uppercase());
            self.cabs.cabs[n].play =
                Some(crate::screen::Play::new("welcome-cab", tick).with("name", name));
            self.cabs.cabs[n].welcomed.push(id);
            self.cab_screen(n, slot);
        }
        let c = &mut self.cabs.cabs[n];
        c.welcomed.retain(|id| riders.contains(id));
        c.out.retain(|id| riders.contains(id));
        if riders.is_empty() {
            c.empty_since.get_or_insert(tick);
        } else {
            c.empty_since = None;
        }
        let empty_long = c
            .empty_since
            .is_some_and(|t| (tick - t) as f32 * DT > EMPTY_FOR);
        // stopped right against what stays (it pulled in behind it passing another, or it moved
        // across its way): backed off a few metres first, then on its way again, round another way
        // if need be (`autodrive`'s `REROUTE`)
        if c.driver.blocked() > BACK_OFF
            && matches!(c.driver.goal, Goal::Stop { .. } | Goal::Park { .. })
            && c.driver
                .ahead
                .is_some_and(|a| a.dist < BACK_NEAR && a.what != crate::autodrive::What::Player)
        {
            let (p, r) = pose(&self.world, self.vehs[slot].built.chassis).unwrap_or_default();
            let f = (r * Vec3::Z).with_y(0.0).normalize_or_zero();
            let w = &self.vehs[slot].file.wheels;
            let rear = p + f * (-w.wheelbase / 2.0 + w.offset);
            self.cabs.cabs[n]
                .driver
                .back_off(vec![rear, rear - f * BACK_BY]);
        }
        // (backing, and blocked behind too: on from where it is)
        if self.cabs.cabs[n].driver.backing() && self.cabs.cabs[n].driver.blocked() > BACK_OFF {
            self.cabs.cabs[n].driver.stop_backing();
        }
        // not hired, it keeps itself busy: off from its rank, cruising to a kerb it picks, pulled
        // over there a while, and on again
        let hailer = |id: u32| self.players.iter().position(|p| p.id == id);
        let job = self.cabs.cabs[n].job;
        match job {
            Job::Rank(until) => {
                self.cabs.cabs[n].driver.set(Goal::Halt);
                // (for pictures, `PLAY_CAB_DEMO=hail`: the first cab waits until a player jumps)
                let held = n == 0
                    && std::env::var("PLAY_CAB_DEMO").is_ok_and(|v| v == "hail")
                    && self.players.iter().all(|p| p.input.jump == 0);
                if riders.is_empty() && tick >= until && !held {
                    self.cab_cruise(n);
                }
            }
            Job::Cruise => {
                let d = &self.cabs.cabs[n].driver;
                // (there, or held up close short of it behind what is in its way: pulled over)
                if d.arrived || d.goal == Goal::Halt || (d.blocked() > OVER_WAIT && d.left < 20.0) {
                    let until = tick + secs(roll(tick, n as u64, 2), REST);
                    let c = &mut self.cabs.cabs[n];
                    c.job = Job::Rest(until);
                    c.driver.set(Goal::Halt);
                }
            }
            Job::Rest(until) => {
                self.cabs.cabs[n].driver.set(Goal::Halt);
                if riders.is_empty() && tick >= until {
                    self.cab_cruise(n);
                }
            }
            Job::Fetch(id, hailed) => {
                let d = &self.cabs.cabs[n].driver;
                let there =
                    d.arrived || d.goal == Goal::Halt || (d.blocked() > OVER_WAIT && d.left < 15.0);
                let fetching = (tick - hailed) as f32 * DT;
                if !riders.is_empty() {
                    let c = &mut self.cabs.cabs[n];
                    c.job = Job::Wait(None);
                    c.driver.set(Goal::Halt);
                } else if hailer(id).is_none_or(|k| self.players[k].mode != Mode::Walk)
                    || fetching > FETCH_MOST
                {
                    self.cab_cruise(n);
                } else if there {
                    let c = &mut self.cabs.cabs[n];
                    c.job = Job::Greet(id, tick);
                    c.driver.set(Goal::Halt);
                    if let Some(h) = self.cabs.hails.iter_mut().find(|h| h.0 == hailed) {
                        h.1 = Some(tick);
                    }
                    println!(
                        "play: a cybercab pulled over for player {id} {:.1} s after they hailed it",
                        fetching
                    );
                    self.event(
                        "say",
                        pos + Vec3::Y * 1.2,
                        json!({"text": "Hello! E to get in.", "robot": format!("cab{n}")}),
                    );
                }
            }
            Job::Greet(id, since) => {
                self.cabs.cabs[n].driver.set(Goal::Halt);
                let away = hailer(id)
                    .and_then(|k| self.players[k].character)
                    .and_then(|c| self.world.character(c).ok())
                    .is_none_or(|c| {
                        (Vec3::from(c.position()) - pos).with_y(0.0).length() > GREET_AWAY
                    });
                if !riders.is_empty() {
                    self.cabs.cabs[n].job = Job::Wait(None);
                } else if away || (tick - since) as f32 * DT > GREET_WAIT {
                    self.cab_cruise(n);
                }
            }
            Job::Ride(i) => {
                let c = &mut self.cabs.cabs[n];
                if c.driver.arrived {
                    c.job = Job::Wait(Some(i));
                    c.rides += 1;
                    c.driver.set(Goal::Halt);
                    println!("play: a cybercab at {}", PLACES[i].name.to_lowercase());
                } else if empty_long {
                    self.cab_cruise(n);
                }
            }
            Job::Over => {
                // (there, or stopped short behind what is in its way: pulled over where it is)
                let c = &mut self.cabs.cabs[n];
                if c.driver.arrived || c.driver.goal == Goal::Halt || c.driver.blocked() > OVER_WAIT
                {
                    c.job = Job::Wait(None);
                    c.driver.set(Goal::Halt);
                } else if empty_long {
                    self.cab_cruise(n);
                }
            }
            Job::Wait(_) => {
                self.cabs.cabs[n].driver.set(Goal::Halt);
                if empty_long {
                    self.cab_cruise(n);
                }
            }
            Job::Told => {}
            Job::Park => {
                // (there, or stopped short behind what is in its way: dozing where it is)
                let c = &mut self.cabs.cabs[n];
                if c.driver.arrived || c.driver.goal == Goal::Halt || c.driver.blocked() > OVER_WAIT
                {
                    c.job = Job::Doze;
                    c.driver.set(Goal::Halt);
                }
            }
            Job::Doze => {
                self.cabs.cabs[n].driver.set(Goal::Halt);
            }
        }
        let c = &mut self.cabs.cabs[n];
        // (stuck with riders: planned again every so often)
        if !riders.is_empty() && c.driver.stuck > REPLAN {
            c.driver.stuck = 0.0;
            c.driver.replan();
        }
        let roads = std::mem::take(&mut self.cabs.roads);
        let mut d = std::mem::replace(
            &mut self.cabs.cabs[n].driver,
            Driver::new(Goal::Halt, 0.0, 0.0, 1),
        );
        let cmd: Command = self.auto_drive(slot, &mut d, &roads);
        self.cabs.cabs[n].driver = d;
        self.cabs.roads = roads;
        self.auto_command(slot, cmd);
        // its battery never runs down: it is driven by its own driver alone, and never needs
        // charging (the owner, 2026-11-12: "unlimited battery due to being completely ai
        // controlled")
        let b = &mut self.vehs[slot].battery;
        b.charge = 1.0;
        b.limp = false;
        if riders.is_empty() && self.cabs.cabs[n].driver.stuck > STUCK {
            self.cab_bad(n, slot);
        } else if self.cabs.cabs[n].job != Job::Told {
            self.cabs.cabs[n].bad = None;
        }
    }

    /// The setting's number of cabs: one made at its rank when wanted (its place clear), the last
    /// let go when not (nobody in it, nobody near it).
    fn cab_count(&mut self) {
        let want = self.cabs_wanted();
        for n in 0..self.cabs.cabs.len() {
            let out = self.cabs.cabs[n].slot.is_some_and(|s| self.standing(s));
            if n < want && !out && self.cabs.cabs[n].bad.is_none() {
                if self.rank_clear(n)
                    && let Err(e) = self.make_cab(n)
                {
                    eprintln!("play: a cybercab: {e}");
                }
            } else if n >= want
                && out
                && let Some(s) = self.cabs.cabs[n].slot
                && !self.occupied(s)
                && !self.player_near(s, comeback::NEAR)
            {
                self.despawn_vehicle(s);
                println!("play: a cybercab taken away (cabs {want})");
            }
        }
    }

    /// Whether cab `n`'s rank place is clear of vehicles and players.
    fn rank_clear(&self, n: usize) -> bool {
        let at = Vec3::from(ranks(&self.city)[self.cabs.cabs[n].rank].0);
        let cars = self.vehs.iter().enumerate().all(|(k, v)| {
            Some(k) == self.cabs.cabs[n].slot
                || pose(&self.world, v.built.chassis)
                    .is_none_or(|(p, _)| (p - at).with_y(0.0).length() > 4.5)
        });
        let people = self.players.iter().all(|p| {
            p.character
                .and_then(|c| self.world.character(c).ok())
                .is_none_or(|c| (Vec3::from(c.position()) - at).with_y(0.0).length() > 4.5)
        });
        cars && people
    }

    /// Whether a player is within `r` m of vehicle `slot`.
    fn player_near(&self, slot: usize, r: f32) -> bool {
        let at = self.body_at(self.vehs[slot].built.chassis);
        self.players.iter().any(|p| {
            p.character
                .and_then(|c| self.world.character(c).ok())
                .is_some_and(|c| Vec3::from(c.position()).distance(at) < r)
        })
    }

    /// Cab `n` wrecked or stuck: `AGAIN` s on, with nobody in it or near it, the wreck goes and a
    /// fresh one stands at its rank (its place clear).
    fn cab_bad(&mut self, n: usize, slot: usize) {
        let tick = self.tick;
        let since = *self.cabs.cabs[n].bad.get_or_insert(tick);
        if (tick - since) as f32 * DT < AGAIN
            || self.occupied(slot)
            || self.player_near(slot, comeback::NEAR)
            || !self.rank_clear(n)
        {
            return;
        }
        println!("play: a cybercab wrecked or stuck: a fresh one at its rank");
        self.cabs.cabs[n].fresh += 1;
        if let Err(e) = self.make_cab(n) {
            eprintln!("play: a fresh cybercab: {e}");
        }
    }

    /// Cab `n`'s vehicle gone (cleared as a wreck, D-130): a fresh one at its rank when its place
    /// is clear and the setting still wants it; erased, it comes back as every erased vehicle does.
    fn cab_gone(&mut self, n: usize) {
        let Some(slot) = self.cabs.cabs[n].slot else {
            return;
        };
        if self.gone.iter().any(|g| g.slot == slot) || n >= self.cabs_wanted() {
            return;
        }
        if self.rank_clear(n) {
            self.cabs.cabs[n].fresh += 1;
            if let Err(e) = self.make_cab(n) {
                eprintln!("play: a fresh cybercab: {e}");
            }
        }
    }

    /// Cab `n`'s screen's rows: where it is going, its speed, how far and how long, its battery,
    /// the places by their keys (the one picked lit), what it is doing, and the keys.
    pub(crate) fn cab_rows(&self, n: usize, slot: usize) -> Vec<Row> {
        let c = &self.cabs.cabs[n];
        let v = &self.vehs[slot];
        let speed = self
            .world
            .body(v.built.chassis)
            .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
        let picked = match c.job {
            Job::Ride(i) | Job::Wait(Some(i)) => Some(i),
            _ => None,
        };
        let pad = |l: &str, r: &str| {
            let room = COLS.saturating_sub(l.chars().count() + r.chars().count());
            crate::screen::fit(format!("{l}{}{r}", " ".repeat(room.max(1))), COLS)
        };
        let to = match c.job {
            Job::Ride(i) => format!("TO {}", PLACES[i].name),
            Job::Wait(Some(i)) => PLACES[i].name.to_string(),
            Job::Over | Job::Wait(None) => "PULLING OVER".into(),
            Job::Fetch(..) => "ON ITS WAY TO YOU".into(),
            Job::Rank(_)
            | Job::Cruise
            | Job::Rest(_)
            | Job::Greet(..)
            | Job::Told
            | Job::Park
            | Job::Doze => "WHERE TO?".into(),
        };
        let mut rows: Vec<Row> = vec![(ink::BRIGHT_CYAN, pad("CYBERCAB", &to))];
        let mph = (speed * 2.237).round() as i32;
        let trip = if matches!(c.job, Job::Ride(_)) && c.driver.left > 0.0 {
            let mins = (c.driver.left / (CRUISE * 0.75) / 60.0).ceil().max(1.0) as i32;
            format!("{:.1} KM  {} MIN", c.driver.left / 1000.0, mins)
        } else {
            String::new()
        };
        rows.push((
            ink::WHITE,
            pad(&format!("{mph} MPH  {trip}"), "SELF-DRIVING"),
        ));
        for (i, p) in PLACES.iter().enumerate() {
            let on = picked == Some(i);
            rows.push((
                if on { ink::YELLOW } else { ink::GREY },
                format!("{}{} {}", if on { ">" } else { " " }, p.key, p.name),
            ));
        }
        let state = match c.job {
            Job::Wait(_) => "STOPPED: E TO GET OUT",
            Job::Ride(_) if c.driver.ahead.is_some() && speed < 0.5 => "WAITING FOR THE WAY",
            Job::Ride(_) => "ON ITS WAY",
            Job::Over => "PULLING OVER",
            Job::Cruise => "FOR HIRE: LOOK AT IT TO HAIL",
            Job::Fetch(..) => "HAILED: COMING TO THE KERB",
            Job::Greet(..) => "HELLO! E TO GET IN",
            Job::Rank(_) | Job::Rest(_) | Job::Told | Job::Park | Job::Doze => {
                "PICK A PLACE: ITS NUMBER"
            }
        };
        rows.push((ink::BRIGHT_GREEN, state.to_string()));
        rows.push((ink::DARK, pad("X PULL OVER", "E GET OUT")));
        rows
    }

    /// Where cab `n` is taking its rider (x, z), while it is.
    pub(crate) fn cab_dest(&self, n: usize) -> Option<[f32; 2]> {
        match self.cabs.cabs.get(n)?.job {
            Job::Ride(i) => {
                let (at, _) = place_at(&self.city, i);
                Some([at[0], at[2]])
            }
            _ => None,
        }
    }

    /// Cab `n`'s screen: made again, and sent to every page if it changed.
    fn cab_screen(&mut self, n: usize, slot: usize) {
        let rows = self.cab_rows(n, slot);
        let c = &self.cabs.cabs[n];
        // (its welcome too, once, D-178)
        let play = c.play.clone().filter(|p| p.running(self.tick));
        let new_play = play.is_some() && play != c.play_sent;
        if rows != c.rows || new_play {
            let at = self.body_at(self.vehs[slot].built.chassis);
            let mut msg = json!({"veh": slot, "rows": rows_json(&rows)});
            if let Some(p) = play.as_ref().filter(|_| new_play) {
                msg["play"] = p.json();
            }
            // (driving its rider somewhere: its screen shows the map, the place marked, D-178's
            // addition)
            if let Some(to) = self.cab_dest(n) {
                msg["map"] = json!(to);
            }
            self.cabs.cabs[n].rows = rows;
            if new_play {
                self.cabs.cabs[n].play_sent = play;
            }
            self.event("cabscreen", at, msg);
        }
    }

    /// Every cab's screen as a page joining reads it.
    pub(crate) fn cabs_json(&self) -> Value {
        Value::Array(
            self.cabs
                .cabs
                .iter()
                .filter_map(|c| {
                    let slot = c.slot?;
                    (self.standing(slot) && self.vehs[slot].model == MODEL)
                        .then(|| {
                            let mut o = json!({"veh": slot, "cols": COLS, "lines": LINES, "rows": rows_json(&c.rows)});
                            if let Some(to) = self.cab_dest(self.cabs.cabs.iter().position(|x| x.slot == Some(slot)).unwrap_or(0)) {
                                o["map"] = json!(to);
                            }
                            // (its welcome still running, D-178)
                            if let Some(p) = c.play.as_ref().filter(|p| p.running(self.tick)) {
                                o["play"] = p.json();
                            }
                            o
                        })
                })
                .collect(),
        )
    }
}

impl Game {
    /// For pictures (D-148's addition): with `PLAY_CAB_DEMO=1`, the first pick in a cab sets four
    /// city zombies standing in the lane it is to drive 12 to 21 m ahead of it and a sedan parked
    /// across that lane 50 m ahead (a cab at its rank stands 3.7 m right of that lane).
    pub(crate) fn cab_demo(&mut self, slot: usize) {
        static DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if std::env::var("PLAY_CAB_DEMO").map_or(true, |v| v != "1")
            || DONE.swap(true, std::sync::atomic::Ordering::Relaxed)
        {
            return;
        }
        let Some((p, r)) = pose(&self.world, self.vehs[slot].built.chassis) else {
            return;
        };
        let f = (r * Vec3::Z).with_y(0.0).normalize_or_zero();
        let heading = f.x.atan2(f.z);
        let lane = p - autodrive::right_of(f) * 3.7;
        for d in [12.0f32, 15.0, 18.0, 21.0] {
            let feet = lane + f * d;
            let floor = self.floor_at(feet.x, feet.z, feet.y + 2.0);
            let turned = heading + std::f32::consts::PI;
            if let Err(e) = self.spawn_zombie_of(0, feet.with_y(floor), turned) {
                eprintln!("play: a cab demo's zombie: {e}");
            }
        }
        let at = lane + f * 50.0;
        if let Err(e) = self.park_across("sedan", at, heading.to_degrees() + 90.0) {
            eprintln!("play: a cab demo's sedan: {e}");
        }
        println!("play: the cab demo's zombies and sedan set down");
    }

    /// A `model` parked at `at` facing `heading` (degrees), in a new slot (for a scene or a test):
    /// its slot.
    pub(crate) fn park_across(
        &mut self,
        model: &'static str,
        at: Vec3,
        heading: f32,
    ) -> Result<usize, Box<dyn std::error::Error>> {
        let mut file =
            vehicle::load(&self.root.join(vehicle::model_path(model))).map_err(|e| e.join("; "))?;
        tune(&mut file);
        let floor = self.floor_at(at.x, at.z, at.y + 3.0);
        let slot = self.vehs.len();
        self.spawn_vehicle(
            model,
            file,
            slot as u32 + 1,
            at.with_y(floor),
            heading,
            false,
            crate::fastcars::paint_of(model),
        )
    }
}

/// The rows as the page reads them: `[[colour, text], ...]`.
fn rows_json(rows: &[Row]) -> Value {
    Value::Array(rows.iter().map(|(c, t)| json!([c, t])).collect())
}

/// A mode's name, for a trace.
fn mode_name(m: &Mode) -> &'static str {
    match m {
        Mode::Walk => "walk",
        Mode::Drive { .. } => "drive",
        Mode::Beam { .. } => "beam",
        Mode::Thrown { .. } => "thrown",
        Mode::Ride { .. } => "ride",
        Mode::Bubble { .. } => "bubble",
        Mode::Dead { .. } => "dead",
    }
}
