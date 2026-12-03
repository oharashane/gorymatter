//! The witch (D-213). The owner, 2026-12-02: "eventually i think we should add a witch, an ai
//! controlled character that has the same dark spells available"; "chaos, perhaps can be bargained
//! with eventually"; "roams, rare, only appears after playing for a while, after lots of activity in
//! the city, ignores the race track"; "yes, but there should be a rate limiter, throttle, cool down
//! thingy"; "i want a blair witch vibe"; "witches should leave little symbols / maybe debris it
//! finds on the ground, it can stack into little towers, or create its own debris, as a very bad
//! omen / of you knock down a tower it becomes imminent, after a scream / i like the occasional
//! laughing in the distance of she's in the area / zombies facing corners, interesting, or players,
//! maybe corpses / i don't think she should hack robots yet / no witch home yet, just wanders alleys
//! and dark spots, spiders should flee her / not sure how to kill her, something with fire / yes see
//! glimpses of her".
//!
//! - **Coming and going** (`witch_tick`): the world keeps an activity score (`note`, from the events
//!   every page is sent: shots, crashes, blasts, fires, deaths, cuts, inside the highway's ring only,
//!   so the race track counts nothing) and the seconds played (a player in the world). Past the
//!   world's `witch_after` s and `witch_activity` points, at night, she comes at a roll of
//!   `COME_ODDS` every `COME_EVERY` s: rare. She stays `witch_stay` s, then walks off out of sight
//!   and is gone; the score and the clock start again.
//! - **Her body** is a humanoid of the robots' skeleton (`bodies/witch.gmbd`, made by
//!   `train/witch.py`, where every part of her look is; `PLAY_WITCH_BODY` another), 60 kg, on
//!   flesh's layer as every ragdoll, walking on her motors by the robots' hand-written walk
//!   (`lab::march`, its glide; its run when she comes for someone). Nothing about her moves but her
//!   motors and what touches her.
//! - **Where she goes**: dark places (the light the page bakes, `dark::LightMap`, under
//!   `DARK_MOST`) beside a wall, inside the ring, never in the hospital, on the walk grid's way
//!   (`smart::plan`), 15 to 45 m from the player she follows. **Glimpses**: anyone looking her way
//!   (within `VIEW_COS` of their look, a clear line to her head or chest, within `VIEW_FAR`) makes
//!   her step out of their sight: she walks to the nearest place within `HIDE_FAR` m they cannot
//!   see. Seen near the middle of their view and near (`FULL_COS`, `FULL_NEAR`) is seen fully.
//! - **Omens** (`Tower`): near where a player has been (`Coven::trail`), out of sight, she stacks a
//!   little tower of flat stones she makes in her hand, a bone across its top, each piece carried
//!   and laid by her grip (`Grip`: impulses at her right hand toward where it goes, at most
//!   `GRIP_FORCE` N, each matched by the opposite on her pelvis, the spiders' way of holding what
//!   takes no joint) and let go once still on the stack; the stack stands or falls by itself.
//! - **Imminent**: a tower falling apart (a piece moved `FALLEN` m or more from where it was laid)
//!   with a player within `KNOCK_NEAR` m of it in the last second (on foot or in a car), or a shot
//!   of theirs whose line passed within `SHOT_NEAR` m of it in the last `SHOT_SECS` s, is their
//!   doing: `SCREAM_AFTER` s later she screams (`witch_scream`, a sound from where she is) and comes
//!   for them at a run, herding the zombies near them (within her cooldown); her kills are
//!   theirs (her touch kills only behind `PLAY_WITCH_TOUCH=1`, for the owner).
//! - **Her herd** (D-211's, through `herd.rs` as a caster of her own, `herd::WITCH_ID`): at most
//!   every `witch_herd_every` s she takes the zombies within the spell's circle of where she casts;
//!   each walks to a corner of the walls near it (`corners_near`) and stands there facing in, until
//!   she sends them at the one she comes for. Never a robot (the owner: "i don't think she should
//!   hack robots yet").
//! - **Spiders flee her** within `FLEE_NEAR` m (their `told` way, as from fire).
//! - **Sounds**: her laugh now and then from where she is, out of sight (`witch_laugh`), her steps
//!   near someone (`witch_step`), her scream; rows in `loud.rs`.
//! - **Killing her** (D-188's fire): blows and rounds push her and nothing more; her body is
//!   flesh to the fire, so anything burning (petrol, a wreck, a barrel, the fire dog's flame) can
//!   catch her, and a thermal dose of `witch_burn` times a player's lethal one kills her: a scream
//!   and she collapses, and her body lies as the dead do.
//! - Her kills, and a body she comes across, are propped face-in in a corner (`Prop`): dragged by
//!   her grip, stood up on their own motors held to a standing pose, leant into the corner and let
//!   go.
//!
//! Every number drawn here is a hash of the tick and a counter of hers (`herd::roll`), never the
//! game's dice: a world where she never comes is as it was.

use super::*;
use crate::herd::{self, Aim, Held, Order};
use lab::march::{self, Command, Style, Walker};

/// Her body's file.
fn body_file() -> String {
    std::env::var("PLAY_WITCH_BODY").unwrap_or_else(|_| "bodies/witch.gmbd".into())
}

/// Coming: looked at every `COME_EVERY` s once the score and the clock are past the world's
/// settings, at night; she comes at `COME_ODDS` of those looks.
const COME_EVERY: f32 = 30.0;
const COME_ODDS: f32 = 0.25;
/// She comes this far from the player she follows (m, across the ground), out of their sight.
const COME_FROM: [f32; 2] = [25.0, 50.0];
/// Her dark places: light under this (the light map's units; `dark::DARK` is the dark's edge),
/// with a wall within `WALL_NEAR` m, `PLACE_FROM` m from the player she follows.
const DARK_MOST: f32 = 0.12;
const WALL_NEAR: f32 = 2.0;
const PLACE_FROM: [f32; 2] = [15.0, 45.0];
/// A place reached within this (m); she lingers there `LINGER` s (from, to).
const THERE: f32 = 1.2;
const LINGER: [f32; 2] = [6.0, 18.0];
/// Inside the highway's inner edge by this at least (m): never the ring, the track or beyond.
const RING_IN: f32 = 6.0;
/// Seen: within this of a player's look (cosine, 55 degrees), a clear line from their eyes to her
/// head or chest, within `VIEW_FAR` m; fully, within `FULL_COS` (15 degrees) and `FULL_NEAR` m.
pub(crate) const VIEW_COS: f32 = 0.57;
pub(crate) const VIEW_FAR: f32 = 70.0;
pub(crate) const FULL_COS: f32 = 0.966;
pub(crate) const FULL_NEAR: f32 = 25.0;
/// Seen, she makes for the nearest place within this (m) the one who sees her cannot see; and
/// keeps out of sight there at least `HIDE_SECS` s.
const HIDE_FAR: f32 = 9.0;
const HIDE_SECS: f32 = 4.0;
/// Her paces (m/s): roaming, hiding, coming for someone.
const PACE: f32 = 0.9;
const HIDE_PACE: f32 = 1.3;
const RUN_PACE: f32 = 2.5;
/// Where players have been: a place each `TRAIL_EVERY` s, the last `TRAIL_MOST`.
const TRAIL_EVERY: f32 = 5.0;
const TRAIL_MOST: usize = 36;
/// Towers: the most a visit, the first after `TOWER_AFTER` s, each from the last `TOWER_GAP` s
/// later; within `TOWER_TRAIL` m of a place a player has been, `TOWER_CLEAR` m from anyone.
const TOWERS_MOST: usize = 3;
const TOWER_AFTER: f32 = 20.0;
const TOWER_GAP: f32 = 45.0;
const TOWER_TRAIL: f32 = 4.0;
const TOWER_CLEAR: f32 = 12.0;
/// A tower's stones (m, full sizes: the bottom one; each up `STONE_SHRINK` of the one under it,
/// turned `STONE_TURN` rad), how many, their density (kg/m³), and the bone across the top.
const STONE: [f32; 3] = [0.24, 0.06, 0.18];
const STONE_SHRINK: f32 = 0.9;
const STONE_TURN: f32 = 0.45;
pub(crate) const STONES: usize = 5;
const STONE_DENSITY: f32 = 1500.0;
const BONE: [f32; 3] = [0.03, 0.03, 0.2];
const BONE_MASS: f32 = 0.15;
/// She stands this far from a tower's middle to lay it (m).
const LAY_FROM: f32 = 0.55;
/// Her pace for the last steps in to a tower (m/s).
const STEP_IN: f32 = 0.5;
/// Her grip: the most force (N), how far from her hand it reaches (m), the speed it carries at
/// most (m/s) and its gain (1/s); a piece is let go still within `LET_GO` m and `LET_GO_V` m/s of
/// its place for `LET_GO_SECS` s, `LAY_GAP` m over the stack.
const GRIP_FORCE: f32 = 100.0;
const GRIP_REACH: f32 = 1.3;
const GRIP_V: f32 = 0.9;
const GRIP_K: f32 = 5.0;
const LET_GO: f32 = 0.015;
const LET_GO_V: f32 = 0.03;
const LET_GO_SECS: f32 = 0.25;
const LAY_GAP: f32 = 0.008;
/// A piece settles this long after it is let go (s) before the next.
const SETTLE: f32 = 0.8;
/// A piece let go is on the stack within this of its middle (m).
const ON_STACK: f32 = 0.06;
/// A piece held still this long (s), short of its place (on something), is let go there.
const STALLED: f32 = 2.0;
/// Held this long (s) toward its place, a piece of a tower is let go however it is.
const HOLD_MOST: f32 = 60.0;
/// Her tower laid, she first walks this far straight back from it (m).
const BACK_OFF: f32 = 3.0;
/// A tower has fallen when a piece is this far from where it was laid (m).
pub(crate) const FALLEN: f32 = 0.1;
/// Whose doing: a player within this of it in the last second (m), or a shot of theirs passing
/// within `SHOT_NEAR` of its middle in the last `SHOT_SECS` s.
pub(crate) const KNOCK_NEAR: f32 = 4.0;
const SHOT_NEAR: f32 = 0.8;
const SHOT_SECS: f32 = 1.5;
/// The scream this long after (s).
pub(crate) const SCREAM_AFTER: f32 = 3.0;
/// Coming for someone: given up after this (s); with `PLAY_WITCH_TOUCH=1` her touch within `TOUCH`
/// m of their chest kills.
const HUNT_SECS: f32 = 180.0;
const TOUCH: f32 = 0.9;
/// Her herd: sent at the one she comes for once she is within `SEND_NEAR` m of them, or
/// `SEND_AFTER` s after the scream; cast where most zombies are within `HERD_NEAR` m of them.
const SEND_NEAR: f32 = 25.0;
const SEND_AFTER: f32 = 20.0;
const HERD_NEAR: f32 = 30.0;
/// Roaming, she casts on zombies within this of her (m).
const HERD_ROAM: f32 = 25.0;
/// Corners looked for within this of a zombie (m), on a grid this fine (m).
const CORNER_FAR: f32 = 10.0;
const CORNER_STEP: f32 = 0.75;
/// Where one of her herd stands in a corner (m out from it along its middle, the walls 1.27 m off
/// each side), and how far out it walks in from, so that it comes to stand facing in.
const CORNER_STAND: f32 = 1.8;
const CORNER_IN: f32 = 3.0;
/// Within this of where it walks in from, it walks in (m).
const WALK_IN: f32 = 1.2;
/// A zombie of hers on its way that has not got D-61's 3 m from where it was in `HEADWAY_IN` s (8 s
/// short of that rule's 30 s, which would kill it) stands where it is; one that has turned on the
/// spot `TURN_FOR` s at its corner stands at its spot as it is (and walks back to it if it has
/// stepped off it).
const HEADWAY_IN: f32 = crate::stuck::STILL_FOR - 8.0;
const TURN_FOR: f32 = 6.0;
/// One of her herd she has sent walks this far (m) from where it stood, then runs (berserk, D-211's
/// first addition): running from its corner it could not turn out of it.
const WALK_OUT: f32 = 2.0;
/// Nearer its corner than this (m) a zombie of hers stops turning: its turning steps take it in,
/// and jammed in a corner it could not turn round to go when she sends it.
const CORNER_CLOSE: f32 = 1.1;
/// Her herd's "there" at its corner (m; a player's herd's is `herd::THERE`).
pub(crate) const CORNER_THERE: f32 = 0.8;
/// There, one of her herd facing further off its corner than this (the cosine: 35 degrees) turns
/// to it on its own walk.
pub(crate) const FACE_COS: f32 = 0.82;
/// Spiders flee her within this (m), and are let be past this.
pub(crate) const FLEE_NEAR: f32 = 30.0;
const FLEE_FAR: f32 = 36.0;
/// Her laugh: every `LAUGH_EVERY` s (from, to) while anyone is within `LAUGH_NEAR` m and nobody
/// sees her; her steps heard within `STEP_NEAR` m, every `STEP_EVERY` s walking.
const LAUGH_EVERY: [f32; 2] = [35.0, 100.0];
const LAUGH_NEAR: f32 = 90.0;
const STEP_NEAR: f32 = 20.0;
const STEP_EVERY: f32 = 0.55;
/// Down (her chest tipped past `DOWN_UPRIGHT`) for `DOWN_SECS`, she tries the robots' get-up;
/// down `GONE_DOWN` s with nobody seeing her, she is gone.
const DOWN_UPRIGHT: f32 = 0.45;
const DOWN_SECS: f32 = 1.5;
const GONE_DOWN: f32 = 20.0;
/// Leaving: gone once nobody sees her and everyone is this far (m), or `LEAVE_MOST` s on.
const LEAVE_FAR: f32 = 30.0;
const LEAVE_MOST: f32 = 90.0;
/// Bodies she props: those within this of her (m), dragged at most this far (m); their standing
/// pose held by their own motors at this share of their strength, leant `PROP_LEAN` m in.
const PROP_NEAR: f32 = 20.0;
const PROP_DRAG: f32 = 40.0;
const PROP_GRIP: f32 = 700.0;
const PROP_HOLD_SECS: f32 = 2.0;
/// Her dead body lies this long (s) before it goes.
const DEAD_LIES: f32 = 300.0;

