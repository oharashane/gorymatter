//! A berserk spider tears the door off a car to get at whoever sits by it (D-208; the owner,
//! 2026-11-27: "it would be cool if the spider just rips apart the car driven by players: rips the
//! door off, rips the roof off if needed, rips anything to get to the player").
//!
//! A car's door is a panel latched shut and hung on a hinge (`gmat::vehicle`): its latch lets go
//! when it carries more than its rating, and the hinge tears when it carries more than the door's
//! `breaks` (N) or, against its stop, more than its twist (N·m). Nothing here takes a door off: the
//! spider grips it with a foot (D-187's gripping feet) and pulls with that leg's motors, braced on
//! its other feet, and the latch and the hinge judge what they carry as they do in a crash.
//!
//! - **What it goes for** (`tear_way`): at a car going slower than `SLOW` with someone in it and no
//!   way in near them yet (no broken window, no open doorway), the door nearest them still hanging.
//!   A hull car's doors are its hull's (the cyber truck, D-52: never tried). A door that held
//!   `TRIES` pulls is given up, and it goes for the roof at once (`rip`); on top of the car it goes
//!   for the roof as before.
//! - **Stand** (`Phase::Stand`): out from the door, turned by its walk to face the car.
//! - **Grip** (`Phase::Grip`): poised (`poise`), its body moved by its legs until the nearer front
//!   foot reaches the door where it hangs now (shut, or swung: its latch often gives to the first
//!   knock), that foot swung onto it and gripping it.
//! - **Pull** (`Phase::Pull`): each foot gripping the door aimed `PULL_IN` m toward its hip (out from the car and along
//!   toward the hinge: the way the door swings, and past its stop the way that wrenches it) while its
//!   body backs `BACK` m away on its other feet. The latch gives, the door swings to its stop, the
//!   hinge tears. Before the pull the other front foot is swung onto the door too if it reaches
//!   (the owner, 2026-11-28, "yes" to both front feet); `HAUL_AFTER` s into the pull its body is
//!   walked back out from the car with those legs left to straighten (the haul). Its grip broken or `PULL_MOST` s gone, it grips again.
//! - **Two feet on a door that holds** (D-208's eighth addition, `tear_add`): `ADD_AFTER` s into a
//!   one-foot pull with the door still on, the first foot held where it grips, its body closes in
//!   until the door is on its middle line ahead, the other front foot's hip is let in (D-209's
//!   addition) and that foot swung onto the door's nearer face; then both pull. One grip holds 49 kN
//!   and the caged police car's hinge is judged by its force alone, 52.8 kN; a truck's by its twist.
//!   On the way to its stand it steps out from the car first and turns by one side when the way is
//!   behind it.
//! - **High doors** (D-208's third addition): a truck's door stands higher than its hips, and a leg
//!   cannot set a foot close in and high, so the grip goes low on it (`GRIP_OVER`, `GRIP_EDGE`), it
//!   stands further out (`REACH_HIGH`) and taller (`RISE_MOST`), and pulls down as well as out
//!   (`PULL_DOWN`); a door on the far side of a long car is walked to round its nearer end
//!   (`round_end`). The pry (`PLAY_SPIDER_TEAR_TWO=3`, a foot on the body behind the door pushing
//!   while the other pulls) is built and off.
//! - **Let go** (`Phase::Let`): the door off, held a moment, dropped; the doorway is then an opening
//!   like a broken window's (`doorways`) and its head goes in as through one (`rage`).

use super::*;

/// A door within this of the head of whoever sits inside (m) is theirs; the car slower than `SLOW`
/// m/s for it to begin, and left alone again faster than `FAST`.
const DOOR_NEAR: f32 = 2.0;
const SLOW: f32 = 1.5;
const FAST: f32 = 4.0;
/// Where it grips: this share of the door's half length from its middle toward its free edge, this
/// share of its half height up, `GRIP_IN` m into its face (so the foot meets it).
const GRIP_ALONG: f32 = 0.7;
const GRIP_UP: f32 = 0.3;
const GRIP_IN: f32 = 0.02;
/// No higher than this over its hips (m), no lower than this over the door's bottom edge (m)
/// (D-208's third addition).
const GRIP_OVER: f32 = 0.15;
const GRIP_EDGE: f32 = 0.08;
/// A door whose low grip is still over `GRIP_OVER` over its hips: it stands taller on its legs to
/// bring its hips up to it, by `RISE_MOST` m at most.
const RISE_MOST: f32 = 0.6;
/// The pry (`PLAY_SPIDER_TEAR_TWO=3`): it stands along the car so that its front foot on the hinge
/// side reaches the door's free edge (`PRY_GRIP` of its half length from its middle) and the other
/// front foot the body `PRY_BEHIND` m behind that edge; that foot set there pushes `PRY_PRESS` m
/// into the car while the first pulls.
const PRY_GRIP: f32 = 0.8;
const PRY_BEHIND: f32 = 0.45;
const PRY_PRESS: f32 = 0.4;
/// Where it stands: its middle `STAND_OUT` m out from the door's middle; within `STAND_NEAR` m of there (or after `GO_MOST` s) it is poised.
const STAND_OUT: f32 = 2.7;
/// There it turns to face the car (its facing's share along the way in at least `FACING`), walking
/// at `TURN_SPEED` of its top speed.
const FACING: f32 = 0.92;
const TURN_SPEED: f32 = 0.12;
const STAND_NEAR: f32 = 0.7;
const GO_MOST: f32 = 10.0;
/// Walking to its stand on the door's side: nearer the hull than `CLEAR_NEAR` m it steps straight
/// out first; more than `CLEAR_ALONG` m along the car from its stand it walks `CLEAR_OUT` m further
/// out than it (D-208's eighth addition, as `rage`'s walk round to an opening).
const CLEAR_NEAR: f32 = 1.2;
const CLEAR_ALONG: f32 = 0.8;
const CLEAR_OUT: f32 = 1.2;
/// Its way more than this far behind it (the cosine of the angle off its facing), the way it is
/// told is `BEHIND_TURN` rad off its facing on the way's side, so it turns by one side.
const BEHIND_DOT: f32 = -0.3;
const BEHIND_TURN: f32 = 1.75;
/// Its walk to a door on the car's far side may take this long (s), round the car's nearer end
/// (`round_end`), out `END_CLEAR` m from its plan.
const GO_MOST_FAR: f32 = 30.0;
const END_CLEAR: f32 = 2.2;
/// Poised at the door, its body is moved until the nearer front foot's comfortable place is within
/// `REACH_OK` m of the door (`SQUARE` s at most); then that foot is drawn back `READY_BACK` m and up
/// `READY_UP` m over `READY_TIME` s, clear of the car it walked up against, and swung onto the door
/// (lifted `SWING_LIFT` m, over `SWING_TIME` s); not gripping the door `GRIP_WAIT` s after it lands,
/// it swings again; after `SWINGS` swings or `GRIP_MOST` s the try is over.
const REACH_OK: f32 = 0.3;
/// Its comfortable reach at the door's height, as a share of its rest foot's; a foot that lands
/// short has its aim carried past by `FEEL` of its miss a second, `FEEL_MOST` m at most.
const REACH_SHARE: f32 = 0.9;
/// For a grip over its hips, that share more by `REACH_HIGH` a metre over `REACH_FROM`, `REACH_HIGH_MOST` at
/// most (D-187: a leg reaches 1.8 to 2.4 m out at its hip's height, 2.0 to 2.4 m 0.5 m over it).
const REACH_HIGH: f32 = 0.8;
/// (from this over its hips, m: a car's door, gripped about level with them, is reached as before)
const REACH_FROM: f32 = 0.1;
const REACH_HIGH_MOST: f32 = 1.2;
const FEEL: f32 = 3.0;
const FEEL_MOST: f32 = 0.5;
const SQUARE: f32 = 2.5;
const READY_BACK: f32 = 0.4;
const READY_UP: f32 = 0.45;
const READY_TIME: f32 = 0.6;
const SWING_LIFT: f32 = 0.15;
const SWING_TIME: f32 = 0.8;
const GRIP_WAIT: f32 = 1.5;
/// The foot takes hold only within this of the door's face (m).
const AT_DOOR: f32 = 0.12;
const SWINGS: u32 = 3;
const GRIP_MOST: f32 = 16.0;
/// The pull: the foot drawn this far toward its hip and up (m) over `PULL_RAMP` s, its body backed
/// `BACK` m away; `PULL_MOST` s a pull, `TRIES` pulls, `TEAR_MOST` s all told. Aimed 2.2 m in, about
/// as far as its hip and past where the foot can go with the door at its stop, so its motors pull
/// as hard as they are the whole pull (D-208's fourth addition; was 1.1 m: the foot came near its
/// aim with the door at its stop and the police car's hinge then carried 14 to 22 kN of its 52.8
/// steadily; `TEARK_PULL_IN=1.1` in a test for the pull as before).
const PULL_IN: f32 = 2.2;
const PULL_UP: f32 = 0.1;
/// On a high door (its grip set low, D-208's third addition), the foot drawn this far down instead,
/// and, a door judged high when the pull began, `PULL_IN_HIGH` m in as before D-208's fourth
/// addition: aimed `PULL_IN` in with the pull down as it was, the pickup's door came off in 0 of 5
/// starts against 2 of 5, the van's 1 against 2 (the down pull's wrench on the free edge lost).
const PULL_DOWN: f32 = 0.8;
const PULL_IN_HIGH: f32 = 1.1;
const PULL_RAMP: f32 = 0.8;
const BACK: f32 = 0.5;
const PULL_MOST: f32 = 6.0;
const PULL_MOST_HAUL: f32 = 9.0;
/// The second front foot goes onto the door too when the door is within this of where it stands
/// easily (m). `HAUL_AFTER` s into a pull its body is walked back `HAUL` m out from the car at
/// `HAUL_SPEED` m/s, its feet on the door kept, their legs left to straighten.
const SECOND_REACH: f32 = 0.7;
/// The quartering stand: turned this far (rad) off the way in, the door's middle at `QUARTER_AT`
/// in its own frame (m: 28 degrees off its side, 1.6 m out from its front hips).
const QUARTER: f32 = 1.05;
const QUARTER_AT: [f32; 3] = [1.74, 0.0, 0.95];
const HAUL_AFTER: f32 = 2.0;
const HAUL: f32 = 1.6;
const HAUL_SPEED: f32 = 0.5;
const TRIES: u32 = 3;
const TEAR_MOST: f32 = 45.0;
/// A door that still holds `ADD_AFTER` s into a one-foot pull, the first foot gripping it: the
/// other front foot is swung onto it as well, its hip let in past its travel toward the middle line
/// (`moves::FRONT_IN`, D-209's addition: the front legs can meet), onto the face of the door that
/// faces that hip, `ADD_ALONG` of its half length from its middle toward its free edge, at the first
/// grip's height; `ADD_SWINGS` swings at most; once it grips, the pull runs `ADD_PULL` s more,
/// both legs drawn the first leg's way (D-208's eighth addition: one grip lets go past `GRIP` times
/// its weight, 49 kN, and the caged police car's hinge is judged by its force alone, 52.8 kN).
const ADD_AFTER: f32 = 1.5;
const ADD_ALONG: f32 = 0.5;
const ADD_SWINGS: u32 = 2;
const ADD_PULL: f32 = 6.0;
/// While that foot is swung, the first held where it grips, its body closes in on its legs until
/// the spot is `ADD_REACH` m out from that foot's hip, `ADD_CLOSE` m at most.
const ADD_REACH: f32 = 1.7;
const ADD_CLOSE: f32 = 1.4;
const ADD_AHEAD: f32 = 1.9;
/// The door off, it holds it `LET_AFTER` s, then lets go and sets its foot down over `LET_TIME` s.
const LET_AFTER: f32 = 0.5;
const LET_TIME: f32 = 0.7;
/// A door swung further than this (rad) leaves its doorway open.
const AJAR: f32 = 0.9;