/// What she has in mind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Mind {
    /// To a dark place, and lingering there.
    Roam,
    /// Out of someone's sight, until this tick at least.
    Hide(u64),
    /// Laying tower `usize`.
    Build(usize),
    /// Coming for player `u32` since the scream at this tick.
    Hunt(u32, u64),
    /// Propping a body (`self.corpses`' first part) in a corner.
    Prop(BodyId),
    /// Walking off, since this tick.
    Leave(u64),
}

/// Where she is in her life.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Life {
    Up,
    Down(u64),
    Rising(u64),
}

/// What her grip holds: a body, the point of it held (its own frame), its mass, where it goes (a
/// place and a turn; none: in her hand), and since when it has been still there.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Grip {
    pub(crate) body: BodyId,
    local: Vec3,
    mass: f32,
    inertia: f32,
    /// Its inertia across (about a level axis), for keeping it flat.
    inertia_t: f32,
    pub(crate) to: Option<(Vec3, Quat)>,
    force: f32,
    still: u64,
    stalled: u64,
    /// When she took it up (to its place).
    since: u64,
}

/// A tower: its middle on the ground, its turn, its pieces (object, where laid) bottom first, how
/// many it is to have, when it was done, when it fell and whose doing that was.
#[derive(Clone, Debug)]
pub(crate) struct Tower {
    pub(crate) at: Vec3,
    pub(crate) yaw: f32,
    pub(crate) pieces: Vec<(usize, Vec3)>,
    pub(crate) done: Option<u64>,
    pub(crate) fell: Option<(u64, Option<u32>)>,
    /// The piece being laid (its object), and when the last was let go.
    pub(crate) laying: Option<usize>,
    pub(crate) let_go: u64,
}

impl Tower {
    /// Its stack's top (m, the world's height): the last piece's top as it was laid, or the ground.
    fn top(&self) -> f32 {
        match self.pieces.last() {
            Some(&(_, at)) => at.y + stone_size(self.pieces.len() - 1)[1] / 2.0,
            None => self.at.y,
        }
    }
}

/// Stone `i`'s full size (the bone over the last).
fn stone_size(i: usize) -> [f32; 3] {
    if i >= STONES {
        return BONE;
    }
    let k = STONE_SHRINK.powi(i as i32);
    [STONE[0] * k, STONE[1], STONE[2] * k]
}

/// A zombie of hers on its way to a corner.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Cornered {
    /// Where it walks in from (out along the corner's middle), where it stands, the corner.
    pub(crate) pre: Vec3,
    pub(crate) stand: Vec3,
    pub(crate) apex: Vec3,
    /// Where it was, and when, when it last got D-61's 3 m on.
    mark: Vec3,
    mark_at: u64,
    /// When it got to where it stands (0: not yet), and whether its time to turn there is up.
    got: u64,
    turned: bool,
}

pub(crate) struct Witch {
    pub(crate) body: h::Body,
    pub(crate) objs: Vec<usize>,
    walker: Walker,
    pub(crate) cmd: Command,
    pub(crate) life: Life,
    rise: march::Rise,
    /// The robots' self-balancing assist (D-197), the lab's, while she walks.
    assist: march::Assist,
    /// When she last burnt (she does not go while burning).
    alight: u64,
    pub(crate) mind: Mind,
    /// The player she follows about, by id.
    pub(crate) near: Option<u32>,
    /// Where she is going, her way there, and when she plans it again.
    pub(crate) goal: Option<Vec3>,
    route: Option<smart::Route>,
    leg: usize,
    plan_at: u64,
    linger: u64,
    pub(crate) came: u64,
    pub(crate) grip: Option<Grip>,
    /// When she last cast the herd, laughed, stepped, and next laughs.
    pub(crate) herd_at: Option<u64>,
    laugh_at: u64,
    step_at: u64,
    pub(crate) running: bool,
    /// Burnt to death.
    pub(crate) dead: Option<u64>,
    /// Steering round what stands in her way.
    steer: f32,
    steer_until: u64,
    spot_turning: bool,
    /// Stuck: where she was and when.
    was: (Vec3, u64),
    /// Propping: the body's phase (0 drag, 1 stand it, 2 let go) and when it began.
    prop: (u8, u64),
}

/// The world's witch and what she leaves.
#[derive(Default)]
pub(crate) struct Coven {
    pub(crate) witch: Option<Witch>,
    /// The activity since she last left (points), and the seconds played.
    pub(crate) activity: f32,
    pub(crate) played: f32,
    next_look: u64,
    pub(crate) towers: Vec<Tower>,
    /// Screams due: the tick, the player it is for.
    pub(crate) screams: Vec<(u64, u32)>,
    /// Shots: when, whose, from where, which way (for a tower's fall).
    shots: VecDeque<(u64, u32, Vec3, Vec3)>,
    /// Players near each tower in the last second: (tower, player, tick).
    near_towers: Vec<(usize, u32, u64)>,
    pub(crate) trail: VecDeque<Vec3>,
    /// Her stones and bones (objects) and the spiders she sent off.
    pub(crate) made: Vec<usize>,
    pub(crate) fled: Vec<u32>,
    spec: Option<Arc<h::Spec>>,
    pub(crate) meshes: Vec<u32>,
    /// Her counter for the hashes.
    draws: u64,
    /// A test's switch over the setting (tests never see her otherwise).
    pub(crate) on: Option<bool>,
    /// A test's: where she comes (none: chosen), and her odds at each look (none: `COME_ODDS`).
    pub(crate) come_at: Option<Vec3>,
    pub(crate) odds: Option<f32>,
    /// For the tests and the log: visits (came, left), seconds seen and fully seen, glimpses,
    /// screams, kills, props, herd casts, burnt.
    pub(crate) visits: Vec<(u64, Option<u64>, Vec3)>,
    pub(crate) seen_secs: f32,
    pub(crate) full_secs: f32,
    pub(crate) glimpses: u32,
    pub(crate) seen_now: bool,
    pub(crate) screamed: Vec<(u64, Vec3)>,
    pub(crate) kills: Vec<(u64, u32)>,
    pub(crate) props: Vec<(u64, BodyId, Vec3)>,
    pub(crate) casts: Vec<(u64, usize)>,
    /// Each of her herd's corner, by the zombie's serial.
    pub(crate) corner_of: std::collections::BTreeMap<u64, Cornered>,
    /// Where each of her herd stood when she sent it, till it has walked `WALK_OUT` from there.
    sent_from: std::collections::BTreeMap<u64, Vec3>,
    pub(crate) burnt: Option<(u64, f32)>,
    pub(crate) laughs: u32,
    pub(crate) demo: bool,
    dead_body: Option<(usize, u64)>,
}

impl Coven {
    /// Whether zombie `serial` of her herd, sent, is still walking out of its corner (not yet
    /// `WALK_OUT` from where it stood; not berserk till then).
    pub(crate) fn walking_out(&mut self, serial: u64, at: Vec3) -> bool {
        let Some(from) = self.sent_from.get(&serial) else {
            return false;
        };
        if (at - *from).with_y(0.0).length() < WALK_OUT {
            return true;
        }
        self.sent_from.remove(&serial);
        false
    }

    /// A number in [0, 1) of hers.
    fn draw(&mut self, tick: u64) -> f32 {
        self.draws += 1;
        herd::roll(tick ^ 0x5717_c4, self.draws)
    }
}

/// An event's weight in the activity score (points): what makes the city loud and bloody.
fn weight(kind: &str) -> f32 {
    match kind {
        "shot" | "crash" | "glass" | "cut" | "tear" => 1.0,
        "catch" | "ignite" | "punch" => 2.0,
        "burnt" | "gib" | "crush" | "burst" => 3.0,
        "blast" | "bite" | "dog_dead" | "robot_boom" => 5.0,
        "boom" | "blown" | "gunship_down" => 8.0,
        _ => 0.0,
    }
}

/// How far `p` is inside the highway's inner edge (m; negative outside it).
fn inside_ring(c: &city::City, p: Vec3) -> f32 {
    -city::out_of(p, c.half + city::HW_VERGE)
}

/// The way `yaw` faces across the ground.
/// Whether she tries the robots' get-up when down (`PLAY_WITCH_RISE=1`).
/// Whether her touch kills (`PLAY_WITCH_TOUCH=1`; off by default).
fn touch_on() -> bool {
    static ONCE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ONCE.get_or_init(|| std::env::var_os("PLAY_WITCH_TOUCH").is_some())
}

fn rise_on() -> bool {
    static ONCE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ONCE.get_or_init(|| std::env::var_os("PLAY_WITCH_RISE").is_some())
}

/// How far `want` is turned from `now` about the upright (rad, -pi to pi): their long sides' ways.
fn yaw_diff(want: Quat, now: Quat) -> f32 {
    let (a, b) = (want * Vec3::X, now * Vec3::X);
    march::angle_diff(a.x.atan2(a.z), b.x.atan2(b.z))
}

fn ahead(yaw: f32) -> Vec3 {
    Vec3::new(yaw.sin(), 0.0, yaw.cos())
}

impl Game {
    /// Whether she may come: a test's switch, else the world's setting (never in a test's world).
    pub(crate) fn witch_on(&self) -> bool {
        match self.witch.on {
            Some(on) => on,
            None => !cfg!(test) && self.settings.on(settings::K::Witch),
        }
    }

    /// Every event (`event_unheard`): its weight in the score, inside the ring; a shot kept a while
    /// for a tower's fall.
    pub(crate) fn witch_note(&mut self, kind: &str, at: Vec3, more: &Value) {
        let w = weight(kind);
        if w > 0.0 && inside_ring(&self.city, at) > 0.0 {
            self.witch.activity += w;
        }
        if kind == "shot" && !self.witch.towers.is_empty() {
            let by = more["by"].as_u64().unwrap_or(u64::MAX) as u32;
            let o = more["o"]
                .as_array()
                .and_then(|a| {
                    Some(Vec3::new(
                        a.first()?.as_f64()? as f32,
                        a.get(1)?.as_f64()? as f32,
                        a.get(2)?.as_f64()? as f32,
                    ))
                })
                .unwrap_or(at);
            let dir = (at - o).normalize_or_zero();
            self.witch.shots.push_back((self.tick, by, o, dir));
            while self.witch.shots.len() > 64 {
                self.witch.shots.pop_front();
            }
        }
    }

    /// Whether body `b` is hers.
    pub(crate) fn witch_part(&self, b: BodyId) -> bool {
        self.witch
            .witch
            .as_ref()
            .is_some_and(|w| w.body.parts.contains(&b))
    }

    /// Her first part (the fire's key for her).
    pub(crate) fn witch_first(&self) -> Option<BodyId> {
        self.witch
            .witch
            .as_ref()
            .filter(|w| w.dead.is_none())
            .and_then(|w| w.body.parts.first().copied())
    }

    /// Whether she is here and alive (her herd is held while she is).
    pub(crate) fn witch_holds(&self) -> bool {
        self.witch_first().is_some()
    }