/// A tear's number, or a test's own (`TEARK_<NAME>`, tests only: the measures try several in one
/// build).
pub(crate) fn knob(name: &str, d: f32) -> f32 {
    if cfg!(test) {
        std::env::var(format!("TEARK_{name}"))
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(d)
    } else {
        d
    }
}

/// Both front feet and the haul (D-208's addition; the owner, 2026-11-28, "yes" to both front
/// feet): `PLAY_SPIDER_TEAR_TWO=1`. Off: measured, it took fewer doors off than one foot's pull.
fn two_mode() -> u8 {
    static T: std::sync::OnceLock<u8> = std::sync::OnceLock::new();
    *T.get_or_init(|| {
        std::env::var("PLAY_SPIDER_TEAR_TWO")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(0)
    })
}

/// The grip set low on a high door (D-208's third addition): `PLAY_SPIDER_TEAR_LOW=0` for the
/// grip at `GRIP_UP` on every door as before.
fn lowered() -> bool {
    static T: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *T.get_or_init(|| std::env::var("PLAY_SPIDER_TEAR_LOW").map_or(true, |v| v.trim() != "0"))
}

/// The second foot swung after a first that gripped in its own swing (D-208's third addition):
/// `PLAY_SPIDER_TEAR_SECOND=0` for the count as it was (only with `PLAY_SPIDER_TEAR_TWO` set).
fn fixed_second() -> bool {
    static T: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *T.get_or_init(|| std::env::var("PLAY_SPIDER_TEAR_SECOND").map_or(true, |v| v.trim() != "0"))
}

/// Round a long car's end to a door on its far side (D-208's third addition):
/// `PLAY_SPIDER_TEAR_ROUND=0` for the walk straight at the door's side as before.
fn round_ends() -> bool {
    static T: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *T.get_or_init(|| std::env::var("PLAY_SPIDER_TEAR_ROUND").map_or(true, |v| v.trim() != "0"))
}

/// A foot swung onto the door takes hold of the door among what it touches (D-208's fourth
/// addition): `PLAY_SPIDER_TEAR_TAKE=0` for what it presses into deepest, as before (on the sedan
/// that was often its floor pan, 6.6 cm behind the door's skin).
fn takes_door() -> bool {
    static T: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *T.get_or_init(|| std::env::var("PLAY_SPIDER_TEAR_TAKE").map_or(true, |v| v.trim() != "0"))
}

/// The other front foot added to a door that held one leg's pull (D-208's eighth addition):
/// `PLAY_SPIDER_TEAR_ADD=0` for one foot's pull as before.
fn adds_second() -> bool {
    static T: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *T.get_or_init(|| std::env::var("PLAY_SPIDER_TEAR_ADD").map_or(true, |v| v.trim() != "0"))
        && knob("ADD", 1.0) > 0.5
}

/// `PLAY_SPIDER_TEAR_TWO=1`: both front feet and the haul.
fn two_feet() -> bool {
    two_mode() == 1
}

/// `PLAY_SPIDER_TEAR_TWO=2`: the quartering stand (D-208's second addition): turned `QUARTER` rad
/// off the way in, so the door stands at its front quarter where the first and second legs of one
/// side both reach it (their swings overlap between about 24 and 32 degrees off its side), those
/// two the feet for the door.
fn quartering() -> bool {
    two_mode() == 2
}

/// `PLAY_SPIDER_TEAR_TWO=3`: the pry (D-208's third addition): one front foot grips the door's
/// free edge and pulls while the other pushes on the car's body just behind it, a lever about the
/// hinge line with the car itself for the fulcrum, not the ground under its feet.
fn prying() -> bool {
    two_mode() == 3
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Phase {
    Stand,
    Grip,
    Pull,
    Let,
}

/// A door being torn off: the car and the door (the panel's index), the phase and since when, the
/// legs gripping it and where each foot was when the pull began (its own frame), how many pulls, when it began.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Tear {
    pub(crate) car: usize,
    pub(crate) panel: usize,
    pub(crate) phase: Phase,
    pub(crate) since: u64,
    pub(crate) legs: [bool; lab::spider::LEGS],
    pub(crate) from: [Vec3; lab::spider::LEGS],
    pub(crate) swung: Option<(u64, usize)>,
    pub(crate) swings: u32,
    pub(crate) stepped: bool,
    pub(crate) second_done: bool,
    pub(crate) pair: [usize; 2],
    pub(crate) back: Vec3,
    pub(crate) tries: u32,
    pub(crate) began: u64,
    pub(crate) note: Torn,
    /// Whether the door was on the car's far side from it when it went for it.
    pub(crate) far: bool,
    /// Its height when it was poised at the door (to stand taller from, D-208's third addition).
    pub(crate) rise_from: f32,
    /// The pry: the foot set on the body behind the door, where (a hold), and whether it is there.
    pub(crate) brace: Option<(usize, Option<BodyId>, Vec3, bool)>,
    /// Whether the door was gripped low as a high door when this pull began: its aim in is then
    /// `PULL_IN_HIGH` (D-208's fourth addition).
    pub(crate) high_pull: bool,
    /// The other front foot added to a door that held one leg's pull (D-208's eighth addition):
    /// when it was raised, which leg, whether it has been swung, how many swings, and since when
    /// it holds the door (s into the pull).
    pub(crate) added: Option<(u64, usize, bool)>,
    pub(crate) added_swings: u32,
    pub(crate) added_at: Option<f32>,
}