    /// Her pelvis.
    pub(crate) fn witch_at(&self) -> Option<Vec3> {
        let w = self.witch.witch.as_ref()?;
        pose(&self.world, w.body.parts[h::PELVIS]).map(|p| p.0)
    }

    fn witch_spec(&mut self) -> Result<Arc<h::Spec>, Box<dyn std::error::Error>> {
        if let Some(s) = &self.witch.spec {
            return Ok(s.clone());
        }
        let spec = h::Spec::from_name(&body_file())?;
        let meshes: Vec<u32> = (0..h::PART_COUNT)
            .filter_map(|i| self.zrec.mesh_index(&spec, i))
            .collect();
        self.witch.meshes.extend(meshes);
        self.witch.spec = Some(spec.clone());
        Ok(spec)
    }

    /// She comes, standing with her soles at `feet` facing `yaw` (one at most).
    pub(crate) fn witch_comes(
        &mut self,
        feet: Vec3,
        yaw: f32,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if self.witch.witch.is_some() {
            return Err("she is here already".into());
        }
        let spec = self.witch_spec()?;
        let settings = flesh_settings(&spec);
        let body = h::spawn_with(&mut self.world, spec.clone(), &settings, feet, yaw)?;
        let mut objs = Vec::with_capacity(h::PART_COUNT);
        for (i, &b) in body.parts.iter().enumerate() {
            let colour =
                json!({"p": spec.parts[i].colour, "part": h::PARTS[i].name, "witch": true});
            let vis = match self.zrec.mesh_index(&spec, i) {
                Some(m) => Vis {
                    kind: "mesh",
                    dims: [m as f32, 0.0, 0.0],
                    at: Vec3::ZERO,
                    rot: Quat::IDENTITY,
                    colour,
                },
                None => Vis {
                    kind: "box",
                    dims: [0.04, 0.04, 0.04],
                    at: Vec3::ZERO,
                    rot: Quat::IDENTITY,
                    colour,
                },
            };
            let o = self.add_obj(Some(b), None, vec![vis]);
            self.objs[o].mat = "flesh";
            objs.push(o);
        }
        let mut walker = Walker::new(&self.world, &body, Style::GLIDE);
        walker.set_tune(march::Tune::for_style("glide"));
        let tick = self.tick;
        let near = self.witch_nearest_player(feet).map(|k| self.players[k].id);
        let first_laugh = tick + (12.0 / DT) as u64;
        self.witch.witch = Some(Witch {
            body,
            objs,
            walker,
            cmd: Command {
                speed: 0.0,
                heading: yaw,
            },
            life: Life::Up,
            rise: march::Rise::default(),
            assist: march::Assist::default(),
            alight: 0,
            mind: Mind::Roam,
            near,
            goal: None,
            route: None,
            leg: 0,
            plan_at: 0,
            linger: tick,
            came: tick,
            grip: None,
            herd_at: None,
            laugh_at: first_laugh,
            step_at: 0,
            running: false,
            dead: None,
            steer: 0.0,
            steer_until: 0,
            spot_turning: false,
            was: (feet, tick),
            prop: (0, 0),
        });
        self.witch.visits.push((tick, None, feet));
        println!(
            "play: the witch came at ({:.1}, {:.1}, {:.1}) after {:.0} s played, activity {:.0}",
            feet.x, feet.y, feet.z, self.witch.played, self.witch.activity
        );
        self.witch.activity = 0.0;
        self.witch.played = 0.0;
        Ok(())
    }

    /// She is gone (walked off unseen, or never got up): her body out of the world, her herd let
    /// go by `herd_eyes`, her grip let go.
    fn witch_goes(&mut self, why: &str) {
        let Some(w) = self.witch.witch.take() else {
            return;
        };
        for &o in &w.objs {
            self.remove_obj(o);
        }
        let _ = self.world.remove_ragdoll(w.body.id);
        self.witch_let_spiders_be(true);
        if let Some(v) = self.witch.visits.last_mut() {
            v.1 = Some(self.tick);
        }
        self.witch.next_look = self.tick + (COME_EVERY / DT) as u64;
        println!("play: the witch is gone ({why})");
    }

    /// Player `k`'s eyes and look.
    fn witch_eye(&self, k: usize) -> Option<(Vec3, Vec3)> {
        let eye = self.hand_eye(k)?;
        let input = self.players[k].input;
        let (yaw, pitch) = (input.yaw, input.pitch.clamp(-1.5, 1.5));
        let look = Vec3::new(
            -yaw.sin() * pitch.cos(),
            pitch.sin(),
            -yaw.cos() * pitch.cos(),
        );
        Some((eye, look))
    }