/// What a tear came to, for a measure: the door's ratings (its latch N, its hinge N and N·m), the
/// most each carried while it pulled, the most its gripping foot's grip carried (N), when the latch
/// gave and when the door came off (s from the beginning), how many pulls.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Torn {
    pub(crate) rating: (f32, f32, f32),
    pub(crate) most: (f32, f32, f32),
    pub(crate) grip: f32,
    pub(crate) unlatched: Option<f32>,
    pub(crate) off: Option<f32>,
    pub(crate) secs: f32,
    pub(crate) tries: u32,
    /// How many feet pulled on it when it came off (D-208's eighth addition: 2 once the other
    /// front foot took hold too).
    pub(crate) feet: u32,
}

/// A door as it hangs now: its body, its middle, its outward way, the way from its hinge to its
/// free edge and its up (the world), its half length that way and half height.
pub(crate) struct Door {
    pub(crate) body: BodyId,
    pub(crate) c: Vec3,
    pub(crate) n: Vec3,
    pub(crate) free: Vec3,
    pub(crate) up: Vec3,
    pub(crate) half_thin: f32,
    pub(crate) half_free: f32,
    pub(crate) half_up: f32,
}

impl Game {
    /// Car `slot`'s door nearest `near` still hanging (a hinged panel whose id begins `door`), within
    /// `DOOR_NEAR` of it.
    pub(crate) fn car_door(&self, slot: usize, near: Vec3) -> Option<usize> {
        let v = &self.vehs[slot];
        v.built
            .panels
            .iter()
            .enumerate()
            .filter(|(_, p)| p.id.starts_with("door") && p.weld.is_some())
            .filter(|(_, p)| {
                v.file
                    .panels
                    .iter()
                    .any(|s| s.id == p.id && s.hinge.is_some())
            })
            .filter_map(|(k, p)| pose(&self.world, p.body).map(|(c, _)| (k, c.distance(near))))
            .filter(|(_, d)| *d < DOOR_NEAR)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(k, _)| k)
    }

    /// Car `slot`'s door `panel` as it hangs now.
    pub(crate) fn door(&self, slot: usize, panel: usize) -> Option<Door> {
        let v = &self.vehs[slot];
        let p = v.built.panels.get(panel)?;
        let spec = v.file.panels.iter().find(|s| s.id == p.id)?;
        let hinge = spec.hinge.as_ref()?;
        let (c, r) = pose(&self.world, p.body)?;
        let half = Vec3::from(spec.size) / 2.0;
        let axis = Vec3::from(hinge.axis).normalize_or(Vec3::Y);
        let off = Vec3::from(hinge.at) - Vec3::from(spec.at);
        let free = -(off - axis * off.dot(axis)).normalize_or(Vec3::Z);
        // (its thin way, out from the car as built: its place against the car's middle)
        let thin = axis.cross(free).normalize_or(Vec3::X);
        let thin = if thin.dot(Vec3::from(spec.at)) < 0.0 {
            -thin
        } else {
            thin
        };
        Some(Door {
            body: p.body,
            c,
            n: r * thin,
            free: r * free,
            up: r * axis,
            half_thin: half.dot(thin.abs()),
            half_free: half.dot(free.abs()),
            half_up: half.dot(axis.abs()),
        })
    }

    /// Car `slot`'s doorways left open: each door torn off (or swung further than `AJAR`), as the
    /// opening a broken pane leaves (`windows::Pane`, not whole): the door's place and its glass's
    /// over it, in the car's frame as built.
    pub(crate) fn doorways(&self, slot: usize) -> Vec<crate::windows::Pane> {
        let v = &self.vehs[slot];
        let Some((cp, cr)) = pose(&self.world, v.built.chassis) else {
            return Vec::new();
        };
        if v.file.chassis.hull.is_some() {
            return Vec::new();
        }
        let mut out = Vec::new();
        for (i, p) in v.built.panels.iter().enumerate() {
            if !p.id.starts_with("door") {
                continue;
            }
            let Some(spec) = v.file.panels.iter().find(|s| s.id == p.id) else {
                continue;
            };
            if spec.hinge.is_none() {
                continue;
            }
            let open = p.weld.is_none()
                || p.hinge_angle(&self.world)
                    .is_some_and(|a| a.abs() > knob("AJAR", AJAR));
            if !open {
                continue;
            }
            // (the door and whatever glass it carried: their box in the car's frame)
            let (mut lo, mut hi) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
            for s in v
                .file
                .panels
                .iter()
                .filter(|s| s.id == p.id || s.on.as_deref() == Some(p.id.as_str()))
            {
                let (at, half) = (Vec3::from(s.at), Vec3::from(s.size) / 2.0);
                lo = lo.min(at - half);
                hi = hi.max(at + half);
            }
            let (mid, half) = ((lo + hi) / 2.0, (hi - lo) / 2.0);
            let at = Vec3::from(spec.at);
            // (across the car or along it: the way it faces is the thin way of the door)
            let size = Vec3::from(spec.size);
            let (n, u, c) = if size.x <= size.z {
                (
                    Vec3::X * at.x.signum(),
                    Vec3::Z * half.z,
                    Vec3::new(at.x, mid.y, mid.z),
                )
            } else {
                (
                    Vec3::Z * at.z.signum(),
                    Vec3::X * half.x,
                    Vec3::new(mid.x, mid.y, at.z),
                )
            };
            out.push(crate::windows::Pane {
                glass: crate::windows::Glass::Panel(i),
                c: cp + cr * c,
                n: cr * n,
                u: cr * u,
                v: cr * Vec3::Y * half.y,
                // (no thickness: what marks an open doorway, `rage::reach_poised`)
                thick: 0.0,
                whole: false,
                blows: 0,
            });
        }
        out
    }

    /// Spider `i` at `pos`, berserk at car `slot` with someone in it whose head is at `head`: its
    /// tearing of the door by them, the way it walks and how fast; none when there is no door to
    /// tear (a way in is open, none hangs by them, it held) or the tear is over, and it goes on at
    /// the car as before.
    pub(crate) fn tear_way(
        &mut self,
        i: usize,
        slot: usize,
        pos: Vec3,
        head: Vec3,
    ) -> Option<(Vec3, f32)> {
        let tick = self.tick;
        if !self.den.tune.tear || self.vehs[slot].file.chassis.hull.is_some() {
            return None;
        }
        let speed = self.car_box(slot)?.2.with_y(0.0).length();
        let mut tear = match self.spiders[i].rage.tear {
            Some(t) if t.car == slot => t,
            _ => {
                if speed > knob("SLOW", SLOW) {
                    return None;
                }
                // (a way in already: a broken pane or an open doorway near them)
                let near = crate::rage::STRIKE_NEAR;
                if self
                    .panes(slot)
                    .into_iter()
                    .chain(self.doorways(slot))
                    .any(|p| !p.whole && p.c.distance(head) < near)
                {
                    return None;
                }
                let panel = self.car_door(slot, head)?;
                if self.spiders[i].rage.tear_done.contains(&(slot, panel)) {
                    return None;
                }
                let p = &self.vehs[slot].built.panels[panel];
                let rating = (p.latch_load().map_or(0.0, |l| l.1), p.breaks, p.twist);
                let id = p.id.clone();
                let t = Tear {
                    car: slot,
                    panel,
                    phase: Phase::Stand,
                    since: tick,
                    legs: [false; lab::spider::LEGS],
                    from: [Vec3::ZERO; lab::spider::LEGS],
                    swung: None,
                    swings: 0,
                    stepped: false,
                    second_done: false,
                    pair: [0, 4],
                    back: Vec3::ZERO,
                    tries: 0,
                    began: tick,
                    rise_from: pos.y,
                    brace: None,
                    high_pull: false,
                    added: None,
                    added_swings: 0,
                    added_at: None,
                    far: self.door(slot, panel).is_some_and(|d| {
                        (pos - d.c).dot(d.n.with_y(0.0).normalize_or_zero()) < 0.0
                    }),
                    note: Torn {
                        rating,
                        ..Torn::default()
                    },
                };
                if self.spiders[i].poise.is_some() {
                    self.poise_end(i);
                }
                self.spiders[i].rage.reach_in = None;
                self.spiders[i].rage.tear = Some(t);
                println!(
                    "play: a spider went for a door of a {} ({})",
                    self.vehs[slot].model, id
                );
                t
            }
        };
        let elapsed = (tick - tear.since) as f32 * DT;
        let all = (tick - tear.began) as f32 * DT;
        let on = self.vehs[slot].built.panels[tear.panel].weld.is_some();
        if !on && tear.phase != Phase::Let {
            tear.note.off = Some(all);
            tear.note.tries = tear.tries;
            tear.note.feet = if tear.phase == Phase::Pull {
                tear.legs.iter().filter(|g| **g).count() as u32
            } else {
                0
            };
            println!(
                "play: a spider tore a door off a {}: its latch carried {:.1} of {:.1} kN, its hinge {:.1} of {:.1} kN and {:.1} of {:.1} kN·m at most, {:.1} s after it went for it, {} pulls",
                self.vehs[slot].model,
                tear.note.most.0 / 1000.0,
                tear.note.rating.0 / 1000.0,
                tear.note.most.1 / 1000.0,
                tear.note.rating.1 / 1000.0,
                tear.note.most.2 / 1000.0,
                tear.note.rating.2 / 1000.0,
                all,
                tear.tries
            );
            tear.phase = Phase::Let;
            tear.since = tick;
            self.spiders[i].rage.tear = Some(tear);
            return Some((Vec3::ZERO, 0.0));
        }
        if tear.phase != Phase::Let && (all > knob("MOST", TEAR_MOST) || speed > FAST) {
            self.tear_end(i, tear, speed <= FAST);
            return None;
        }
        let Some(d) = self.door(slot, tear.panel) else {
            self.tear_end(i, tear, true);
            return None;
        };
        // (where it stands: square to the car's side as the door was built, toward the hinge, its
        // free-side front leg's foot on the grip point)
        let (_, cr) = pose(&self.world, self.vehs[slot].built.chassis)?;
        let (closed_n, free_closed) = {
            let v = &self.vehs[slot];
            let spec = v
                .file
                .panels
                .iter()
                .find(|s| s.id == v.built.panels[tear.panel].id)?;
            let size = Vec3::from(spec.size);
            let n = if size.x <= size.z {
                cr * Vec3::X * spec.at[0].signum()
            } else {
                cr * Vec3::Z * spec.at[2].signum()
            };
            // (from its hinge toward its free edge, shut)
            let free = spec.hinge.as_ref().map_or(Vec3::ZERO, |h| {
                let axis = Vec3::from(h.axis).normalize_or(Vec3::Y);
                let off = Vec3::from(spec.at) - Vec3::from(h.at);
                cr * (off - axis * off.dot(axis)).normalize_or_zero()
            });
            (n, free)
        };
        let inward = -closed_n.with_y(0.0).normalize_or(-closed_n);
        let rot = Quat::from_rotation_y(inward.x.atan2(inward.z));
        // (standing taller at a high door: its hips brought up toward its low grip)
        let rise = if lowered() {
            let bottom = d.c.y - d.half_up * d.up.y.abs();
            (bottom + knob("GRIP_EDGE", GRIP_EDGE) - knob("GRIP_OVER", GRIP_OVER) - tear.rise_from)
                .clamp(0.0, knob("RISE_MOST", RISE_MOST))
        } else {
            0.0
        };
        // (its hips' height: its body's now; `TEARK_STEADY=1` in a test for where it stood when it
        // was poised and its rise, measured fewer doors off on the trucks, 11 of 30 against 13)
        let hips = if knob("STEADY", 0.0) > 0.5 {
            tear.rise_from + rise
        } else {
            pos.y
        };
        // (its height on the door: `GRIP_UP` of its half height up, but no higher than `GRIP_OVER`
        // over its hips, and no lower than `GRIP_EDGE` over the door's bottom edge: a truck's door
        // stands higher than a car's, and its legs cannot set a foot close in and high, D-187)
        let up_share = {
            let d_up = d.up.y.abs().max(0.3);
            let most = (hips + knob("GRIP_OVER", GRIP_OVER) - d.c.y) / (d.half_up * d_up);
            let least = -1.0 + knob("GRIP_EDGE", GRIP_EDGE) / d.half_up;
            let up = knob("GRIP_UP", GRIP_UP);
            if lowered() {
                up.min(most).max(least)
            } else {
                up
            }
        };
        let grip = d.c
            + d.n * (d.half_thin - GRIP_IN)
            + d.free
                * d.half_free
                * if prying() {
                    knob("PRY_GRIP", PRY_GRIP)
                } else {
                    knob("GRIP_ALONG", GRIP_ALONG)
                }
            + d.up * d.half_up * up_share;
        let b = self.spiders[i].spider.build;
        match tear.phase {
            Phase::Stand => {
                self.spiders[i].climb.sticky = false;
                // (quartering: the door at its front left quarter, `QUARTER_AT` from its middle in
                // its own frame; else square on, out from the door)
                let (heading, stand) = if quartering() {
                    let heading = Quat::from_rotation_y(-knob("QUARTER", QUARTER)) * inward;
                    let rot = Quat::from_rotation_y(heading.x.atan2(heading.z));
                    (heading, (d.c - rot * Vec3::from(QUARTER_AT)).with_y(pos.y))
                } else if prying() {
                    // (along the car toward the free edge: between its front feet the edge, the
                    // first on the door, the other on the body behind it)
                    let mid = d.half_free * knob("PRY_GRIP", PRY_GRIP)
                        + 0.5
                            * (knob("PRY_BEHIND", PRY_BEHIND)
                                + d.half_free * (1.0 - knob("PRY_GRIP", PRY_GRIP)));
                    (
                        inward,
                        (d.c + free_closed * mid + closed_n * knob("STAND_OUT", STAND_OUT))
                            .with_y(pos.y),
                    )
                } else {
                    (
                        inward,
                        (d.c + closed_n * knob("STAND_OUT", STAND_OUT)).with_y(pos.y),
                    )
                };
                tear.pair = if quartering() { [0, 1] } else { [0, 4] };
                tear.brace = None;
                let off = (stand - pos).with_y(0.0);
                let go_most = if tear.far && round_ends() {
                    GO_MOST_FAR
                } else {
                    GO_MOST
                };
                if off.length() > knob("STAND_NEAR", STAND_NEAR) && elapsed < go_most {
                    // (round the car, not through it: aimed further out while on its far side)
                    let behind = (pos - d.c).dot(closed_n) < 0.0;
                    // (on the near side and in close, it steps straight out first; along the car
                    // it keeps out of its legs' reach of the side, as at an opening (D-208's fifth
                    // addition): set down 0.9 m from a pickup's bed it stood facing the bed for
                    // the whole 10 s, its legs on the truck, D-208's eighth addition)
                    let clear = knob("STAND_CLEAR", 1.0) > 0.5;
                    let along = (stand - pos).with_y(0.0) - closed_n * (stand - pos).dot(closed_n);
                    let go = if behind && round_ends() {
                        // (a long car: round its nearer end first, D-208's third addition)
                        self.round_end(slot, pos, d.c, closed_n, stand)
                    } else if behind {
                        stand + closed_n * 2.5
                    } else if clear && self.off_car(slot, pos) < knob("CLEAR_NEAR", CLEAR_NEAR) {
                        pos + closed_n * 1.0
                    } else if clear && along.length() > knob("CLEAR_ALONG", CLEAR_ALONG) {
                        stand + closed_n * CLEAR_OUT
                    } else {
                        stand
                    };
                    // (its way behind it: turned toward it by one side, the way told it a
                    // quarter turn and more off its facing that side; told the way itself, nearly
                    // straight behind, its walk's turn changed side tick by tick and it stood
                    // facing the car 10 s, D-208's eighth addition)
                    let way = (go - pos).with_y(0.0).normalize_or_zero();
                    let facing = (self.spiders[i].spider.torso_state(&self.world).1 * Vec3::Z)
                        .with_y(0.0)
                        .normalize_or_zero();
                    let way = if clear && facing.dot(way) < BEHIND_DOT {
                        let side = if facing.cross(way).y >= 0.0 {
                            1.0
                        } else {
                            -1.0
                        };
                        Quat::from_rotation_y(side * BEHIND_TURN) * facing
                    } else {
                        way
                    };
                    self.spiders[i].rage.tear = Some(tear);
                    return Some((way, 0.6));
                }
                // (turned to face the car by its walk: a poise does not turn it far)
                let facing = self.spiders[i].spider.torso_state(&self.world).1 * Vec3::Z;
                let err = facing.with_y(0.0).normalize_or_zero().dot(heading);
                if err < knob("FACING", FACING) && elapsed < go_most {
                    self.spiders[i].rage.tear = Some(tear);
                    return Some((heading, TURN_SPEED));
                }
                // (poised there, its front pair kept for the door)
                self.poise_begin(i);
                let mut keep = [false; lab::spider::LEGS];
                keep[tear.pair[0]] = true;
                keep[tear.pair[1]] = true;
                if let Some(p) = self.spiders[i].poise.as_mut() {
                    p.speed = 0.5;
                    p.restep = Some(crate::poise::Restep {
                        far: 0.5,
                        out: 0.85,
                        keep,
                        lost: Some(0.25),
                        level: None,
                        // (as at an opening, `TEARK_TEAR_LAND=1` in a test: bitten 35 of 45 in
                        // bitein's measure against 37 without, doors off 35 against 38)
                        land: knob("TEAR_LAND", 0.0) > 0.5,
                        back: knob("TEAR_LAND", 0.0) * crate::rage::RESTEP_BACK,
                    });
                }
                if cfg!(test) && std::env::var_os("TEAR_SAY").is_some() {
                    let ground = self.spiders[i]
                        .spider
                        .feet(&self.world)
                        .iter()
                        .map(|f| f.y)
                        .fold(f32::INFINITY, f32::min);
                    println!(
                        "tear: poised at the door: grip {:.2} m over the ground, door middle {:.2}, its bottom {:.2} top {:.2}, body {:.2}, door {:.2} long {:.2} tall",
                        grip.y - ground,
                        d.c.y - ground,
                        d.c.y - d.half_up - ground,
                        d.c.y + d.half_up - ground,
                        pos.y - ground,
                        2.0 * d.half_free,
                        2.0 * d.half_up
                    );
                }
                tear.rise_from = pos.y;
                tear.phase = Phase::Grip;
                tear.since = tick;
                tear.swung = None;
                tear.swings = 0;
            }
            Phase::Grip => {
                if self.spiders[i].poise.is_none() {
                    self.poise_begin(i);
                }
                let on: [bool; lab::spider::LEGS] = std::array::from_fn(|l| {
                    self.spiders[i].climb.feet[l].is_some_and(|f| f.2 == d.body)
                        && self.spiders[i].climb.grips[l].is_some()
                });
                // (the front foot nearer the door, and the point of the door nearest where that
                // foot comfortably stands, from where its body is now)
                let (at, now, _, _) = self.spiders[i].spider.torso_state(&self.world);
                let both = on[tear.pair[0]] && on[tear.pair[1]];
                // (the pry: the front foot on the hinge side is the door's, the other the brace's)
                let hinge_leg = tear
                    .pair
                    .into_iter()
                    .min_by(|&a, &c| {
                        let along = |l: usize| (at + now * b.hip(l) - d.c).dot(free_closed);
                        along(a).total_cmp(&along(c))
                    })
                    .unwrap_or(tear.pair[0]);
                let (leg, comfort, near) = tear
                    .pair
                    .into_iter()
                    // (the one not on the door yet first: the second foot, D-208's addition)
                    .filter(|&leg| {
                        if prying() {
                            leg == hinge_leg
                        } else {
                            !on[leg] || both
                        }
                    })
                    .map(|leg| {
                        // (where the foot stands easily from where its body is now: its build's
                        // rest foot, a little nearer at the door's height; a held foot stays where
                        // it is as the body moves, so it is not the measure)
                        // (over its hips, further out: its legs cannot set a foot close in and
                        // high, D-187; D-208's third addition)
                        let share = if lowered() {
                            (REACH_SHARE
                                + (grip.y - hips - knob("REACH_FROM", REACH_FROM)).max(0.0)
                                    * knob("REACH_HIGH", REACH_HIGH))
                            .min(REACH_HIGH_MOST)
                        } else {
                            REACH_SHARE
                        };
                        let rest = b.rest_foot(leg);
                        let rest = b.hip(leg) + (rest - b.hip(leg)).with_y(0.0) * share;
                        let comfort = (at + now * rest).with_y(grip.y);
                        // (on the door's middle plane, kept inside its edges)
                        let l = comfort - d.c;
                        let near = if prying() {
                            // (the pry: at its free edge)
                            grip - d.n * (d.half_thin - GRIP_IN)
                        } else {
                            d.c + d.free
                                * l.dot(d.free).clamp(-0.45 * d.half_free, 0.45 * d.half_free)
                                + d.up * l.dot(d.up).clamp(-0.3 * d.half_up, 0.3 * d.half_up)
                        };
                        (leg, comfort, near)
                    })
                    .min_by(|a, b| a.1.distance(a.2).total_cmp(&b.1.distance(b.2)))
                    .unwrap();
                let gap = (near - comfort).with_y(0.0);
                let swing_due = (SWING_TIME + GRIP_WAIT + READY_TIME) / DT;
                let first = on.iter().any(|g| *g);
                if two_mode() == 0 {
                    tear.second_done = true;
                }
                if first && (both || tear.second_done) && tear.swung.is_none() {
                    // (holding it: the pull begins from where its feet are; its body backs away)
                    let from: [Vec3; lab::spider::LEGS] =
                        std::array::from_fn(|l| self.foot_local(i, l));
                    if let Some(p) = self.spiders[i].poise.as_mut() {
                        p.goal = (p.at - inward * knob("BACK", BACK), p.rot);
                        p.speed = 0.3;
                        p.restep = None;
                        tear.back = p.at;
                    }
                    self.spiders[i].climb.choose = None;
                    tear.legs = on;
                    tear.from = from;
                    tear.high_pull = lowered() && up_share < knob("GRIP_UP", GRIP_UP) - 0.01;
                    tear.tries += 1;
                    tear.phase = Phase::Pull;
                    tear.since = tick;
                } else if let Some((t, l)) = tear.swung
                    && let Some((bl, hold, to, false)) = tear.brace
                    && bl == l
                {
                    // (the pry's brace: the foot set on the body behind the door)
                    if !tear.stepped && tick >= t + (READY_TIME / DT) as u64 {
                        self.poise_step(i, l, hold, to, SWING_LIFT, SWING_TIME);
                        tear.stepped = true;
                    }
                    self.spiders[i].climb.choose = None;
                    if tick > t + ((READY_TIME + SWING_TIME + 0.2) / DT) as u64 {
                        if cfg!(test) && std::env::var_os("TEAR_SAY").is_some() {
                            let foot = self.spiders[i].spider.feet(&self.world)[l];
                            println!(
                                "tear: brace leg {l} ended {:.2} m from its spot, stuck to {:?}",
                                foot.distance(self.point_of(hold, to)),
                                self.spiders[i].climb.feet[l].map(|f| self.vehs[slot]
                                    .built
                                    .panels
                                    .iter()
                                    .find(|p| p.body == f.2)
                                    .map_or_else(|| self.body_said(slot, f.2), |p| p.id.clone())),
                            );
                        }
                        tear.swung = None;
                        tear.second_done = true;
                        tear.brace = Some((bl, hold, to, true));
                    }
                } else if let Some((t, l)) = tear.swung {
                    // (swung on and not gripping the door a while after: back off it and again)
                    if !tear.stepped && tick >= t + (READY_TIME / DT) as u64 {
                        let (hold, to) = self.hold_on(d.body, near);
                        self.poise_step(i, l, hold, to, SWING_LIFT, SWING_TIME);
                        tear.stepped = true;
                    }
                    // (the foot takes hold only at the door: let down anywhere else on its way it
                    // would grip the ground or the sill, the owner's "voluntary attachment ... per leg")
                    let foot = self.spiders[i].spider.feet(&self.world)[l];
                    let rel = foot - d.c;
                    let at_door = (rel.dot(d.n).abs() - d.half_thin) < AT_DOOR
                        && rel.dot(d.free).abs() < d.half_free
                        && rel.dot(d.up).abs() < d.half_up;
                    // (landed short of where it was sent: its aim carried on past by what it
                    // misses by, a little each tick, as a leg feels for a hold)
                    if tear.stepped
                        && !at_door
                        && let Some(p) = self.spiders[i].poise.as_mut()
                        && let lab::spider_climb::Foot::Held {
                            on: Some(body),
                            at: held,
                        } = p.feet[l]
                        && body == d.body
                        && let Some((dp, dq)) = pose(&self.world, d.body)
                    {
                        let miss = dq.inverse() * (near - foot);
                        let aim = dq.inverse() * (near - dp);
                        let next = held + miss * FEEL * DT;
                        let next = aim + (next - aim).clamp_length_max(FEEL_MOST);
                        p.feet[l] = lab::spider_climb::Foot::Held {
                            on: Some(body),
                            at: next,
                        };
                    }
                    let mut choose = [None; lab::spider::LEGS];
                    if !at_door {
                        choose[l] = Some(false);
                    }
                    self.spiders[i].climb.choose = Some(choose);
                    // (at the door, it takes hold of the door, not the floor pan behind its skin
                    // that the foot touches too, D-208's fourth addition)
                    if takes_door() {
                        self.spiders[i].climb.take[l] = Some(d.body);
                    }
                    if tick > t + swing_due as u64 {
                        if cfg!(test) && std::env::var_os("TEAR_SAY").is_some() {
                            let s = &self.spiders[i];
                            let foot = s.spider.feet(&self.world)[l];
                            println!(
                                "tear: swing {} leg {l} ended {:.2} m out from the door's face, {:.2} along, {:.2} up, gap {:.2}, stuck to {:?}, grip {}, foot {:?}",
                                tear.swings,
                                (foot - d.c).dot(d.n) - d.half_thin,
                                (foot - d.c).dot(d.free),
                                (foot - d.c).dot(d.up),
                                gap.length(),
                                s.climb.feet[l].map(|f| self.vehs[slot]
                                    .built
                                    .panels
                                    .iter()
                                    .find(|p| p.body == f.2)
                                    .map_or_else(|| self.body_said(slot, f.2), |p| p.id.clone())),
                                s.climb.grips[l].is_some(),
                                s.poise.as_ref().map(|p| p.feet[l]),
                            );
                        }
                        tear.swung = None;
                        // (the second foot had its swing, on the door or not, when another foot
                        // already held it; a first foot that took hold in its own swing is not a
                        // second's: before D-208's third addition it was counted one, and no second
                        // foot was ever swung after a first that gripped at once)
                        let others = (0..lab::spider::LEGS).any(|k| k != l && on[k]);
                        let second = if fixed_second() { others } else { first };
                        if second {
                            tear.second_done = true;
                        } else if !first {
                            tear.swings += 1;
                        }
                    }
                } else if first && prying() {
                    // (the pry: the other front foot onto the car's body just behind the door's
                    // free edge, where it would stand easily if that is further back)
                    let other = if tear.pair[0] == hinge_leg {
                        tear.pair[1]
                    } else {
                        tear.pair[0]
                    };
                    let spot = self.brace_spot(
                        i,
                        slot,
                        tear.panel,
                        &d,
                        closed_n,
                        free_closed,
                        other,
                        grip.y,
                    );
                    match spot {
                        Some((hold, to)) => {
                            let ready =
                                self.foot_local(i, other) + Vec3::new(0.0, READY_UP, -READY_BACK);
                            self.poise_raise(i, other, ready, READY_TIME, 0.3);
                            tear.swung = Some((tick, other));
                            tear.stepped = false;
                            tear.brace = Some((other, hold, to, false));
                        }
                        None => tear.second_done = true,
                    }
                } else if first {
                    // (one foot on it: the other front foot onto the door too if it reaches, the
                    // owner's "yes" to both front feet; out of its reach, one foot pulls)
                    if gap.length() < knob("SECOND_REACH", SECOND_REACH) {
                        let ready = self.foot_local(i, leg) + Vec3::new(0.0, READY_UP, -READY_BACK);
                        self.poise_raise(i, leg, ready, READY_TIME, 0.3);
                        tear.swung = Some((tick, leg));
                        tear.stepped = false;
                    } else {
                        tear.second_done = true;
                    }
                } else if tear.swings >= SWINGS || elapsed > knob("GRIP_MOST", GRIP_MOST) {
                    tear.tries += 1;
                    if !self.tear_again(i, &mut tear) {
                        return None;
                    }
                } else if gap.length() < knob("REACH_OK", REACH_OK)
                    || elapsed > knob("SQUARE", SQUARE) * (tear.swings + 1) as f32
                {
                    // (in reach: the foot drawn back and up clear of the car, then onto the door)
                    let ready = self.foot_local(i, leg) + Vec3::new(0.0, READY_UP, -READY_BACK);
                    self.poise_raise(i, leg, ready, READY_TIME, 0.3);
                    tear.swung = Some((tick, leg));
                    tear.stepped = false;
                } else if let Some(p) = self.spiders[i].poise.as_mut() {
                    // (not in reach: its body moved by its legs until it is)
                    p.goal = (p.at + gap.clamp_length_max(0.3), p.rot);
                }
                // (at a high door, standing taller on its legs)
                if rise > 0.0
                    && tear.phase == Phase::Grip
                    && let Some(p) = self.spiders[i].poise.as_mut()
                {
                    p.goal.0.y = tear.rise_from + rise;
                }
            }
            Phase::Pull => {
                let p = &self.vehs[slot].built.panels[tear.panel];
                let m = &mut tear.note.most;
                match p.latch_load() {
                    Some((l, _)) => m.0 = m.0.max(l),
                    None => {
                        let l = p.load();
                        *m = (m.0, m.1.max(l.0), m.2.max(l.1));
                        if tear.note.unlatched.is_none() {
                            tear.note.unlatched = Some(all);
                        }
                    }
                }
                let weight = crate::spider::grip_now() * b.mass() * 9.81;
                let k = (elapsed / PULL_RAMP).min(1.0);
                let k = k * k * (3.0 - 2.0 * k);
                // (a door gripped low on a high door: pulled down as well as out, its weight on
                // the free edge as it wrenches it, D-208's third addition)
                let high = lowered() && up_share < knob("GRIP_UP", GRIP_UP) - 0.01;
                let (inw, up) = (
                    if tear.high_pull {
                        knob("PULL_IN_HIGH", PULL_IN_HIGH)
                    } else {
                        knob("PULL_IN", PULL_IN)
                    },
                    if high {
                        -knob("PULL_DOWN", PULL_DOWN)
                    } else {
                        knob("PULL_UP", PULL_UP)
                    },
                );
                let (haul_after, pull_most) = if two_feet() {
                    (knob("HAUL_AFTER", HAUL_AFTER), PULL_MOST_HAUL)
                } else {
                    (f32::INFINITY, knob("PULL_MOST", PULL_MOST))
                };
                let pull_most = if tear.added.is_some() {
                    pull_most.max(tear.added_at.unwrap_or(elapsed) + knob("ADD_PULL", ADD_PULL))
                } else {
                    pull_most
                };
                // (the door held one leg's pull: the other front foot onto it too)
                self.tear_add(i, &mut tear, &d, grip, elapsed, inward);
                // (every leg on the door drawn the first leg's way, from where each took hold)
                let lead = (0..lab::spider::LEGS)
                    .find(|&l| tear.legs[l] && Some(l) != tear.added.map(|a| a.1));
                let lead_way =
                    lead.map(|l| (b.hip(l) - tear.from[l]).with_y(0.0).normalize_or_zero());
                let mut holding = false;
                for leg in 0..lab::spider::LEGS {
                    if !tear.legs[leg] {
                        continue;
                    }
                    let s = &self.spiders[i];
                    if s.climb.feet[leg].is_some_and(|f| f.2 == d.body) {
                        holding = true;
                    }
                    tear.note.grip = tear.note.grip.max(s.climb.need[leg] * weight);
                    let from = tear.from[leg];
                    let second = Some(leg) == tear.added.map(|a| a.1);
                    let toward = match lead_way {
                        Some(w) if second => w,
                        _ => (b.hip(leg) - from).with_y(0.0).normalize_or_zero(),
                    };
                    let closing = tear.added.is_some() && tear.added_at.is_none();
                    let k = if tear.added_at.is_some() {
                        let e = (elapsed - tear.added_at.unwrap_or(elapsed)) / PULL_RAMP;
                        let e = e.clamp(0.0, 1.0);
                        e * e * (3.0 - 2.0 * e)
                    } else {
                        k
                    };
                    if let Some(p) = self.spiders[i].poise.as_mut() {
                        p.pull[leg] = if closing {
                            // (held on the door while its body closes in for the other foot)
                            None
                        } else if elapsed < haul_after {
                            Some(from + (toward * inw + Vec3::Y * up) * k)
                        } else {
                            // (the haul: the leg left to follow its hold, so it straightens)
                            None
                        };
                    }
                }
                // (the pry: the brace's foot pushed into the car's body behind the door as the
                // other pulls, the car itself the fulcrum)
                if let Some((bl, _, _, true)) = tear.brace
                    && let Some(p) = self.spiders[i].poise.as_mut()
                {
                    let into = p.rot.inverse() * inward;
                    p.pull[bl] = Some(tear.from[bl] + into * knob("PRY_PRESS", PRY_PRESS) * k);
                }
                // (the haul: its body walked back out from the car on its other feet, the legs on
                // the door drawn straight and taut: what they carry then is their hinges' and their
                // grips' to bear, not their motors' alone)
                if elapsed >= haul_after
                    && let Some(p) = self.spiders[i].poise.as_mut()
                {
                    p.goal = (tear.back - inward * knob("HAUL", HAUL), p.rot);
                    p.speed = HAUL_SPEED;
                    if p.restep.is_none() {
                        p.restep = Some(crate::poise::Restep {
                            far: 0.5,
                            out: 0.85,
                            keep: tear.legs,
                            lost: Some(0.25),
                            level: None,
                            land: false,
                            back: 0.0,
                        });
                    }
                }
                if (!holding && elapsed > 0.2) || elapsed > pull_most {
                    if !self.tear_again(i, &mut tear) {
                        return None;
                    }
                }
            }
            Phase::Let => {
                if elapsed > LET_AFTER
                    && let Some(p) = self.spiders[i].poise.as_mut()
                    && p.pull.iter().any(Option::is_some)
                {
                    p.pull = [None; lab::spider::LEGS];
                    for leg in 0..lab::spider::LEGS {
                        if tear.legs[leg] {
                            let to = b.rest_foot(leg) + Vec3::Y * 0.5;
                            self.poise_raise(i, leg, to, LET_TIME, 0.0);
                        }
                    }
                }
                if elapsed > LET_AFTER + LET_TIME {
                    self.tear_end(i, tear, true);
                    return None;
                }
            }
        }
        self.spiders[i].rage.tear = Some(tear);
        Some((inward, 0.0))
    }

    /// For a trace: what body `b` is beside car `slot`'s panels (its chassis, a cage's frame, the
    /// world's statics or something else).
    pub(crate) fn body_said(&self, slot: usize, b: BodyId) -> String {
        if b == self.vehs[slot].built.chassis {
            return "chassis".into();
        }
        match self.world.body(b) {
            Ok(body) => format!(
                "{:?} body at {:?} ({:?})",
                body.motion_type(),
                pose(&self.world, b).map(|p| p.0),
                b
            ),
            Err(_) => format!("{b:?}"),
        }
    }

    /// Where spider at `pos` walks to reach `stand` by door `door_c` (facing out `closed_n`) on
    /// car `slot`'s far side: while alongside the car, to a point `END_CLEAR` m out past the end
    /// nearer the door, on its own side; past that end, round it to the door's side.
    pub(crate) fn round_end(
        &self,
        slot: usize,
        pos: Vec3,
        door_c: Vec3,
        closed_n: Vec3,
        stand: Vec3,
    ) -> Vec3 {
        let Some((c, r, _, _)) = self.car_box(slot) else {
            return stand + closed_n * 2.5;
        };
        let v = &self.vehs[slot];
        // (its plan: the chassis and every panel, as built)
        let mut half = Vec3::from(v.file.chassis.size) / 2.0;
        for p in &v.file.panels {
            let e = Vec3::from(p.at).abs() + Vec3::from(p.size) / 2.0;
            half = half.max(e);
        }
        let l = r.inverse() * (pos - c);
        let dl = r.inverse() * (door_c - c);
        let nl = r.inverse() * closed_n;
        // (along its length for a side door, across it for an end door)
        let (len, wide) = if nl.x.abs() >= nl.z.abs() {
            (Vec3::Z, Vec3::X)
        } else {
            (Vec3::X, Vec3::Z)
        };
        let end = dl.dot(len).signum() * (half.dot(len) + END_CLEAR);
        let side = l.dot(wide).signum() * (half.dot(wide) + END_CLEAR);
        let past = l.dot(len) * end.signum() > half.dot(len) + 0.5;
        let way = if past {
            // (round the end, to the door's side)
            len * end + wide * (nl.dot(wide).signum() * (half.dot(wide) + END_CLEAR))
        } else {
            len * end + wide * side
        };
        let w = c + r * way;
        if past && (pos - w).with_y(0.0).length() < 1.0 {
            return stand;
        }
        w.with_y(pos.y)
    }

    /// The pry's brace (D-208's third addition): where spider `i`'s leg `leg` sets its foot on car
    /// `slot`'s body behind door `panel`'s free edge (as shut), at height `y`: no nearer the edge than
    /// `PRY_BEHIND`, further back if its foot stands there easily; the first thing of the car's but
    /// the door met coming in square to its side. None when nothing of the car's is there.
    #[allow(clippy::too_many_arguments)]
    fn brace_spot(
        &self,
        i: usize,
        slot: usize,
        panel: usize,
        d: &Door,
        closed_n: Vec3,
        free_closed: Vec3,
        leg: usize,
        y: f32,
    ) -> Option<(Option<BodyId>, Vec3)> {
        let s = &self.spiders[i];
        let b = s.spider.build;
        let (at, now, _, _) = s.spider.torso_state(&self.world);
        let hinge = d.c - d.free * d.half_free;
        let edge = hinge + free_closed * 2.0 * d.half_free;
        let rest = b.rest_foot(leg);
        let rest = b.hip(leg) + (rest - b.hip(leg)).with_y(0.0) * REACH_SHARE;
        let easy = at + now * rest;
        let along = (easy - edge)
            .dot(free_closed)
            .max(knob("PRY_BEHIND", PRY_BEHIND));
        let spot = (edge + free_closed * along).with_y(y);
        let from = spot + closed_n * 1.0;
        let v = &self.vehs[slot];
        let door = v.built.panels[panel].body;
        // (the door itself passed over: swung open, it stands out over the body behind it)
        let mut skip = lab::spider_climb::mine(&s.spider);
        skip.push(door);
        let filter = QueryFilter::new().exclude_bodies(&skip);
        let ray = oxijolt::RayCast::new(v3(from), (-closed_n * 1.8).into());
        let say = cfg!(test) && std::env::var_os("TEAR_SAY").is_some();
        let Some(h) = self.world.cast_ray(&ray, &filter).ok().flatten() else {
            if say {
                println!("tear: no brace: nothing behind the door");
            }
            return None;
        };
        let ours = h.body == v.built.chassis
            || v.built
                .panels
                .iter()
                .any(|p| p.body == h.body && p.weld.is_some());
        if !ours {
            if say {
                println!("tear: no brace: what is behind the door is not the car's");
            }
            return None;
        }
        let hit = from - closed_n * 1.8 * h.fraction;
        Some(self.hold_on(h.body, hit - closed_n * GRIP_IN))
    }

    /// Spider `i`'s door held one leg's pull `ADD_AFTER` s with that foot gripping it: its other
    /// front foot raised, its hip let in toward the middle line (D-209's addition), swung onto the
    /// face of the door that faces that hip and taking hold of it; from then it pulls too (D-208's
    /// eighth addition). `grip` is the first grip's point (its height is kept).
    #[allow(clippy::too_many_arguments)]
    fn tear_add(
        &mut self,
        i: usize,
        tear: &mut Tear,
        d: &Door,
        grip: Vec3,
        elapsed: f32,
        inward: Vec3,
    ) {
        if !adds_second() || two_mode() != 0 {
            return;
        }
        let tick = self.tick;
        let say = cfg!(test) && std::env::var_os("TEAR_SAY").is_some();
        match tear.added {
            None => {
                let on: Vec<usize> = (0..lab::spider::LEGS).filter(|&l| tear.legs[l]).collect();
                let [first] = on[..] else {
                    return;
                };
                if !tear.pair.contains(&first)
                    || tear.added_swings >= ADD_SWINGS
                    || elapsed < knob("ADD_AFTER", ADD_AFTER)
                {
                    return;
                }
                let s = &self.spiders[i];
                if !(s.climb.feet[first].is_some_and(|f| f.2 == d.body)
                    && s.climb.grips[first].is_some())
                {
                    return;
                }
                let other = if first == tear.pair[0] {
                    tear.pair[1]
                } else {
                    tear.pair[0]
                };
                self.spiders[i]
                    .spider
                    .set_front_in(&mut self.world, knob("FRONT_IN", crate::moves::FRONT_IN));
                let ready = self.foot_local(i, other) + Vec3::new(0.0, READY_UP, -READY_BACK);
                self.poise_raise(i, other, ready, READY_TIME, 0.3);
                tear.added = Some((tick, other, false));
                if say {
                    println!(
                        "tear: the door held leg {first}'s pull {elapsed:.1} s: leg {other} raised for it"
                    );
                }
            }
            Some((t, l, stepped)) => {
                if tear.legs[l] {
                    return;
                }
                let (spot, foot, hip) = {
                    let s = &self.spiders[i];
                    let b = s.spider.build;
                    let (at, now, _, _) = s.spider.torso_state(&self.world);
                    let hip = at + now * b.hip(l);
                    let side = if (hip - d.c).dot(d.n) >= 0.0 {
                        1.0
                    } else {
                        -1.0
                    };
                    let up = (grip - d.c).dot(d.up);
                    (
                        d.c + d.n * side * (d.half_thin - GRIP_IN)
                            + d.free * d.half_free * knob("ADD_ALONG", ADD_ALONG)
                            + d.up * up,
                        s.spider.feet(&self.world)[l],
                        hip,
                    )
                };
                // (its body closed in on its legs until that spot is `ADD_REACH` m out from the
                // hip, `ADD_CLOSE` m at most from where it pulled; the first foot held on the door)
                if let Some(p) = self.spiders[i].poise.as_mut() {
                    let goal = if knob("ADD_MID", 1.0) > 0.5 {
                        // (the spot on its middle line `ADD_AHEAD` m ahead, where both front
                        // feet reach with their hips let in, as for the rip, D-209's addition)
                        spot - p.rot * Vec3::new(0.0, 0.0, knob("ADD_AHEAD", ADD_AHEAD))
                    } else {
                        let off = (spot - hip).with_y(0.0);
                        let want = (off.length() - knob("ADD_REACH", ADD_REACH)).max(0.0);
                        p.at + off.normalize_or_zero() * want
                    };
                    let base = tear.back - inward * knob("BACK", BACK);
                    let goal = base
                        + (goal - base)
                            .with_y(0.0)
                            .clamp_length_max(knob("ADD_CLOSE", ADD_CLOSE));
                    p.goal = (goal.with_y(p.goal.0.y), p.goal.1);
                    p.speed = 0.4;
                }
                if !stepped && tick >= t + (READY_TIME / DT) as u64 {
                    let (hold, to) = self.hold_on(d.body, spot);
                    self.poise_step(i, l, hold, to, SWING_LIFT, SWING_TIME);
                    tear.added = Some((t, l, true));
                }
                let rel = foot - d.c;
                let at_door = (rel.dot(d.n).abs() - d.half_thin) < AT_DOOR
                    && rel.dot(d.free).abs() < d.half_free
                    && rel.dot(d.up).abs() < d.half_up;
                // (landed short: its aim carried on past by its miss, as the first foot's is)
                if stepped
                    && !at_door
                    && knob("ADD_FEEL", 1.0) > 0.5
                    && let Some(p) = self.spiders[i].poise.as_mut()
                    && let lab::spider_climb::Foot::Held {
                        on: Some(body),
                        at: held,
                    } = p.feet[l]
                    && body == d.body
                    && let Some((dp, dq)) = pose(&self.world, d.body)
                {
                    let miss = dq.inverse() * (spot - foot);
                    let aim = dq.inverse() * (spot - dp);
                    let next = held + miss * FEEL * DT;
                    let next = aim + (next - aim).clamp_length_max(FEEL_MOST);
                    p.feet[l] = lab::spider_climb::Foot::Held {
                        on: Some(body),
                        at: next,
                    };
                }
                let c = &mut self.spiders[i].climb;
                let mut choose = c.choose.unwrap_or([None; lab::spider::LEGS]);
                choose[l] = if at_door { None } else { Some(false) };
                c.choose = Some(choose);
                c.take[l] = Some(d.body);
                let holds = c.feet[l].is_some_and(|f| f.2 == d.body) && c.grips[l].is_some();
                if holds {
                    tear.legs[l] = true;
                    for k in 0..lab::spider::LEGS {
                        if tear.legs[k] {
                            tear.from[k] = self.foot_local(i, k);
                        }
                    }
                    tear.added_at = Some(elapsed);
                    // (and its body backs away again as both pull)
                    if let Some(p) = self.spiders[i].poise.as_mut() {
                        p.goal = (tear.back - inward * knob("BACK", BACK), p.goal.1);
                        p.speed = 0.3;
                    }
                    if say {
                        println!(
                            "tear: leg {l} took hold of the door too, {elapsed:.1} s into the pull"
                        );
                    }
                } else if tick > t + ((READY_TIME + SWING_TIME + GRIP_WAIT) / DT) as u64 {
                    tear.added_swings += 1;
                    if say {
                        println!(
                            "tear: leg {l}'s swing onto the door ended {:.2} m out from its face, {:.2} along, {:.2} up, {:.2} from its spot",
                            rel.dot(d.n).abs() - d.half_thin,
                            rel.dot(d.free),
                            rel.dot(d.up),
                            foot.distance(spot)
                        );
                    }
                    if tear.added_swings < ADD_SWINGS {
                        let ready = self.foot_local(i, l) + Vec3::new(0.0, READY_UP, -READY_BACK);
                        self.poise_raise(i, l, ready, READY_TIME, 0.3);
                        tear.added = Some((tick, l, false));
                    } else {
                        tear.added = None;
                        if let Some(p) = self.spiders[i].poise.as_mut() {
                            p.goal = (tear.back - inward * knob("BACK", BACK), p.goal.1);
                            p.speed = 0.3;
                        }
                        for k in 0..lab::spider::LEGS {
                            if tear.legs[k] {
                                tear.from[k] = self.foot_local(i, k);
                            }
                        }
                        if let Some(mut ch) = self.spiders[i].climb.choose {
                            ch[l] = None;
                            self.spiders[i].climb.choose = Some(ch);
                        }
                        self.spiders[i].climb.take[l] = None;
                    }
                }
            }
        }
    }

    /// Spider `i`'s pull not done: off the door and gripping again from where it stands to, or after
    /// `TRIES` pulls the door given up. Whether it goes on.
    fn tear_again(&mut self, i: usize, tear: &mut Tear) -> bool {
        self.spiders[i].spider.set_front_in(&mut self.world, 0.0);
        self.spiders[i].climb.choose = None;
        self.spiders[i].climb.take = [None; lab::spider::LEGS];
        if self.spiders[i].poise.is_some() {
            self.poise_end(i);
        }
        if tear.tries >= knob("TRIES", TRIES as f32) as u32 {
            self.tear_end(i, *tear, true);
            return false;
        }
        tear.phase = Phase::Stand;
        tear.second_done = false;
        tear.added = None;
        tear.added_swings = 0;
        tear.added_at = None;
        tear.since = self.tick;
        true
    }

    /// Spider `i`'s tear over (noted, for a measure): off its poise; `done`, the door is not gone
    /// for again (off, or it held: then the roof at once, `rage`).
    fn tear_end(&mut self, i: usize, mut tear: Tear, done: bool) {
        self.spiders[i].spider.set_front_in(&mut self.world, 0.0);
        self.spiders[i].climb.choose = None;
        self.spiders[i].climb.take = [None; lab::spider::LEGS];
        if self.spiders[i].poise.is_some() {
            self.poise_end(i);
        }
        tear.note.secs = (self.tick - tear.began) as f32 * DT;
        tear.note.tries = tear.tries;
        let held = tear.note.off.is_none();
        let r = &mut self.spiders[i].rage;
        r.tear = None;
        r.torn.push(tear.note);
        if done {
            r.tear_done.push((tear.car, tear.panel));
            // (the wait before the roof: over if the door held, from now if it is off)
            if held {
                r.door_held = Some(tear.car);
            } else {
                r.at_car = Some((tear.car, self.tick));
            }
        }
        if held {
            println!(
                "play: a spider gave up on a door of a {} after {} pulls: its latch carried {:.1} of {:.1} kN, its hinge {:.1} of {:.1} kN and {:.1} of {:.1} kN·m at most",
                self.vehs[tear.car].model,
                tear.tries,
                tear.note.most.0 / 1000.0,
                tear.note.rating.0 / 1000.0,
                tear.note.most.1 / 1000.0,
                tear.note.rating.1 / 1000.0,
                tear.note.most.2 / 1000.0,
                tear.note.rating.2 / 1000.0,
            );
        }
    }
}

#[cfg(test)]
impl Game {
    /// For a trace: which of spider `i`'s feet are stuck to car `slot`'s door, which grip it, and
    /// the most any pulling foot's grip carries of what it holds.
    pub(crate) fn tear_said(&self, i: usize, slot: usize) -> String {
        let Some(t) = self.spiders[i].rage.tear else {
            return String::new();
        };
        let s = &self.spiders[i];
        let body = self.vehs[slot].built.panels[t.panel].body;
        let on: Vec<usize> = (0..lab::spider::LEGS)
            .filter(|&l| s.climb.feet[l].is_some_and(|f| f.2 == body))
            .collect();
        let grips: Vec<usize> = on
            .iter()
            .copied()
            .filter(|&l| s.climb.grips[l].is_some())
            .collect();
        let need = on.iter().map(|&l| s.climb.need[l]).fold(0.0, f32::max);
        let p = &self.vehs[slot].built.panels[t.panel];
        let angle = p.hinge_angle(&self.world).map_or(0.0, f32::to_degrees);
        // (what the hinge holds now, in the car's frame, kN: x across, y up, z along; and what it
        // was judged to carry over its window)
        let now = match p.weld {
            Some(gmat::vehicle::Mount::Hinge(h)) => {
                let f = self
                    .world
                    .constraint(h)
                    .map_or(Vec3::ZERO, |c| Vec3::from(c.total_lambda_position()) / DT);
                let r = pose(&self.world, self.vehs[slot].built.chassis)
                    .map_or(Quat::IDENTITY, |p| p.1);
                r.inverse() * f / 1000.0
            }
            _ => Vec3::ZERO,
        };
        let pulls: Vec<usize> = s.poise.as_ref().map_or(Vec::new(), |p| {
            (0..lab::spider::LEGS)
                .filter(|&l| p.pull[l].is_some())
                .collect()
        });
        format!(
            "feet on the door {on:?} gripping {grips:?} need {need:.2}, swung {angle:.0} degrees, hinge now ({:.1}, {:.1}, {:.1}) kN judged {:.1}, pulling {pulls:?}",
            now.x,
            now.y,
            now.z,
            p.load().0 / 1000.0
        )
    }
}