    /// The living player nearest `p` (index).
    fn witch_nearest_player(&self, p: Vec3) -> Option<usize> {
        (0..self.players.len())
            .filter(|&k| !matches!(self.players[k].mode, Mode::Dead { .. }))
            .filter_map(|k| self.target_at(k).map(|t| (k, (t - p).with_y(0.0).length())))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(k, _)| k)
    }

    /// Whether anyone could see a point `p` (a clear line from their eyes, within `VIEW_FAR`), in
    /// their view or not.
    fn witch_seen_from_any(&self, p: Vec3) -> bool {
        (0..self.players.len()).any(|k| {
            if matches!(self.players[k].mode, Mode::Dead { .. }) {
                return false;
            }
            let Some((eye, _)) = self.witch_eye(k) else {
                return false;
            };
            let skip = self.own_bodies(k);
            eye.distance(p) < VIEW_FAR && self.sees_point(eye, p, &skip)
        })
    }

    /// Who sees her now: (player, fully).
    fn witch_watchers(&self) -> Vec<(usize, bool)> {
        let Some(w) = self.witch.witch.as_ref() else {
            return Vec::new();
        };
        let (Some((head, _)), Some((chest, _))) = (
            pose(&self.world, w.body.parts[h::HEAD]),
            pose(&self.world, w.body.parts[h::CHEST]),
        ) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for k in 0..self.players.len() {
            if matches!(self.players[k].mode, Mode::Dead { .. }) {
                continue;
            }
            let Some((eye, look)) = self.witch_eye(k) else {
                continue;
            };
            let d = chest - eye;
            if d.length() > VIEW_FAR {
                continue;
            }
            let cos = d.normalize_or_zero().dot(look);
            if cos < VIEW_COS {
                continue;
            }
            let mut skip = self.own_bodies(k);
            skip.extend(w.body.parts.iter().copied());
            let sees_head = self.sees_point(eye, head, &skip);
            let sees_chest = self.sees_point(eye, chest, &skip);
            if sees_head || sees_chest {
                out.push((
                    k,
                    sees_head && sees_chest && cos > FULL_COS && d.length() < FULL_NEAR,
                ));
            }
        }
        out
    }

    /// Whether a place is hers: inside the ring, not the hospital's refuge, dark, beside a wall, on
    /// floor she can stand on, and nobody sees it.
    fn witch_place_ok(&mut self, p: Vec3) -> Option<Vec3> {
        if inside_ring(&self.city, p) < RING_IN {
            return None;
        }
        if self.refuge().is_some_and(|r| r.has(p)) {
            return None;
        }
        let floor = self.floor_at(p.x, p.z, 3.0);
        let p = p.with_y(floor);
        if self.den.light.at(p) + self.fire_light_at(p) > DARK_MOST {
            return None;
        }
        // room to stand: nothing static at her hips or head
        let layers = [oxijolt::ObjectLayer::NON_MOVING];
        let filter = QueryFilter::new().object_layers(&layers);
        let clear = |g: &Game, from: Vec3, d: Vec3| {
            let ray = oxijolt::RayCast::new(v3(from), d.into());
            g.world.cast_ray(&ray, &filter).ok().flatten()
        };
        if clear(self, p + Vec3::Y * 2.3, Vec3::Y * -2.1).is_some() {
            return None;
        }
        let wall = (0..8).any(|i| {
            let a = i as f32 * std::f32::consts::FRAC_PI_4;
            clear(self, p + Vec3::Y * 1.0, ahead(a) * WALL_NEAR).is_some()
        });
        if !wall {
            return None;
        }
        if self.witch_seen_from_any(p + Vec3::Y * 1.4) {
            return None;
        }
        Some(p)
    }

    /// A dark place for her `from` to `to` m from `c` (looked for on rings, the nearest to `pref`
    /// first if given).
    fn witch_place_near(&mut self, c: Vec3, from: f32, to: f32) -> Option<Vec3> {
        let tick = self.tick;
        let turn = self.witch.draw(tick) * std::f32::consts::TAU;
        let mut r = from;
        while r <= to {
            let n = ((std::f32::consts::TAU * r) / 4.0).ceil().max(8.0) as usize;
            for i in 0..n {
                let a = turn + i as f32 * std::f32::consts::TAU / n as f32;
                let p = c + ahead(a) * r;
                if let Some(q) = self.witch_place_ok(p) {
                    return Some(q);
                }
            }
            r += 3.0;
        }
        None
    }

    /// Once a tick before the step: the score's clock, whether she comes or goes, her mind, her
    /// walk, her grip, her towers, the spiders, her sounds.
    pub(crate) fn witch_tick(&mut self) {
        let tick = self.tick;
        let anyone = self
            .players
            .iter()
            .any(|p| !matches!(p.mode, Mode::Dead { .. }) || p.character.is_some());
        if !self.players.is_empty() {
            self.witch.played += DT;
        }
        // (where players have been: for the towers)
        if tick.is_multiple_of((TRAIL_EVERY / DT) as u64) && self.witch.witch.is_some() {
            for k in 0..self.players.len() {
                if self.players[k].character.is_some()
                    && let Some(t) = self.target_at(k)
                {
                    self.witch.trail.push_back(t);
                }
            }
            while self.witch.trail.len() > TRAIL_MOST {
                self.witch.trail.pop_front();
            }
        }
        self.witch_screams();
        self.witch_towers_watch();
        self.witch_corners();
        self.witch_dead_body();
        if self.witch.witch.is_none() {
            if self.witch_on() && anyone {
                self.witch_maybe_comes();
            }
            return;
        }
        if self.witch.witch.as_ref().is_some_and(|w| w.dead.is_some()) {
            return;
        }
        if !self.witch_on()
            && !matches!(
                self.witch.witch.as_ref().map(|w| w.mind),
                Some(Mind::Leave(_))
            )
        {
            self.witch_mind(Mind::Leave(tick));
        }
        self.witch_spiders();
        self.witch_think();
        self.witch_walk();
        self.witch_hold();
    }

    /// Absent: past the clock and the score, at night, at a roll every `COME_EVERY` s, she comes.
    fn witch_maybe_comes(&mut self) {
        let tick = self.tick;
        let forced = self.witch.come_at.is_some();
        if tick < self.witch.next_look {
            return;
        }
        self.witch.next_look = tick + (COME_EVERY / DT) as u64;
        let after = self.settings.get(settings::K::WitchAfter);
        let need = self.settings.get(settings::K::WitchActivity);
        if !forced && (self.witch.played < after || self.witch.activity < need) {
            return;
        }
        if !forced && self.sun_left() > 0.0 {
            return;
        }
        let odds = self.witch.odds.unwrap_or(COME_ODDS);
        if !forced && self.witch.draw(tick) >= odds {
            return;
        }
        let place = match self.witch.come_at {
            Some(p) => Some(p.with_y(self.floor_at(p.x, p.z, 3.0))),
            None => {
                // (near the player who has been longest in the town: the first one there)
                let k = (0..self.players.len()).find(|&k| {
                    self.players[k].character.is_some()
                        && self
                            .target_at(k)
                            .is_some_and(|t| inside_ring(&self.city, t) > 0.0)
                });
                match k.and_then(|k| self.target_at(k)) {
                    Some(c) => self.witch_place_near(c, COME_FROM[0], COME_FROM[1]),
                    None => None,
                }
            }
        };
        let Some(at) = place else {
            return;
        };
        let face = self
            .witch_nearest_player(at)
            .and_then(|k| self.target_at(k))
            .map_or(0.0, |t| (t - at).x.atan2((t - at).z));
        if let Err(e) = self.witch_comes(at + Vec3::Y * 0.02, face) {
            eprintln!("play: the witch: {e}");
        }
    }

    fn witch_mind(&mut self, m: Mind) {
        if let Some(w) = self.witch.witch.as_mut() {
            if w.mind != m {
                w.mind = m;
                w.goal = None;
                w.route = None;
            }
        }
    }

    /// Her mind each tick: seen, she hides; her time up, she leaves; a scream, she comes; else she
    /// roams, lays towers, casts her herd, props the dead.
    fn witch_think(&mut self) {
        let tick = self.tick;
        let Some(w) = self.witch.witch.as_ref() else {
            return;
        };
        if w.life != Life::Up {
            return;
        }
        let mind = w.mind;
        let came = w.came;
        let stay = self.settings.ticks(settings::K::WitchStay);
        let Some(me) = self.witch_at() else { return };
        // who sees her (each quarter second)
        if tick.is_multiple_of(15) {
            let watchers = self.witch_watchers();
            let seen = !watchers.is_empty();
            let full = watchers.iter().any(|w| w.1);
            if seen && !self.witch.seen_now {
                self.witch.glimpses += 1;
            }
            self.witch.seen_now = seen;
            if seen {
                self.witch.seen_secs += 0.25;
            }
            if full {
                self.witch.full_secs += 0.25;
            }
            if seen && !matches!(mind, Mind::Hunt(..) | Mind::Prop(_)) {
                let until = tick + (HIDE_SECS / DT) as u64;
                let from: Vec<Vec3> = watchers
                    .iter()
                    .filter_map(|&(k, _)| self.witch_eye(k).map(|e| e.0))
                    .collect();
                // (what she carries she lets go of)
                if let Some(Mind::Build(t)) = Some(mind) {
                    self.witch_drop(t);
                }
                let spot = self.witch_hide_spot(me, &from);
                self.witch_mind(Mind::Hide(until));
                if let Some(w) = self.witch.witch.as_mut() {
                    w.goal = spot;
                }
                return;
            }
            // sounds: her laugh, out of sight
            self.witch_laugh(me, seen);
        }
        // her steps near someone
        let w = self.witch.witch.as_ref().unwrap();
        if w.cmd.speed > 0.1 && tick >= w.step_at {
            let near = self
                .witch_nearest_player(me)
                .and_then(|k| self.target_at(k))
                .is_some_and(|t| (t - me).length() < STEP_NEAR);
            let every = (STEP_EVERY / DT * PACE / w.cmd.speed.max(0.3)) as u64;
            self.witch.witch.as_mut().unwrap().step_at = tick + every.max(15);
            if near {
                self.event_unheard("witch_step", me.with_y(me.y - 1.0), json!({}));
            }
        }
        let time_up = tick >= came + stay;
        match mind {
            Mind::Hide(until) => {
                let reached = self.witch_go_toward(me, HIDE_PACE);
                if tick >= until && (reached || self.witch.witch.as_ref().unwrap().goal.is_none()) {
                    self.witch_mind(Mind::Roam);
                }
            }
            Mind::Hunt(id, since) => self.witch_hunt(me, id, since),
            Mind::Prop(b) => self.witch_prop(me, b),
            Mind::Leave(since) => {
                let far = (0..self.players.len()).all(|k| {
                    self.target_at(k)
                        .is_none_or(|t| (t - me).with_y(0.0).length() > LEAVE_FAR)
                });
                let unseen = !self.witch_seen_from_any(me + Vec3::Y * 0.6);
                if unseen && (far || (tick - since) as f32 * DT > LEAVE_MOST) {
                    self.witch_goes("her time was up");
                    return;
                }
                if self.witch.witch.as_ref().unwrap().goal.is_none() {
                    let c = self
                        .witch_nearest_player(me)
                        .and_then(|k| self.target_at(k))
                        .unwrap_or(me);
                    let away = me + (me - c).with_y(0.0).normalize_or(Vec3::X) * 20.0;
                    let spot = self.witch_place_near(away, 0.0, 25.0);
                    self.witch.witch.as_mut().unwrap().goal = spot.or(Some(away));
                }
                self.witch_go_toward(me, PACE);
            }
            Mind::Build(t) => {
                if time_up && self.witch.towers[t].laying.is_none() {
                    self.witch_mind(Mind::Leave(tick));
                    return;
                }
                self.witch_build(me, t);
            }
            Mind::Roam => {
                if time_up {
                    self.witch_mind(Mind::Leave(tick));
                    return;
                }
                // (a body near to prop; a herd to cast; a tower to lay)
                if let Some(b) = self.witch_body_to_prop(me) {
                    self.witch_mind(Mind::Prop(b));
                    if let Some(w) = self.witch.witch.as_mut() {
                        w.prop = (0, tick);
                    }
                    return;
                }
                self.witch_roam_herd(me);
                if let Some(t) = self.witch_tower_due(me) {
                    self.witch_mind(Mind::Build(t));
                    return;
                }
                let w = self.witch.witch.as_ref().unwrap();
                if w.goal.is_none() && tick >= w.linger {
                    let c = w
                        .near
                        .and_then(|id| self.players.iter().position(|p| p.id == id))
                        .or_else(|| self.witch_nearest_player(me))
                        .and_then(|k| self.target_at(k))
                        .unwrap_or(me);
                    let spot = self.witch_place_near(c, PLACE_FROM[0], PLACE_FROM[1]);
                    let w = self.witch.witch.as_mut().unwrap();
                    w.goal = spot;
                    if spot.is_none() {
                        w.linger = tick + (LINGER[0] / DT) as u64;
                    }
                }
                if self.witch_go_toward(me, PACE) {
                    let k = self.witch.draw(tick);
                    let w = self.witch.witch.as_mut().unwrap();
                    w.goal = None;
                    w.linger = tick + ((LINGER[0] + (LINGER[1] - LINGER[0]) * k) / DT) as u64;
                }
            }
        }
    }

    /// The nearest place within `HIDE_FAR` that none of `from` sees (her chest there), straight on
    /// from where she is.
    fn witch_hide_spot(&mut self, me: Vec3, from: &[Vec3]) -> Option<Vec3> {
        let floor = self.floor_at(me.x, me.z, 3.0);
        let layers = [oxijolt::ObjectLayer::NON_MOVING];
        let filter = QueryFilter::new().object_layers(&layers);
        let mut best: Option<(f32, Vec3)> = None;
        for r in [2.0f32, 3.5, 5.0, 7.0, HIDE_FAR] {
            for i in 0..16 {
                let a = i as f32 * std::f32::consts::TAU / 16.0;
                let d = ahead(a);
                let ray = oxijolt::RayCast::new(v3(me.with_y(floor + 0.9)), (d * (r + 0.4)).into());
                if self.world.cast_ray(&ray, &filter).ok().flatten().is_some() {
                    continue;
                }
                let p = (me + d * r).with_y(floor);
                if inside_ring(&self.city, p) < RING_IN {
                    continue;
                }
                let hidden = from.iter().all(|e| {
                    !self.sees_point(*e, p + Vec3::Y * 1.3, &[])
                        && !self.sees_point(*e, p + Vec3::Y * 1.75, &[])
                });
                if hidden && best.is_none_or(|b| r < b.0) {
                    best = Some((r, p));
                }
            }
            if best.is_some() {
                break;
            }
        }
        best.map(|b| b.1)
    }

    /// Toward her goal at `pace` along the walk grid's way: whether she is there (none: there).
    fn witch_go_toward(&mut self, me: Vec3, pace: f32) -> bool {
        let tick = self.tick;
        let Some(goal) = self.witch.witch.as_ref().and_then(|w| w.goal) else {
            if let Some(w) = self.witch.witch.as_mut() {
                w.cmd.speed = 0.0;
            }
            return true;
        };
        let flat = (goal - me).with_y(0.0);
        if flat.length() < THERE {
            let w = self.witch.witch.as_mut().unwrap();
            w.cmd.speed = 0.0;
            return true;
        }
        let due = {
            let w = self.witch.witch.as_ref().unwrap();
            tick >= w.plan_at || w.route.is_none()
        };
        if due {
            let half = Vec3::splat(smart::WINDOW_MOST / 2.0);
            let lo = (me.min(goal) - Vec3::splat(8.0)).max(me - half);
            let hi = (me.max(goal) + Vec3::splat(8.0)).min(me + half);
            let things = self.things_in(lo, hi);
            let feet = self.floor_at(me.x, me.z, 2.0);
            let route = smart::plan(
                &mut self.nav,
                &self.world,
                tick,
                me.with_y(feet),
                goal,
                &things,
                &[],
                None,
                6_000,
                &[],
            );
            let w = self.witch.witch.as_mut().unwrap();
            if let Some(r) = route {
                w.route = Some(r);
                w.leg = 0;
                w.plan_at = tick + (2.0 / DT) as u64;
            }
        }
        let w = self.witch.witch.as_mut().unwrap();
        let wish = match w.route.as_ref() {
            Some(r) if !r.points.is_empty() => smart::follow(r, &mut w.leg, me, 1.5),
            _ => goal,
        };
        let d = (wish - me).with_y(0.0);
        w.cmd.heading = d.x.atan2(d.z);
        w.cmd.speed = pace;
        // (stuck ten seconds: the goal given up)
        if (me - w.was.0).with_y(0.0).length() > 1.0 {
            w.was = (me, tick);
        } else if (tick - w.was.1) as f32 * DT > 10.0 {
            w.was = (me, tick);
            w.goal = None;
            w.route = None;
            return true;
        }
        false
    }

    /// Her walk driving her motors, or her get-up; down and unseen long, she is gone.
    fn witch_walk(&mut self) {
        let tick = self.tick;
        let Some(w) = self.witch.witch.as_mut() else {
            return;
        };
        let s = h::State::read(&self.world, &w.body);
        match w.life {
            Life::Up => {
                if s.upright() < DOWN_UPRIGHT {
                    w.life = Life::Down(tick);
                    let _ = self
                        .world
                        .ragdoll_mut(w.body.id)
                        .map(|mut r| r.stop_motors());
                    println!("play: the witch is down");
                    // (a piece she held falls)
                    w.grip = None;
                    return;
                }
                let pelvis = s.pos[h::PELVIS];
                let here = pelvis.with_y(0.0);
                let mut cmd = w.cmd;
                if cmd.speed > 0.0 {
                    let floor = s.pos[h::FOOT_L].y.min(s.pos[h::FOOT_R].y) - 0.06;
                    if tick >= w.steer_until {
                        let dev = trooper::steer(
                            &self.world,
                            &w.body.parts,
                            here,
                            floor,
                            cmd.heading,
                            2.5,
                        );
                        w.steer_until = tick + if dev != w.steer { 60 } else { 15 };
                        w.steer = dev;
                    }
                    cmd.heading += w.steer;
                    let facing = march::yaw_of(s.rot[h::PELVIS]);
                    let off = march::angle_diff(cmd.heading, facing).abs();
                    let feet_off = march::angle_diff(cmd.heading, w.walker.feet_facing()).abs();
                    if off >= 1.2 {
                        w.spot_turning = true;
                    } else if feet_off < 0.3 {
                        w.spot_turning = false;
                    }
                    if w.spot_turning {
                        cmd.speed = 0.0;
                    }
                }
                // (her run coming for someone, her glide else: changed as a step starts)
                let want = if w.running { "run" } else { "glide" };
                let now = w.walker.switching_to().unwrap_or(w.walker.style.name);
                if now != want {
                    let st = if w.running { Style::RUN } else { Style::GLIDE };
                    w.walker.switch_to(st, march::Tune::for_style(want));
                }
                let desired = w.walker.decide(&self.world, &s, &cmd, DT);
                let _ = lab::control::drive(&mut self.world, &w.body, &s, &desired);
                // (the robots' assist: a capped torque on her pelvis and chest toward the walk's
                // tilt, let go by a knock, D-197)
                w.assist.apply(&mut self.world, &w.body, &s, &desired, DT);
            }
            Life::Down(since) => {
                // (the robots' get-up, `PLAY_WITCH_RISE=1`: as theirs, D-183, it pops up off the floor
                // and fails more than it stands, and its flailing blew out the fire on her; off, she
                // lies until no one sees her, and is gone)
                if rise_on()
                    && (tick - since) as f32 * DT >= DOWN_SECS
                    && s.com_velocity().length() < 0.5
                {
                    w.life = Life::Rising(tick);
                    w.rise = march::Rise::default();
                }
                if (tick - since) as f32 * DT >= GONE_DOWN && tick > w.alight + (2.0 / DT) as u64 {
                    let me = s.pos[h::PELVIS];
                    if !self.witch_seen_from_any(me) {
                        self.witch_goes("down and unseen");
                    }
                }
            }
            Life::Rising(since) => {
                let (desired, up) = w.rise.tick(&s, &w.body.spec, DT);
                let _ = lab::control::drive(&mut self.world, &w.body, &s, &desired);
                if up {
                    w.life = Life::Up;
                    let mut wk = Walker::new(&self.world, &w.body, Style::GLIDE);
                    wk.set_tune(march::Tune::for_style("glide"));
                    wk.rise_from_here(&s);
                    w.walker = wk;
                    w.running = false;
                    println!("play: the witch is up again");
                } else if w.rise.failed() {
                    w.life = Life::Down(since);
                    let _ = self
                        .world
                        .ragdoll_mut(w.body.id)
                        .map(|mut r| r.stop_motors());
                }
            }
        }
    }

    /// Her right hand (the end of her right forearm).
    fn witch_hand(&self) -> Option<Vec3> {
        let w = self.witch.witch.as_ref()?;
        let (p, q) = pose(&self.world, w.body.parts[h::FOREARM_R])?;
        Some(p + q * Vec3::new(0.0, -0.17, 0.0))
    }

    /// Her grip each tick: an impulse at the held point toward where it goes (or her hand), at most
    /// `GRIP_FORCE`, its gravity carried, the opposite on her pelvis; a turn the same way; let go
    /// still at its place.
    fn witch_hold(&mut self) {
        let tick = self.tick;
        let Some(hand) = self.witch_hand() else {
            return;
        };
        let Some(w) = self.witch.witch.as_ref() else {
            return;
        };
        let Some(g) = w.grip else { return };
        // (what holding it costs her goes on her middle: on her forearm it tipped her over at the
        // first stone, her hand 1.2 m from where it went)
        let forearm = w.body.parts[h::PELVIS];
        let Ok(b) = self.world.body(g.body) else {
            self.witch.witch.as_mut().unwrap().grip = None;
            return;
        };
        let (p, q) = (Vec3::from(b.position()), Quat::from(b.rotation()));
        let v = Vec3::from(b.linear_velocity());
        let wv = Vec3::from(b.angular_velocity());
        let held = p + q * g.local;
        let (to, rot) = match g.to {
            Some((t, r)) => (t, Some(r)),
            None => (hand - Vec3::Y * 0.06, None),
        };
        // (within her reach of her hand only)
        let to = hand + (to - hand).clamp_length_max(GRIP_REACH);
        let err = to - held;
        let v_want = (err * GRIP_K).clamp_length_max(GRIP_V);
        let mut j = (v_want - v + Vec3::Y * 9.81 * DT) * g.mass;
        j = j.clamp_length_max(g.force * DT);
        // (the turn: about the upright only, toward its place's, at most what the same force could
        // turn it by; its tilt is left to what it rests on. Turned about every axis it spun on the
        // ground at 7 rad/s, its inertia taken about the upright for all three.)
        let mut l = Vec3::ZERO;
        let yaw_off = rot.map(|r| yaw_diff(r, q));
        if let Some(e) = yaw_off {
            let w_want = (e * GRIP_K * 1.5).clamp(-3.0, 3.0);
            l = Vec3::Y
                * ((w_want - wv.y) * g.inertia).clamp(-g.force * 0.1 * DT, g.force * 0.1 * DT);
            // (and flat, either face up, about its own small inertia across)
            let mut up = q * Vec3::Y;
            if up.y < 0.0 {
                up = -up;
            }
            let axis = up.cross(Vec3::Y);
            let tilt = axis.length().atan2(up.y);
            let w_tilt = (axis.normalize_or_zero() * tilt * GRIP_K * 1.5).clamp_length_max(3.0);
            let across = wv - Vec3::Y * wv.y;
            l += ((w_tilt - across) * g.inertia_t).clamp_length_max(g.force * 0.05 * DT);
        }
        if let Ok(mut bm) = self.world.body_mut(g.body) {
            bm.activate();
            let _ = bm.add_impulse(j.into());
            if l != Vec3::ZERO {
                let _ = bm.add_angular_impulse(l.into());
            }
        }
        if let Ok(mut fb) = self.world.body_mut(forearm) {
            let _ = fb.add_impulse((-j).into());
        }
        // let go: still at its place
        if g.to.is_some() {
            let still = err.length() < LET_GO
                && v.length() < LET_GO_V
                && wv.length() < 0.2
                && yaw_off.is_none_or(|e| e.abs() < 0.08);
            let resting = v.length() < LET_GO_V && wv.length() < 0.3;
            let w = self.witch.witch.as_mut().unwrap();
            let gg = w.grip.as_mut().unwrap();
            if !still {
                gg.still = 0;
            } else if gg.still == 0 {
                gg.still = tick;
            } else if (tick - gg.still) as f32 * DT >= LET_GO_SECS {
                w.grip = None;
                return;
            }
            // (held still short of its place, on something: let go there)
            if !resting {
                gg.stalled = 0;
            } else if gg.stalled == 0 {
                gg.stalled = tick;
            } else if (tick - gg.stalled) as f32 * DT >= STALLED {
                w.grip = None;
                return;
            }
            // (and however it is after `HOLD_MOST`: the bone at the top, held over the stack,
            // rocked on it and was never still nor at rest in two films of six)
            if matches!(w.mind, Mind::Build(_)) && (tick - gg.since) as f32 * DT >= HOLD_MOST {
                w.grip = None;
            }
        }
    }

    // ------------------------------------------------------------------ towers

    /// A tower due: her time here past `TOWER_AFTER` (and `TOWER_GAP` since the last), fewer than
    /// `TOWERS_MOST` this visit; its place near where a player has been, out of sight, clear of
    /// everyone. Its index.
    fn witch_tower_due(&mut self, me: Vec3) -> Option<usize> {
        let tick = self.tick;
        let w = self.witch.witch.as_ref()?;
        if ((tick - w.came) as f32 * DT) < TOWER_AFTER {
            return None;
        }
        let came = w.came;
        let mine: Vec<&Tower> = self
            .witch
            .towers
            .iter()
            .filter(|t| {
                t.done.is_none_or(|d| d >= came) && t.pieces.first().is_some_and(|_| true)
                    || t.done.is_none()
            })
            .collect();
        let this_visit = self
            .witch
            .towers
            .iter()
            .filter(|t| t.done.is_none_or(|d| d >= came))
            .count();
        let _ = mine;
        if this_visit >= TOWERS_MOST {
            return None;
        }
        if let Some(last) = self.witch.towers.iter().filter_map(|t| t.done).max()
            && last >= came
            && ((tick - last) as f32 * DT) < TOWER_GAP
        {
            return None;
        }
        // (one begun and not done: that one)
        if let Some(t) = self
            .witch
            .towers
            .iter()
            .position(|t| t.done.is_none() && t.fell.is_none())
        {
            return Some(t);
        }
        let trail: Vec<Vec3> = self.witch.trail.iter().rev().copied().collect();
        let people: Vec<Vec3> = (0..self.players.len())
            .filter_map(|k| self.target_at(k))
            .collect();
        for t in trail {
            if (t - me).with_y(0.0).length() > 40.0 {
                continue;
            }
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                let p = t + ahead(a) * TOWER_TRAIL * 0.6;
                if people
                    .iter()
                    .any(|q| (*q - p).with_y(0.0).length() < TOWER_CLEAR)
                {
                    continue;
                }
                if inside_ring(&self.city, p) < RING_IN || self.refuge().is_some_and(|r| r.has(p)) {
                    continue;
                }
                if let Some(at) = self.witch_tower_spot(p) {
                    let yaw = self.witch.draw(tick) * std::f32::consts::TAU;
                    self.witch.towers.push(Tower {
                        at,
                        yaw,
                        pieces: Vec::new(),
                        done: None,
                        fell: None,
                        laying: None,
                        let_go: 0,
                    });
                    return Some(self.witch.towers.len() - 1);
                }
            }
        }
        None
    }

    /// Whether a tower may stand at `p`: level static ground with nothing on it within half a
    /// metre, room for her to stand beside it, unseen.
    pub(crate) fn witch_tower_spot(&self, p: Vec3) -> Option<Vec3> {
        let layers = [oxijolt::ObjectLayer::NON_MOVING];
        let filter = QueryFilter::new().object_layers(&layers);
        let floor = self.floor_at(p.x, p.z, 2.0);
        // level: the floor the same within 1 cm at four points 0.2 m round
        for i in 0..4 {
            let a = i as f32 * std::f32::consts::FRAC_PI_2;
            let q = p + ahead(a) * 0.2;
            if (self.floor_at(q.x, q.z, 2.0) - floor).abs() > 0.01 {
                return None;
            }
        }
        let at = p.with_y(floor);
        // clear: nothing static within 0.6 m at shin and hip height round it
        for i in 0..8 {
            let a = i as f32 * std::f32::consts::FRAC_PI_4;
            for y in [0.15f32, 0.9] {
                let ray = oxijolt::RayCast::new(v3(at + Vec3::Y * y), (ahead(a) * 0.9).into());
                if self.world.cast_ray(&ray, &filter).ok().flatten().is_some() {
                    return None;
                }
            }
        }
        // nothing loose on it
        let shape = Shape::new_box(oxijolt::Vec3::new(0.3, 0.3, 0.3)).ok()?;
        let q = oxijolt::CollideShape::new(&shape, v3(at + Vec3::Y * 0.32), Quat::IDENTITY.into());
        if self
            .world
            .collide_shape(&q, &QueryFilter::new())
            .is_ok_and(|h| !h.is_empty())
        {
            return None;
        }
        if self.witch_seen_from_any(at + Vec3::Y * 0.3) {
            return None;
        }
        Some(at)
    }

    /// Laying tower `t`: she walks to stand beside it facing it, makes each stone in her hand and
    /// lays it on the stack with her grip, then the bone; done when every piece is laid.
    fn witch_build(&mut self, me: Vec3, t: usize) {
        let tick = self.tick;
        let tower = self.witch.towers[t].clone();
        if tower.fell.is_some() {
            self.witch_mind(Mind::Roam);
            return;
        }
        let stand = {
            let d = (me - tower.at).with_y(0.0);
            tower.at + d.normalize_or(Vec3::X) * LAY_FROM
        };
        let close = (me - tower.at).with_y(0.0).length() < LAY_FROM + 0.35;
        if !close {
            let near = (me - stand).with_y(0.0);
            if near.length() < THERE + 0.5 {
                // (the last steps straight in, slowly: her route's "there" is wider than her reach)
                if let Some(w) = self.witch.witch.as_mut() {
                    w.goal = None;
                    w.route = None;
                    let d = (stand - me).with_y(0.0);
                    w.cmd.heading = d.x.atan2(d.z);
                    w.cmd.speed = STEP_IN;
                }
                return;
            }
            if let Some(w) = self.witch.witch.as_mut() {
                w.goal = Some(stand);
            }
            self.witch_go_toward(me, PACE);
            return;
        }
        // stand, facing it
        if let Some(w) = self.witch.witch.as_mut() {
            let d = (tower.at - me).with_y(0.0);
            w.cmd.heading = d.x.atan2(d.z);
            w.cmd.speed = 0.0;
            w.goal = None;
        }
        let holding = self.witch.witch.as_ref().is_some_and(|w| w.grip.is_some());
        let n = tower.pieces.len();
        if let Some(o) = tower.laying {
            if holding {
                return;
            }
            // let go: it settles, then it is laid where it came to rest
            let tw = &mut self.witch.towers[t];
            if tw.let_go == 0 {
                tw.let_go = tick;
                return;
            }
            if ((tick - tw.let_go) as f32 * DT) < SETTLE {
                return;
            }
            let Some(b) = self.objs.get(o).and_then(|ob| ob.body) else {
                self.witch.towers[t].laying = None;
                return;
            };
            let at = self.body_at(b);
            let up = self
                .world
                .body(b)
                .map_or(0.0, |bd| (Quat::from(bd.rotation()) * Vec3::Y).y);
            let tw = &mut self.witch.towers[t];
            tw.laying = None;
            tw.let_go = 0;
            // (on the stack: over its middle within `ON_STACK` m, above the last piece, lying flat;
            // laid where it came to rest)
            let on = (at - tower.at).with_y(0.0).length() < ON_STACK
                && at.y > tower.top()
                && at.y < tower.top() + stone_size(n)[1]
                && (n >= STONES || up.abs() > 0.97);
            if on {
                tw.pieces.push((o, at));
                println!(
                    "play: the witch laid piece {} of a tower at ({:.1}, {:.1})",
                    n + 1,
                    tower.at.x,
                    tower.at.z
                );
                if n + 1 > STONES {
                    tw.done = Some(tick);
                    println!(
                        "play: the witch's tower stands at ({:.1}, {:.1}, {:.1})",
                        tower.at.x, tower.at.y, tower.at.z
                    );
                    self.witch_mind(Mind::Roam);
                    // (first straight back from it, her side: walking off to a place past it she
                    // brushed it down in two films of four)
                    let away = (me - tower.at).with_y(0.0).normalize_or(Vec3::Z);
                    if let Some(w) = self.witch.witch.as_mut() {
                        w.goal = Some(me + away * BACK_OFF);
                    }
                }
            } else {
                // (it slid off: picked up again next)
                println!(
                    "play: the witch's piece fell off ({:.3} m off the stack's middle, {:.3} m over its top)",
                    (at - tower.at).with_y(0.0).length(),
                    at.y - tower.top()
                );
                tw.laying = Some(o);
                tw.let_go = 0;
                let rot = Quat::from_rotation_y(tower.yaw + n as f32 * STONE_TURN);
                let to = tower
                    .at
                    .with_y(tower.top() + stone_size(n)[1] / 2.0 + LAY_GAP);
                self.witch_grip(o, Some((to, rot)));
            }
            return;
        }
        // the next piece: made in her hand
        let Some(hand) = self.witch_hand() else {
            return;
        };
        let size = stone_size(n);
        let o = self.witch_make_piece(hand - Vec3::Y * 0.08, n);
        self.witch.towers[t].laying = Some(o);
        self.witch.towers[t].let_go = 0;
        let rot = Quat::from_rotation_y(tower.yaw + n as f32 * STONE_TURN);
        let to = tower.at.with_y(tower.top() + size[1] / 2.0 + LAY_GAP);
        self.witch_grip(o, Some((to, rot)));
    }

    /// Her grip on object `o`, to `to` (none: in her hand).
    fn witch_grip(&mut self, o: usize, to: Option<(Vec3, Quat)>) {
        let Some(b) = self.objs.get(o).and_then(|ob| ob.body) else {
            return;
        };
        let i = self.witch.made.iter().position(|&m| m == o);
        let n = self
            .witch
            .towers
            .iter()
            .find(|t| t.laying == Some(o))
            .map_or(0, |t| t.pieces.len());
        let size = stone_size(if i.is_some() { n } else { 0 });
        let mass = if n >= STONES {
            BONE_MASS
        } else {
            size[0] * size[1] * size[2] * STONE_DENSITY
        };
        let inertia = mass * (size[0] * size[0] + size[2] * size[2]) / 12.0;
        let inertia_t = mass * (size[1] * size[1] + size[2] * size[2]) / 12.0;
        if let Some(w) = self.witch.witch.as_mut() {
            w.grip = Some(Grip {
                body: b,
                local: Vec3::ZERO,
                mass,
                inertia,
                inertia_t,
                to,
                force: GRIP_FORCE,
                still: 0,
                stalled: 0,
                since: self.tick,
            });
        }
    }

    /// A stone (or for the top, a bone) made at `at`: a loose body of the world, hers.
    fn witch_make_piece(&mut self, at: Vec3, n: usize) -> usize {
        let size = stone_size(n);
        let half = oxijolt::Vec3::new(size[0] / 2.0, size[1] / 2.0, size[2] / 2.0);
        let (mass, colour, mat) = if n >= STONES {
            (BONE_MASS, "#d8d0b8", "wood")
        } else {
            let grey = ["#5a5853", "#4d4b47", "#66635c", "#57544e", "#4a4844"][n % 5];
            (
                size[0] * size[1] * size[2] * STONE_DENSITY,
                grey,
                "concrete",
            )
        };
        let body = Shape::new_box(half).ok().and_then(|shape| {
            self.world
                .create_body(
                    &shape,
                    &BodySettings::new_dynamic()
                        .position(v3(at))
                        .mass(mass)
                        .friction(0.9)
                        .motion_quality(MotionQuality::LinearCast),
                )
                .ok()
        });
        let o = self.add_obj(
            body,
            None,
            vec![Vis {
                kind: "box",
                dims: [half.x, half.y, half.z],
                at: Vec3::ZERO,
                rot: Quat::IDENTITY,
                colour: json!({"hex": colour}),
            }],
        );
        self.objs[o].mat = mat;
        self.witch.made.push(o);
        o
    }

    /// Seen while laying: the piece in hand let go where it is.
    fn witch_drop(&mut self, t: usize) {
        if let Some(w) = self.witch.witch.as_mut() {
            w.grip = None;
        }
        if let Some(tw) = self.witch.towers.get_mut(t) {
            if let Some(o) = tw.laying.take() {
                // (it lies where it fell, a stone like any other)
                let _ = o;
            }
            tw.let_go = 0;
        }
    }

    /// Each tick: who is near each standing tower; a tower fallen apart is someone's doing if a
    /// player was near it in the last second or a shot of theirs passed by it; then a scream is
    /// due.
    fn witch_towers_watch(&mut self) {
        if self.witch.towers.is_empty() {
            return;
        }
        let tick = self.tick;
        let second = (1.0 / DT) as u64;
        self.witch.near_towers.retain(|n| tick - n.2 <= second);
        self.witch
            .shots
            .retain(|s| ((tick - s.0) as f32 * DT) <= SHOT_SECS);
        for t in 0..self.witch.towers.len() {
            let tw = &self.witch.towers[t];
            if tw.done.is_none() || tw.fell.is_some() {
                continue;
            }
            let at = tw.at;
            for k in 0..self.players.len() {
                if let Some(p) = self.target_at(k)
                    && (p - at).with_y(0.0).length() < KNOCK_NEAR
                {
                    let id = self.players[k].id;
                    self.witch.near_towers.retain(|n| !(n.0 == t && n.1 == id));
                    self.witch.near_towers.push((t, id, tick));
                }
            }
            if !tick.is_multiple_of(3) {
                continue;
            }
            let fallen = self.witch.towers[t].pieces.iter().any(|&(o, laid)| {
                self.objs
                    .get(o)
                    .and_then(|ob| ob.body.filter(|_| ob.alive))
                    .is_none_or(|b| self.body_at(b).distance(laid) > FALLEN)
            });
            if !fallen {
                continue;
            }
            let mid = at + Vec3::Y * 0.2;
            let by_near = self
                .witch
                .near_towers
                .iter()
                .filter(|n| n.0 == t)
                .max_by_key(|n| n.2)
                .map(|n| n.1);
            let by_shot = self
                .witch
                .shots
                .iter()
                .rev()
                .find(|s| {
                    let along = (mid - s.2).dot(s.3);
                    along > 0.0 && (s.2 + s.3 * along).distance(mid) < SHOT_NEAR
                })
                .map(|s| s.1);
            let by = by_near.or(by_shot);
            self.witch.towers[t].fell = Some((tick, by));
            println!(
                "play: the witch's tower at ({:.1}, {:.1}) fell ({})",
                at.x,
                at.z,
                by.map_or("nobody's doing".to_string(), |b| format!(
                    "player {b}'s doing"
                ))
            );
            if let Some(id) = by {
                let due = tick + (SCREAM_AFTER / DT) as u64;
                self.witch.screams.push((due, id));
            }
        }
    }

    /// Screams due: from where she is (she comes for them), or if she is not here, she comes first
    /// near them, out of sight.
    fn witch_screams(&mut self) {
        let tick = self.tick;
        let due: Vec<(u64, u32)> = self
            .witch
            .screams
            .iter()
            .copied()
            .filter(|s| s.0 <= tick)
            .collect();
        if due.is_empty() {
            return;
        }
        self.witch.screams.retain(|s| s.0 > tick);
        for (_, id) in due {
            let Some(k) = self.players.iter().position(|p| p.id == id) else {
                continue;
            };
            if self.witch.witch.is_none() && self.witch_on() {
                if let Some(c) = self.target_at(k) {
                    if let Some(at) = self.witch_place_near(c, COME_FROM[0], COME_FROM[1]) {
                        let d = c - at;
                        let _ = self.witch_comes(at + Vec3::Y * 0.02, d.x.atan2(d.z));
                    }
                }
            }
            if self.witch.witch.as_ref().is_none_or(|w| w.dead.is_some()) {
                continue;
            }
            let Some(head) = self
                .witch
                .witch
                .as_ref()
                .and_then(|w| pose(&self.world, w.body.parts[h::HEAD]))
                .map(|p| p.0)
            else {
                continue;
            };
            self.event("witch_scream", head, json!({"for": id}));
            self.witch.screamed.push((tick, head));
            println!("play: the witch screams; she comes for player {id}");
            self.witch_mind(Mind::Hunt(id, tick));
            if let Some(w) = self.witch.witch.as_mut() {
                w.near = Some(id);
                // (her time starts again: she stays for this)
                w.came = tick;
            }
        }
    }

    // ------------------------------------------------------------------ the hunt, the herd

    /// Coming for player `id`: at a run, her herd cast near them and sent once she is near; her
    /// herd's bites kill (her touch only behind `PLAY_WITCH_TOUCH=1`); dead, she props them; given
    /// up after `HUNT_SECS`.
    fn witch_hunt(&mut self, me: Vec3, id: u32, since: u64) {
        let tick = self.tick;
        let k = self.players.iter().position(|p| p.id == id);
        let alive = k.is_some_and(|k| !matches!(self.players[k].mode, Mode::Dead { .. }));
        if !alive || ((tick - since) as f32 * DT) > HUNT_SECS {
            if let Some(w) = self.witch.witch.as_mut() {
                w.running = false;
            }
            // (her kill propped, if it lies near)
            match self.witch_body_to_prop(me) {
                Some(b) => {
                    self.witch_mind(Mind::Prop(b));
                    if let Some(w) = self.witch.witch.as_mut() {
                        w.prop = (0, tick);
                    }
                }
                None => self.witch_mind(Mind::Roam),
            }
            return;
        }
        let k = k.unwrap();
        let Some(them) = self.target_at(k) else {
            return;
        };
        // her herd: cast near them within her cooldown; sent when she is near or after a while
        self.witch_cast_near(them);
        let gap = (them - me).with_y(0.0).length();
        if gap < SEND_NEAR || ((tick - since) as f32 * DT) > SEND_AFTER {
            self.witch_send(id);
        }
        if let Some(w) = self.witch.witch.as_mut() {
            w.running = gap > 3.0;
            w.goal = Some(them);
            w.plan_at = w.plan_at.min(tick + 30);
        }
        self.witch_go_toward(me, if gap > 3.0 { RUN_PACE } else { PACE });
        // her touch, behind `PLAY_WITCH_TOUCH=1` only (a kill by rule, not by force: for the
        // owner, D-03): her hand or her chest within reach of them on foot. Otherwise her kills are
        // her herd's bites, and her body only pushes as any body does.
        if !touch_on() {
            return;
        }
        let on_foot = self.players[k].character.is_some();
        let hand = self.witch_hand().unwrap_or(me);
        let chest = them + Vec3::Y * 1.2;
        if on_foot && (hand.distance(chest) < TOUCH || (me - chest).length() < TOUCH) {
            println!("play: the witch's touch killed player {id}");
            let _ = self.kill(k, Cause::Creature);
            self.witch.kills.push((tick, id));
            self.event("witch_laugh", me + Vec3::Y * 0.8, json!({"near": true}));
        }
    }

    /// Her herd cast at the zombies near `them`, within her cooldown: where most of them are within
    /// `HERD_NEAR` m.
    fn witch_cast_near(&mut self, them: Vec3) {
        if !self.witch_herd_ready() {
            return;
        }
        let zs: Vec<Vec3> = self
            .zombies
            .iter()
            .filter(|z| z.brain.is_some() && !z.gibbed && !self.herd.holds(z.serial))
            .filter_map(|z| pose(&self.world, z.body.parts[h::PELVIS]).map(|p| p.0))
            .filter(|p| (*p - them).with_y(0.0).length() < HERD_NEAR)
            .collect();
        let best = zs
            .iter()
            .map(|p| {
                let n = zs
                    .iter()
                    .filter(|q| (**q - *p).with_y(0.0).length() <= herd::CIRCLE)
                    .count();
                (n, *p)
            })
            .max_by_key(|x| x.0);
        if let Some((_, p)) = best {
            self.witch_cast(p);
        }
    }

    /// Roaming: her herd cast on zombies near her, within her cooldown.
    fn witch_roam_herd(&mut self, me: Vec3) {
        if !self.witch_herd_ready() {
            return;
        }
        let near = self
            .zombies
            .iter()
            .filter(|z| z.brain.is_some() && !z.gibbed && !self.herd.holds(z.serial))
            .filter_map(|z| pose(&self.world, z.body.parts[h::PELVIS]).map(|p| p.0))
            .filter(|p| (*p - me).with_y(0.0).length() < HERD_ROAM)
            .min_by(|a, b| (*a - me).length().total_cmp(&(*b - me).length()));
        if let Some(p) = near {
            self.witch_cast(p);
        }
    }

    fn witch_herd_ready(&self) -> bool {
        let every = self.settings.ticks(settings::K::WitchHerdEvery);
        self.witch
            .witch
            .as_ref()
            .is_some_and(|w| w.herd_at.is_none_or(|t| self.tick >= t + every))
    }

    /// The herd spell, hers, at `point` (D-211's circle and its smart zombies' resistance): each
    /// taken walks to a corner near it and stands there facing in. How many she took.
    pub(crate) fn witch_cast(&mut self, point: Vec3) -> usize {
        let tick = self.tick;
        if let Some(w) = self.witch.witch.as_mut() {
            w.herd_at = Some(tick);
        }
        let mut near: Vec<(f32, usize)> = self
            .zombies
            .iter()
            .enumerate()
            .filter(|(_, z)| z.brain.is_some() && !z.gibbed)
            .filter_map(|(i, z)| {
                let (at, _) = pose(&self.world, z.body.parts[h::PELVIS])?;
                let d = (at - point).with_y(0.0).length();
                (d <= herd::CIRCLE && (at.y - point.y).abs() <= herd::CIRCLE_UP).then_some((d, i))
            })
            .collect();
        near.sort_by(|a, b| {
            a.0.total_cmp(&b.0)
                .then(self.zombies[a.1].serial.cmp(&self.zombies[b.1].serial))
        });
        let mut taken = 0;
        let mut corners = self.corners_near(point, CORNER_FAR + herd::CIRCLE);
        let mine = self.herd.size_of(herd::WITCH);
        for (_, zi) in near {
            if mine + taken >= herd::HERD_MOST {
                break;
            }
            let serial = self.zombies[zi].serial;
            if self
                .herd
                .held
                .get(&serial)
                .is_some_and(|h| h.id == herd::WITCH_ID)
            {
                continue;
            }
            let smart = self.zombies[zi].wits.is_smart();
            if smart && herd::roll(serial, tick) >= herd::SMART_TAKES {
                continue;
            }
            let Some((at, _)) = pose(&self.world, self.zombies[zi].body.parts[h::PELVIS]) else {
                continue;
            };
            // (its corner: the nearest free one, else where it stands)
            let c = corners
                .iter()
                .enumerate()
                .min_by(|a, b| a.1.0.distance(at).total_cmp(&b.1.0.distance(at)))
                .map(|(i, c)| (i, *c));
            let to = match c {
                Some((i, (spot, apex))) => {
                    corners.remove(i);
                    // (first out along its middle, then in: it comes to stand facing it)
                    let inward = (apex - spot).with_y(0.0).normalize_or_zero();
                    let pre = apex - inward * CORNER_IN;
                    self.witch.corner_of.insert(
                        serial,
                        Cornered {
                            pre: pre.with_y(at.y),
                            stand: spot.with_y(at.y),
                            apex,
                            mark: at,
                            mark_at: self.tick,
                            got: 0,
                            turned: false,
                        },
                    );
                    pre
                }
                None => at,
            };
            self.herd.held.insert(
                serial,
                Held {
                    by: herd::WITCH.to_string(),
                    id: herd::WITCH_ID,
                    since: tick,
                    smart,
                    order: Order::Go(to.with_y(at.y)),
                    slot: (mine + taken) as u32,
                    off: Vec3::ZERO,
                    // (hers are not drawn off by what they see or hear on the way to their corners)
                    wild: 0.0,
                    rolled: 0,
                    distracted: 0,
                    maul: None,
                },
            );
            if self.zombies[zi].nap.asleep {
                for &p in &self.zombies[zi].body.parts {
                    if let Ok(mut b) = self.world.body_mut(p) {
                        b.activate();
                    }
                }
                self.zombies[zi].nap.asleep = false;
            }
            taken += 1;
        }
        let from = self.witch_hand().unwrap_or(point);
        self.event(
            "herd_cast",
            point,
            json!({"by": herd::WITCH_ID, "r": herd::CIRCLE, "n": taken, "shook": 0, "from": [from.x, from.y, from.z]}),
        );
        self.witch.casts.push((tick, taken));
        if taken > 0 {
            self.herd.mark_changed();
        }
        println!("play: the witch cast her herd: {taken} zombies to the corners");
        taken
    }

    /// Each of her herd walking in to its corner: near where it walks in from, it is told the
    /// corner's own spot; one let go or sent elsewhere is forgotten.
    fn witch_corners(&mut self) {
        if self.witch.corner_of.is_empty() || !self.tick.is_multiple_of(5) {
            return;
        }
        let tick = self.tick;
        let mut gone = Vec::new();
        let mut changed = false;
        let serials: Vec<u64> = self.witch.corner_of.keys().copied().collect();
        for serial in serials {
            let c = self.witch.corner_of[&serial];
            let Some(order) = self
                .herd
                .held
                .get(&serial)
                .filter(|h| h.id == herd::WITCH_ID)
                .map(|h| h.order)
            else {
                gone.push(serial);
                continue;
            };
            let Some(at) = self
                .zombies
                .iter()
                .find(|z| z.serial == serial)
                .and_then(|z| pose(&self.world, z.body.parts[h::PELVIS]))
                .map(|p| p.0)
            else {
                gone.push(serial);
                continue;
            };
            let e = self.witch.corner_of.get_mut(&serial).unwrap();
            if (at - e.mark).with_y(0.0).length() >= crate::stuck::MOVE {
                e.mark = at;
                e.mark_at = tick;
            }
            let slow = (tick - e.mark_at) as f32 * DT > HEADWAY_IN;
            let held = self.herd.held.get_mut(&serial).unwrap();
            match order {
                Order::Go(p) if p == c.pre => {
                    if (at - c.pre).with_y(0.0).length() < WALK_IN {
                        held.order = Order::Go(c.stand);
                        changed = true;
                    } else if slow {
                        // (getting nowhere, it stands where it is: walking on the spot it would
                        // be D-61's stuck zombie)
                        held.order = Order::Go(at);
                        gone.push(serial);
                        changed = true;
                    }
                }
                Order::Go(p) if p == c.stand => {
                    if c.got == 0 && (at - c.stand).with_y(0.0).length() < CORNER_THERE {
                        e.got = tick;
                    } else if slow && c.got == 0 {
                        held.order = Order::Go(at);
                        gone.push(serial);
                        changed = true;
                    } else if c.got > 0
                        && ((tick - c.got) as f32 * DT > TURN_FOR
                            || (at - c.apex).with_y(0.0).length() < CORNER_CLOSE)
                    {
                        // (it has had its turn: it stands at its spot as it is)
                        e.turned = true;
                    }
                }
                _ => gone.push(serial),
            }
        }
        for s in gone {
            self.witch.corner_of.remove(&s);
        }
        if changed {
            self.herd.mark_changed();
        }
    }

    /// Her herd at their corners (told to stand there): each one's corner, to face it.
    pub(crate) fn witch_faces(&self) -> HashMap<u64, Vec3> {
        self.witch
            .corner_of
            .iter()
            .filter(|(s, c)| {
                self.herd
                    .held
                    .get(s)
                    .is_some_and(|h| h.id == herd::WITCH_ID && h.order == Order::Go(c.stand))
                    && !c.turned
            })
            .map(|(&s, c)| (s, c.apex))
            .collect()
    }

    /// Her herd sent at player `id`.
    pub(crate) fn witch_send(&mut self, id: u32) {
        let mut n = 0;
        for (s, h) in self.herd.held.iter_mut() {
            if h.id == herd::WITCH_ID && h.order != Order::Attack(Aim::Player(id)) {
                h.order = Order::Attack(Aim::Player(id));
                h.distracted = 0;
                n += 1;
                if let Some(at) = self
                    .zombies
                    .iter()
                    .find(|z| z.serial == *s)
                    .and_then(|z| pose(&self.world, z.body.parts[h::PELVIS]))
                {
                    self.witch.sent_from.insert(*s, at.0);
                }
            }
        }
        if n > 0 {
            self.herd.mark_changed();
            println!("play: the witch sent {n} of her herd at player {id}");
        }
    }

    /// Corners of the town's walls within `far` of `c`: (where one stands facing in, the corner's
    /// own point). A corner: two walls square to each other within `IN` m of a point on the grid,
    /// the way between them open.
    pub(crate) fn corners_near(&self, c: Vec3, far: f32) -> Vec<(Vec3, Vec3)> {
        const IN: f32 = 1.0;
        let layers = [oxijolt::ObjectLayer::NON_MOVING];
        let filter = QueryFilter::new().object_layers(&layers);
        let floor = self.floor_at(c.x, c.z, 3.0);
        let mut out: Vec<(Vec3, Vec3)> = Vec::new();
        let n = (far / CORNER_STEP).ceil() as i32;
        for i in -n..=n {
            for j in -n..=n {
                let p = c + Vec3::new(i as f32 * CORNER_STEP, 0.0, j as f32 * CORNER_STEP);
                if (p - c).with_y(0.0).length() > far {
                    continue;
                }
                let p = p.with_y(floor + 1.0);
                // (a wall square across the way only: its face's normal straight back along it)
                let hit = |d: Vec3| {
                    let ray = oxijolt::RayCast::new(v3(p), (d * IN).into());
                    self.world
                        .cast_ray(&ray, &filter)
                        .ok()
                        .flatten()
                        .filter(|h| Vec3::from(h.normal).dot(d) < -0.97)
                        .map(|h| h.fraction * IN)
                };
                // the four ways along the axes and the diagonals' turn of the town (its layouts
                // turn by quarters and eighths)
                for turn in [0.0f32, std::f32::consts::FRAC_PI_4] {
                    let ways: Vec<Vec3> = (0..4)
                        .map(|q| ahead(turn + q as f32 * std::f32::consts::FRAC_PI_2))
                        .collect();
                    let hits: Vec<Option<f32>> = ways.iter().map(|&d| hit(d)).collect();
                    for q in 0..4 {
                        let (a, b) = (q, (q + 1) % 4);
                        let (opp_a, opp_b) = ((q + 2) % 4, (q + 3) % 4);
                        if let (Some(da), Some(db)) = (hits[a], hits[b])
                            && hits[opp_a].is_none()
                            && hits[opp_b].is_none()
                            && da > 0.1
                            && db > 0.1
                        {
                            let apex = p + ways[a] * da + ways[b] * db;
                            let inward = (ways[a] + ways[b]).normalize();
                            let stand = apex - inward * CORNER_STAND;
                            // (room to walk in along the corner's middle)
                            let back = oxijolt::RayCast::new(
                                v3(apex.with_y(p.y) - inward * 0.3),
                                (-inward * CORNER_IN).into(),
                            );
                            let open = self.world.cast_ray(&back, &filter).ok().flatten().is_none();
                            if open && out.iter().all(|o| o.1.distance(apex) > 0.9) {
                                out.push((stand.with_y(floor), apex.with_y(floor)));
                            }
                        }
                    }
                }
            }
        }
        out
    }

    // ------------------------------------------------------------------ spiders, sounds

    /// Spiders within `FLEE_NEAR` m of her run from her (their `told` way); past `FLEE_FAR` they
    /// are let be.
    fn witch_spiders(&mut self) {
        if !self.tick.is_multiple_of(15) {
            return;
        }
        let Some(me) = self.witch_at() else { return };
        for s in 0..self.spiders.len() {
            let h = &self.spiders[s];
            if h.dead.is_some() {
                continue;
            }
            let at = h.spider.torso_state(&self.world).0;
            let d = (at - me).with_y(0.0);
            let serial = h.serial;
            let mine = self.witch.fled.contains(&serial);
            if d.length() < FLEE_NEAR && (h.told.is_none() || mine) {
                self.spiders[s].told = Some((d.normalize_or(Vec3::X), 1.0));
                if !mine {
                    self.witch.fled.push(serial);
                    println!("play: a spider flees the witch ({:.1} m off)", d.length());
                }
            } else if mine && d.length() > FLEE_FAR {
                self.spiders[s].told = None;
                self.witch.fled.retain(|&f| f != serial);
            }
        }
    }

    /// The spiders she sent off let be (`all`: every one).
    fn witch_let_spiders_be(&mut self, all: bool) {
        if !all {
            return;
        }
        let fled = std::mem::take(&mut self.witch.fled);
        for h in self.spiders.iter_mut() {
            if fled.contains(&h.serial) {
                h.told = None;
            }
        }
    }

    /// Her laugh now and then while anyone is within `LAUGH_NEAR` m and nobody sees her.
    fn witch_laugh(&mut self, me: Vec3, seen: bool) {
        let tick = self.tick;
        let Some(w) = self.witch.witch.as_ref() else {
            return;
        };
        if tick < w.laugh_at || seen {
            return;
        }
        let near = self
            .witch_nearest_player(me)
            .and_then(|k| self.target_at(k))
            .is_some_and(|t| (t - me).length() < LAUGH_NEAR);
        let k = self.witch.draw(tick);
        let next = tick + ((LAUGH_EVERY[0] + (LAUGH_EVERY[1] - LAUGH_EVERY[0]) * k) / DT) as u64;
        if let Some(w) = self.witch.witch.as_mut() {
            w.laugh_at = next;
        }
        if near {
            let head = me + Vec3::Y * 0.8;
            self.event_unheard("witch_laugh", head, json!({}));
            self.witch.laughs += 1;
            println!("play: the witch laughs, out of sight");
        }
    }

    // ------------------------------------------------------------------ the dead in corners

    /// A body near her to prop: one of the dead (a player's, `self.corpses`) within `PROP_NEAR` m,
    /// not one she has propped, with a corner within `PROP_DRAG` m.
    fn witch_body_to_prop(&self, me: Vec3) -> Option<BodyId> {
        self.corpses
            .iter()
            .filter(|c| c.parts.len() == h::PART_COUNT && c.spec.parts.iter().all(|p| !p.cut))
            .filter_map(|c| {
                let first = *c.parts.first()?;
                if self.witch.props.iter().any(|p| p.1 == first) {
                    return None;
                }
                let at = pose(&self.world, c.parts[h::PELVIS])?.0;
                let d = (at - me).with_y(0.0).length();
                (d < PROP_NEAR).then_some((first, d))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|x| x.0)
    }

    /// Propping body `b` (its first part): to it, her grip on its chest, dragged to the nearest
    /// corner, stood on its own motors held to a standing pose, leant face-in and let go.
    fn witch_prop(&mut self, me: Vec3, b: BodyId) {
        let tick = self.tick;
        let Some(ci) = self
            .corpses
            .iter()
            .position(|c| c.parts.first() == Some(&b))
        else {
            if let Some(w) = self.witch.witch.as_mut() {
                w.grip = None;
            }
            self.witch_mind(Mind::Roam);
            return;
        };
        let parts = self.corpses[ci].parts.clone();
        let rag = self.corpses[ci].id;
        let Some((chest, _)) = pose(&self.world, parts[h::CHEST]) else {
            return;
        };
        let (phase, began) = self.witch.witch.as_ref().map_or((0, tick), |w| w.prop);
        let set_phase = |g: &mut Game, p: u8| {
            if let Some(w) = g.witch.witch.as_mut() {
                w.prop = (p, g.tick);
            }
        };
        if ((tick - began) as f32 * DT) > 90.0 {
            // (given up)
            if let Some(w) = self.witch.witch.as_mut() {
                w.grip = None;
            }
            self.witch.props.push((tick, b, Vec3::splat(f32::NAN)));
            self.witch_mind(Mind::Roam);
            return;
        }
        match phase {
            0 => {
                // to it
                if (chest - me).with_y(0.0).length() > 1.0 {
                    if let Some(w) = self.witch.witch.as_mut() {
                        w.goal = Some(chest);
                    }
                    self.witch_go_toward(me, PACE);
                    return;
                }
                let corner = self
                    .corners_near(chest, PROP_DRAG.min(14.0))
                    .into_iter()
                    .min_by(|a, b| a.1.distance(chest).total_cmp(&b.1.distance(chest)));
                let Some((stand, apex)) = corner else {
                    self.witch.props.push((tick, b, Vec3::splat(f32::NAN)));
                    self.witch_mind(Mind::Roam);
                    return;
                };
                if let Some(w) = self.witch.witch.as_mut() {
                    w.grip = Some(Grip {
                        body: parts[h::CHEST],
                        local: Vec3::ZERO,
                        mass: 30.0,
                        inertia: 1.0,
                        inertia_t: 1.0,
                        to: None,
                        force: PROP_GRIP,
                        still: 0,
                        stalled: 0,
                        since: self.tick,
                    });
                    // (she walks to stand where the body will, it dragged behind her)
                    w.goal = Some(apex - (apex - stand).normalize_or(Vec3::X) * 1.7);
                }
                self.witch.props.push((tick, b, apex));
                set_phase(self, 1);
            }
            1 => {
                let apex = self.witch.props.last().map_or(me, |p| p.2);
                if !self.witch_go_toward(me, PACE * 0.7) {
                    return;
                }
                // there: stand it up face-in at the corner (its motors on, a standing pose held)
                let inward = (apex - me).with_y(0.0).normalize_or(Vec3::Z);
                let yaw = inward.x.atan2(inward.z);
                if let Some(w) = self.witch.witch.as_mut()
                    && let Some(g) = w.grip.as_mut()
                {
                    let place = apex - inward * 0.38 + Vec3::Y * 0.3;
                    g.to = Some((place.with_y(apex.y + 1.32), Quat::from_rotation_y(yaw)));
                    g.mass = 40.0;
                    w.cmd.heading = yaw;
                    w.cmd.speed = 0.0;
                }
                self.witch_stand_body(rag, &parts, yaw);
                set_phase(self, 2);
            }
            2 => {
                let yaw = self.witch.witch.as_ref().map_or(0.0, |w| w.cmd.heading);
                self.witch_stand_body(rag, &parts, yaw);
                if ((tick - began) as f32 * DT) >= PROP_HOLD_SECS {
                    if let Some(w) = self.witch.witch.as_mut() {
                        w.grip = None;
                    }
                    println!("play: the witch propped a body in a corner");
                    set_phase(self, 3);
                }
            }
            _ => {
                // let go: its motors hold its stand a while longer, then it is the dead again
                let yaw = self.witch.witch.as_ref().map_or(0.0, |w| w.cmd.heading);
                if ((tick - began) as f32 * DT) < 8.0 {
                    self.witch_stand_body(rag, &parts, yaw);
                    return;
                }
                self.witch_mind(Mind::Roam);
            }
        }
    }

    /// A body's motors driven to its standing pose facing `yaw` (the corpse's own motors, its
    /// strength as it had alive).
    fn witch_stand_body(&mut self, rag: oxijolt::RagdollId, parts: &[BodyId], yaw: f32) {
        let Some(c) = self.corpses.iter().find(|c| c.id == rag) else {
            return;
        };
        let s = h::State::read(&self.world, c);
        let face = Quat::from_rotation_y(yaw);
        // (upright, its arms hanging, as the lab's stand has them but straight down)
        let droop = 80f32.to_radians();
        let mut desired = vec![face; h::PART_COUNT];
        for (i, z) in [
            (h::UPPER_ARM_L, -droop),
            (h::FOREARM_L, -droop),
            (h::UPPER_ARM_R, droop),
            (h::FOREARM_R, droop),
        ] {
            desired[i] = face * Quat::from_rotation_z(z) * h::bind_rotation(i);
        }
        let _ = lab::control::drive(&mut self.world, c, &s, &desired);
        let _ = parts;
    }

    // ------------------------------------------------------------------ fire

    /// Her entry in the fire (`fire_on_flesh`): a dose of `witch_burn` times a player's lethal one
    /// kills her; she screams as she catches.
    pub(crate) fn witch_burns(&mut self, dose: f32, burning: bool, at: Vec3) {
        let tick = self.tick;
        let most = self.settings.get(settings::K::WitchBurn) * fire::PLAYER_DOSE;
        let Some(w) = self.witch.witch.as_mut() else {
            return;
        };
        if w.dead.is_some() {
            return;
        }
        if burning {
            w.alight = tick;
        }
        if burning
            && !self
                .witch
                .screamed
                .iter()
                .any(|s| s.0 >= w.came && s.0 + 600 > tick)
        {
            self.event("witch_scream", at, json!({"burning": true}));
            self.witch.screamed.push((tick, at));
        }
        if dose < most {
            return;
        }
        let w = self.witch.witch.as_mut().unwrap();
        w.dead = Some(tick);
        w.grip = None;
        let _ = self
            .world
            .ragdoll_mut(w.body.id)
            .map(|mut r| r.stop_motors());
        let secs = (tick - w.came) as f32 * DT;
        self.witch.burnt = Some((tick, dose));
        if let Some(v) = self.witch.visits.last_mut() {
            v.1 = Some(tick);
        }
        println!("play: the witch burnt to death (a dose of {dose:.0}) {secs:.1} s after she came");
        self.event("witch_scream", at, json!({"dying": true}));
        self.event("burnt", at, json!({"what": "witch"}));
        self.witch_let_spiders_be(true);
        self.witch.dead_body = Some((0, tick));
    }

    /// Her dead body: it lies `DEAD_LIES` s, then goes.
    fn witch_dead_body(&mut self) {
        let Some((_, since)) = self.witch.dead_body else {
            return;
        };
        if ((self.tick - since) as f32 * DT) < DEAD_LIES {
            return;
        }
        self.witch.dead_body = None;
        if self.witch.witch.as_ref().is_some_and(|w| w.dead.is_some()) {
            let w = self.witch.witch.take().unwrap();
            for &o in &w.objs {
                self.remove_obj(o);
            }
            let _ = self.world.remove_ragdoll(w.body.id);
            self.witch.next_look = self.tick + (COME_EVERY / DT) as u64;
        }
    }

    /// For tests and pictures: a tower to lay at `at` (on the ground there), her mind on it now.
    pub(crate) fn witch_lay_tower(&mut self, at: Vec3) -> usize {
        let at = at.with_y(self.floor_at(at.x, at.z, 2.0));
        let yaw = self.witch.draw(self.tick) * std::f32::consts::TAU;
        self.witch.towers.push(Tower {
            at,
            yaw,
            pieces: Vec::new(),
            done: None,
            fell: None,
            laying: None,
            let_go: 0,
        });
        let t = self.witch.towers.len() - 1;
        self.witch_mind(Mind::Build(t));
        t
    }

    /// For pictures: `PLAY_WITCH=x,z[,secs[,yaw]]` brings her there `secs` s in (3 unless said) once
    /// a player is in (her clock and score waived); `PLAY_WITCH_TOWER=x,z` has her lay a tower there
    /// first; `PLAY_WITCH_HERD=x,z[,n]` sets down n city zombies there for her to herd.
    pub(crate) fn witch_demo(&mut self) {
        if self.witch.demo || self.players.is_empty() || self.tick % 30 != 0 {
            return;
        }
        let Ok(spec) = std::env::var("PLAY_WITCH") else {
            return;
        };
        let v: Vec<f32> = spec
            .split(',')
            .filter_map(|x| x.trim().parse().ok())
            .collect();
        let (Some(&x), Some(&z)) = (v.first(), v.get(1)) else {
            return;
        };
        if (self.tick as f32) < v.get(2).copied().unwrap_or(3.0) / DT {
            return;
        }
        self.witch.demo = true;
        self.witch.on = Some(true);
        let at = Vec3::new(x, 0.0, z);
        let at = at.with_y(self.floor_at(x, z, 3.0) + 0.02);
        if let Err(e) = self.witch_comes(at, v.get(3).copied().unwrap_or(0.0)) {
            eprintln!("play: PLAY_WITCH: {e}");
            return;
        }
        let pair = |name: &str| -> Option<Vec<f32>> {
            let v: Vec<f32> = std::env::var(name)
                .ok()?
                .split(',')
                .filter_map(|x| x.trim().parse().ok())
                .collect();
            (v.len() >= 2).then_some(v)
        };
        if let Some(t) = pair("PLAY_WITCH_TOWER") {
            let tw = self.witch_lay_tower(Vec3::new(t[0], 0.0, t[1]));
            println!(
                "play: PLAY_WITCH_TOWER: tower {tw} at ({:.1}, {:.1})",
                t[0], t[1]
            );
        }
        // (`PLAY_WITCH_HERD=x,z[,n]`: n city zombies there, n 4 unless said, for her to herd)
        if let Some(hd) = pair("PLAY_WITCH_HERD") {
            let c = Vec3::new(hd[0], 0.0, hd[1]);
            let n = hd.get(2).copied().unwrap_or(4.0) as u32;
            for i in 0..n {
                let p = c + herd::spiral(i, 0.95);
                let p = p.with_y(self.floor_at(p.x, p.z, 3.0) + 0.03);
                let _ = self.spawn_zombie_as(0, i as usize, Variant::default(), false, p, 0.0);
            }
            println!(
                "play: PLAY_WITCH_HERD: {n} zombies about ({:.1}, {:.1})",
                c.x, c.z
            );
        }
    }
}
