//! A body's brain: which of its trained skills drives it now. A scenario asks for a mode
//! (idle, walk or run) and the brain runs that skill's policy; as soon as the body starts to
//! fall it lets go (motors off, as the get-up was trained to start), waits for it to come to
//! rest, lies there a moment, hands it to the get-up policy, and once it has stood for a moment goes back to the mode
//! it was asked for. Each switch starts the new skill fresh, as it was trained to start:
//! the gaits from standing, warming up into their clip; the get-up from the floor; the
//! crawl from the floor, motors off, as it was toppled in training. Asked to crawl, a body
//! on its feet lets go and crawls once at rest, and nothing it does while crawling is a
//! fall (the crawler turns over by itself); asked to stand again, it lets go and gets up.
//! A body with only a crawl (no legs) crawls from the start.
//!
//! A model may have a step-up (D-108): walking, it is handed a step the game has seen ahead
//! (`step_up`), and the step-up's policy takes the body from the walk's stride, its clip played
//! once from the start, the step's way up as its wish; once both feet are up on the step and
//! the body is upright, or the clip has ended, the walk takes the body back, fresh, as it was
//! trained to take over from a standing body. Falling during it is a fall like any other.
//!
//! A brain may be given a learned bite (D-185, `with_bite`): on its feet, near whoever it is
//! after, the game hands the body to the bite's policy (`start_bite`), feeding it each tick the
//! way and speed to go and what it sees of its target (`set_lunge`), and takes it back after the
//! bite or once they are away (`stop_bite`). Falling during it is a fall like any other.
//!
//! The skills a model has are named in `policies/<model>/brain.toml`.

use std::path::{Path, PathBuf};

use glam::Vec3;
use oxijolt::{BodyId, PhysicsWorld};
use serde::Deserialize;

use lab::env::{Env, Task};
use lab::humanoid::{self as h, Body, State};
use lab::learn::{self, Pilot};
use lab::policy::Policy;
use lab::world::DT;

use crate::scenario::policy_path;

/// Falling: the chest tipped past this `upright` (60° from vertical) for `TIP_FOR` seconds.
/// Shoved 120 ways (2026-10-29), every fall passed it a median 0.35 s before its head was
/// down, and none of the shoves it recovered from did (the lowest they reached was 0.62,
/// the gaits alone 0.71).
const TIP_UPRIGHT: f32 = 0.5;
/// Braced on someone its hands hold (bite5): the chest may tip to this before it is a fall.
const BRACED_UPRIGHT: f32 = 0.2;
const TIP_FOR: f32 = 0.1;
/// Or down: the head under this share of its standing height, for `DOWN_FOR` seconds.
const DOWN_HEAD: f32 = 0.5;
const DOWN_FOR: f32 = 0.3;
/// At rest on the floor: the pelvis slower than this, m/s, for `REST_FOR` seconds; or
/// `REST_MOST` seconds down regardless. Then it lies there `LIE_FOR` seconds more before
/// it gets up (the owner's call: a fallen zombie lies a moment).
const REST_SPEED: f32 = 0.3;
const REST_FOR: f32 = 0.4;
const REST_MOST: f32 = 2.5;
const LIE_FOR: f32 = 1.5;
/// Up on a step (D-108): the chest at least this upright with both feet up, as the climb task
/// counts it (`lab::env`).
const CLIMBED_UP: f32 = 0.8;
/// Up: standing (`standing`) for this long, seconds.
const UP_FOR: f32 = 0.5;
/// A get-up that has not stood in this long, seconds, lets go and starts again.
const GETUP_MOST: f32 = 12.0;

/// On its feet: the chest upright and the head near its standing height.
pub fn standing(state: &State, head_up: f32) -> bool {
    state.upright() > 0.85 && state.pos[h::HEAD].y > 0.8 * head_up
}

/// The modes a scenario can ask for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Idle,
    Walk,
    Run,
    Crawl,
}

impl Mode {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "idle" => Some(Mode::Idle),
            "walk" => Some(Mode::Walk),
            "run" => Some(Mode::Run),
            "crawl" => Some(Mode::Crawl),
            _ => None,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Mode::Idle => "idle",
            Mode::Walk => "walk",
            Mode::Run => "run",
            Mode::Crawl => "crawl",
        }
    }

    /// On its feet: every mode but the crawl.
    fn on_feet(self) -> bool {
        self != Mode::Crawl
    }
}

/// What the brain is doing now.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Now {
    /// The mode asked for.
    Skill,
    /// Fallen, motors off, coming to rest.
    Down,
    /// The get-up policy at the controls.
    GettingUp,
}

/// `policies/<model>/brain.toml`: the policy for each mode, by name. A body that stands
/// names idle, walk, run and getup; one that crawls names crawl; a body may do both.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BrainFile {
    #[serde(default)]
    pub idle: Option<String>,
    #[serde(default)]
    pub walk: Option<String>,
    #[serde(default)]
    pub run: Option<String>,
    #[serde(default)]
    pub getup: Option<String>,
    /// The get-up for a body lying on its front, when it has one of its own.
    #[serde(default)]
    pub getup_front: Option<String>,
    /// The get-up for a body lying on its side (`SIDE_DOWN`), when it has one.
    #[serde(default)]
    pub getup_side: Option<String>,
    /// Along the floor toward where it is sent (a crawl policy, `Task::Crawl`).
    #[serde(default)]
    pub crawl: Option<String>,
    /// Other walks a body of this model may walk in `walk`'s place (D-55, the horde's
    /// variety), each measured on `walk`'s checks before it is listed; the game gives each
    /// zombie one of `walk` and these.
    #[serde(default)]
    pub walks: Vec<String>,
    /// Up onto a step too high to walk (a climb policy, `Task::Climb`, D-108): the game hands
    /// the body to it from the walk (`Brain::step_up`).
    #[serde(default)]
    pub step: Option<String>,
    /// Its numbers a spell may change (D-203, `crate::cast::BRAIN`): none in the file, all 1.
    #[serde(default)]
    pub tune: Tune,
}

/// A creature's tunable numbers (D-203): how fast its walk's and its run's clips run against the
/// motion it learned, multiplying each zombie's own build (D-87, `Brain::with_rates`).
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Tune {
    #[serde(default = "one")]
    pub walk_rate: f32,
    #[serde(default = "one")]
    pub run_rate: f32,
}

fn one() -> f32 {
    1.0
}

impl Default for Tune {
    fn default() -> Self {
        Tune {
            walk_rate: 1.0,
            run_rate: 1.0,
        }
    }
}

/// A brain file's text, parsed, its skills named rightly and its tune inside its ranges (D-203);
/// the policies it names are not looked for (`load` does).
pub fn parse(text: &str) -> Result<BrainFile, String> {
    let file: BrainFile = toml::from_str(text).map_err(|e| e.to_string())?;
    file.skills()?;
    let problems = crate::cast::range_problems(
        crate::cast::Format::Brain,
        &[
            ("tune.walk_rate", file.tune.walk_rate),
            ("tune.run_rate", file.tune.run_rate),
        ],
    );
    if !problems.is_empty() {
        return Err(problems.join("; "));
    }
    Ok(file)
}

/// A brain's skills: on its feet (idle, walk, run, get-up, get-up from the front), the
/// get-up from the side, and the crawl, each when it has them.
#[derive(Clone, Copy, Debug)]
pub struct Skills<T> {
    pub feet: Option<[T; 5]>,
    pub side: Option<T>,
    pub crawl: Option<T>,
}

impl<T> Skills<T> {
    pub fn map<U>(self, mut f: impl FnMut(T) -> U) -> Skills<U> {
        Skills {
            feet: self.feet.map(|k| k.map(&mut f)),
            side: self.side.map(&mut f),
            crawl: self.crawl.map(&mut f),
        }
    }

    /// Whether it can be asked for `mode`.
    pub fn has(&self, mode: Mode) -> bool {
        if mode.on_feet() {
            self.feet.is_some()
        } else {
            self.crawl.is_some()
        }
    }

    /// The mode it starts in when a scenario names none: idle, or the crawl for a body
    /// that only crawls.
    pub fn first(&self) -> Mode {
        if self.feet.is_some() {
            Mode::Idle
        } else {
            Mode::Crawl
        }
    }
}

impl BrainFile {
    /// The skills it names, or what is wrong with it.
    pub fn skills(&self) -> Result<Skills<&str>, String> {
        let feet = match (&self.idle, &self.walk, &self.run, &self.getup) {
            (Some(i), Some(w), Some(r), Some(g)) => {
                let front = self.getup_front.as_deref().unwrap_or(g);
                Some([i.as_str(), w, r, g, front])
            }
            (None, None, None, None) => None,
            _ => return Err("names some of idle, walk, run and getup but not all".into()),
        };
        if feet.is_none() && (self.getup_front.is_some() || self.getup_side.is_some()) {
            return Err("names a get-up but not idle, walk, run and getup".into());
        }
        if feet.is_none() && self.crawl.is_none() {
            return Err("names no skills".into());
        }
        Ok(Skills {
            feet,
            side: self.getup_side.as_deref(),
            crawl: self.crawl.as_deref(),
        })
    }
}

pub fn brain_path(model: &str) -> String {
    let stem = Path::new(model)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| model.to_string());
    format!("policies/{stem}/brain.toml")
}

/// Reads a model's brain file and the policy files it names, relative to `root`.
pub fn load(root: &Path, model: &str) -> Result<(BrainFile, Skills<PathBuf>), String> {
    let path = brain_path(model);
    let text = std::fs::read_to_string(root.join(&path)).map_err(|e| format!("{path}: {e}"))?;
    let file: BrainFile = parse(&text).map_err(|e| format!("{path}: {e}"))?;
    let paths = file
        .skills()
        .map_err(|e| format!("{path}: {e}"))?
        .map(|s| root.join(policy_path(model, s)));
    if !file.walks.is_empty() && paths.feet.is_none() {
        return Err(format!(
            "{path}: names walks but not idle, walk, run and getup"
        ));
    }
    if file.step.is_some() && paths.feet.is_none() {
        return Err(format!(
            "{path}: names a step but not idle, walk, run and getup"
        ));
    }
    let walks: Vec<PathBuf> = file
        .walks
        .iter()
        .map(|w| root.join(policy_path(model, w)))
        .collect();
    let step: Option<PathBuf> = file.step.as_ref().map(|s| root.join(policy_path(model, s)));
    let all = paths
        .feet
        .iter()
        .flatten()
        .chain(&paths.side)
        .chain(&paths.crawl)
        .chain(&walks)
        .chain(&step);
    for p in all {
        if !p.exists() {
            return Err(format!("{path}: no policy {}", p.display()));
        }
    }
    Ok((file, paths))
}

/// Which way a fallen body lies, for the get-up to hand it to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lie {
    Back,
    Front,
    Side,
}

impl Lie {
    pub fn word(self) -> &'static str {
        match self {
            Lie::Back => "back",
            Lie::Front => "front",
            Lie::Side => "side",
        }
    }
}

/// How a get-up's capture starts lying (`State::lie`): the body laid in its first frame.
pub fn starting_lie(getup: &Policy) -> Result<[f32; 6], String> {
    let mut env = Env::new(0, Task::GetUp, getup.repeat);
    env.set_body(getup.body_handle()?);
    if let Some(clip) = getup.clip_handle()? {
        env.set_clip(clip);
    }
    Ok(State::read(&env.world, &env.body).lie())
}

/// A get-up from the side, and how its capture and the back's and front's start lying.
pub struct Side<'a> {
    pub getup: &'a Policy,
    /// Back, front, side.
    pub lies: [[f32; 6]; 3],
}

impl<'a> Side<'a> {
    pub fn new(getup: &'a Policy, back: &Policy, front: &Policy) -> Result<Self, String> {
        Ok(Self {
            getup,
            lies: [
                starting_lie(back)?,
                starting_lie(front)?,
                starting_lie(getup)?,
            ],
        })
    }
}

/// A step ahead, as the game saw it, to step up onto (D-108).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    /// The way up it, level and of unit length: the step-up's wish while it climbs (its
    /// training's +Z, walking straight at the face).
    pub dir: Vec3,
    /// A point on its face, and the height in the world of its top.
    pub face: Vec3,
    pub top: f32,
    /// The static bodies its top and the floor before it are, which the step-up's feet feel
    /// as ground as they did in training (the floor and the step were its ground there).
    pub body: Option<BodyId>,
    pub floor: Option<BodyId>,
}

pub struct Brain<'a> {
    /// On its feet (idle, walk, run, get-up, get-up from the front) and the crawl, each
    /// when it has them.
    skills: Skills<&'a Policy>,
    /// The get-up from the side, when the model has one.
    side: Option<&'a Side<'a>>,
    pub want: Mode,
    pub now: Now,
    /// The mode the skill at the controls is for (`Now::Skill`).
    driving: Mode,
    /// Where a gait walks, in the world (the walkers were trained toward +Z).
    pub wish: Vec3,
    pilot: Pilot<'a>,
    held: Vec<f32>,
    /// Ticks under the present pilot.
    ticks: usize,
    /// Seconds in the present state, and seconds the state's exit condition has held.
    since: f32,
    held_for: f32,
    /// Seconds the head has been down, while on its feet.
    down_for: f32,
    pub falls: u32,
    pub ups: u32,
    /// Which way it lay when its last get-up began.
    pub lay: Option<Lie>,
    /// Driving the body's mirror image (D-55, `mirrored`).
    mirror: bool,
    /// How fast the walk's and the run's clips run against their own rates (D-87,
    /// `Tracker::rate`): 1 as they were trained. The policy sees the clip's phase, not its
    /// rate, so a faster clip is a faster stride its legs must carry, and the walk at 1.25 or
    /// the run at 1.5 is measured before it is used (`play`'s `mix_measured`).
    rates: [f32; 2],
    /// The step-up, when the model has one (D-108), and the step it is at the controls for.
    step: Option<&'a Policy>,
    stepping: Option<Step>,
    /// Up on the step (both feet, upright) this step-up, and seconds standing since.
    on_step: bool,
    steady: f32,
    /// Step-ups begun, those that ended with both feet up on the step and upright, and those
    /// that ended in a fall.
    pub steps: u32,
    pub stepped: u32,
    pub step_falls: u32,
    /// The learned bite, when given (D-185), whether it is at the controls, and what the game
    /// last told it: the way to go, the speed (a share of the walk's), and the target's numbers
    /// past the walk's observation (`lab::bite::TARGET_OBS`).
    bite: Option<&'a Policy>,
    /// Its hands hold someone (bite5, `set_braced`).
    braced: bool,
    biting: bool,
    lunge: (Vec3, f32, Vec<f32>),
    /// Bites handed over, and those that ended in a fall.
    pub lunges: u32,
    pub lunge_falls: u32,
}

impl<'a> Brain<'a> {
    /// A brain asked for `want` (one it has): on its feet, or for the crawl lying on the
    /// floor with its motors off (`Now::Down`; the caller lets it fall), crawling once at rest.
    pub fn new(
        skills: Skills<&'a Policy>,
        side: Option<&'a Side<'a>>,
        want: Mode,
        wish: Vec3,
    ) -> Self {
        assert!(skills.has(want), "a brain asked for a mode it has");
        let pilot = Self::pilot_for(skills, side, Some(want), Lie::Back);
        Self {
            skills,
            side,
            want,
            now: if want.on_feet() {
                Now::Skill
            } else {
                Now::Down
            },
            driving: want,
            wish,
            held: vec![0.0; pilot.policy.act_len],
            pilot,
            ticks: 0,
            since: 0.0,
            held_for: 0.0,
            down_for: 0.0,
            falls: 0,
            ups: 0,
            lay: None,
            mirror: false,
            rates: [1.0, 1.0],
            step: None,
            stepping: None,
            on_step: false,
            steady: 0.0,
            steps: 0,
            stepped: 0,
            step_falls: 0,
            bite: None,
            braced: false,
            biting: false,
            lunge: (Vec3::Z, 0.0, Vec::new()),
            lunges: 0,
            lunge_falls: 0,
        }
    }

    /// The brain with a learned bite (D-185; none: it has none).
    pub fn with_bite(mut self, bite: Option<&'a Policy>) -> Self {
        self.bite = bite;
        self
    }

    /// Braced (bite5's grippy hands): its hands hold someone, so its chest may lean to
    /// `BRACED_UPRIGHT` and its head go low without a fall; the hold carries what the walk's
    /// balance would.
    pub fn set_braced(&mut self, braced: bool) {
        self.braced = braced;
    }

    /// Whether the learned bite is at the controls.
    pub fn biting(&self) -> bool {
        self.biting
    }

    /// Whether the body would be handed to the bite now: it has one, and a gait on its feet is
    /// at the controls (not a get-up, a crawl or a step-up).
    pub fn can_bite(&self) -> bool {
        self.bite.is_some()
            && !self.mirror
            && self.now == Now::Skill
            && self.driving.on_feet()
            && self.want.on_feet()
            && self.stepping.is_none()
            && !self.biting
    }

    /// What the bite sees and is told this tick (D-185): the way to go (level, unit length),
    /// the speed as a share of its walk's, and its target's numbers (`lab::bite::Scene::extend`'s).
    pub fn set_lunge(&mut self, dir: Vec3, speed: f32, extra: &[f32]) {
        self.lunge.0 = dir;
        self.lunge.1 = speed.clamp(0.0, 1.0);
        self.lunge.2.clear();
        self.lunge.2.extend_from_slice(extra);
    }

    /// Whether the learned bite's target is behind a window or lying down and its head is within
    /// `lab::bite::REACH_FALL` of their body (the numbers `set_lunge` was given: the gap fourth,
    /// the kind's one-hot last, `lab::bite::target_obs`).
    fn lunge_reaching(&self) -> bool {
        let x = &self.lunge.2;
        x.len() >= lab::bite::TARGET_OBS
            && (x[9] > 0.5 || x[10] > 0.5)
            && x[3] <= lab::bite::REACH_FALL
    }

    /// Hands the body to the learned bite, fresh, as its training started it from the walk.
    /// False, and nothing changes, when it cannot (`can_bite`).
    pub fn start_bite(&mut self) -> bool {
        if !self.can_bite() {
            return false;
        }
        let policy = self.bite.expect("a bite");
        self.pilot = Pilot::for_task(policy, 1.0, Task::Bite);
        self.held = vec![0.0; policy.act_len];
        self.ticks = 0;
        self.since = 0.0;
        self.held_for = 0.0;
        self.down_for = 0.0;
        self.biting = true;
        self.lunges += 1;
        true
    }

    /// The mode asked for takes the body back from the bite, fresh.
    pub fn stop_bite(&mut self) {
        if self.biting {
            self.switch(Now::Skill);
        }
    }

    /// The brain with a step-up (D-108; none: it has none): a climb policy `step_up` hands the
    /// body to from the walk.
    pub fn with_step(mut self, step: Option<&'a Policy>) -> Self {
        self.step = step;
        self
    }

    /// Whether the step-up is at the controls.
    pub fn stepping(&self) -> bool {
        self.stepping.is_some()
    }

    /// Whether a step handed to it now would be taken: it has a step-up and its walk is at the
    /// controls (the walk's stride is what the step-up was trained to take over from; not the
    /// idle's, the run's or a get-up's).
    pub fn can_step(&self) -> bool {
        self.step.is_some()
            && self.now == Now::Skill
            && self.driving == Mode::Walk
            && self.want == Mode::Walk
            && self.stepping.is_none()
    }

    /// Hands the body from its walk to the step-up for `step` (D-108): the step-up's clip from
    /// its start, the step's way up its wish. False, and nothing changes, when it cannot
    /// (`can_step`). It hands back in `tick`.
    pub fn step_up(&mut self, step: Step) -> bool {
        if !self.can_step() {
            return false;
        }
        let policy = self.step.expect("a step-up");
        self.pilot = Pilot::for_task(policy, 1.0, Task::Climb);
        self.held = vec![0.0; policy.act_len];
        self.ticks = 0;
        self.since = 0.0;
        self.held_for = 0.0;
        self.down_for = 0.0;
        self.stepping = Some(step);
        self.on_step = false;
        self.steady = 0.0;
        self.steps += 1;
        true
    }

    /// The brain with its walk's clip at `walk` times its rate and its run's at `run` (D-87).
    pub fn with_rates(mut self, walk: f32, run: f32) -> Self {
        self.rates = [walk, run];
        self.set_rate();
        self
    }

    /// Its walk's and run's clip rates set again (D-203: a spell on a zombie already walking).
    pub fn set_rates(&mut self, walk: f32, run: f32) {
        self.rates = [walk, run];
        self.set_rate();
    }

    /// Its walk's and run's clip rates.
    pub fn rates(&self) -> [f32; 2] {
        self.rates
    }

    /// The pilot's clip at the rate of the gait it drives.
    fn set_rate(&mut self) {
        let rate = match (self.now, self.driving) {
            (Now::Skill, Mode::Walk) => self.rates[0],
            (Now::Skill, Mode::Run) => self.rates[1],
            _ => return,
        };
        if let Some(t) = self.pilot.tracker.as_mut() {
            t.rate = rate;
        }
    }

    /// The brain driving the body's mirror image, left for right (D-55): its skills read the
    /// mirror of what the body feels and the body gets the mirror of what they decide
    /// (`learn::mirror_observation`, `learn::mirror_action`), so a crawl trained on a body cut
    /// on one side crawls the body cut on the other. For skills that read the body alone (the
    /// crawls, `Mode::Targets`); a tracking skill's clip is not mirrored.
    pub fn mirrored(mut self) -> Self {
        self.mirror = true;
        self
    }

    /// A fresh pilot for a mode, or for the get-up from the way it lies when `None` (a mode
    /// it has; a get-up only when it has feet).
    fn pilot_for(
        skills: Skills<&'a Policy>,
        side: Option<&'a Side<'a>>,
        mode: Option<Mode>,
        lie: Lie,
    ) -> Pilot<'a> {
        if mode == Some(Mode::Crawl) {
            let crawl = skills.crawl.expect("a crawl");
            return Pilot::for_task(crawl, 1.0, Task::Crawl);
        }
        let feet = skills.feet.expect("skills on its feet");
        let (policy, task) = match mode {
            Some(Mode::Idle) => (feet[0], Task::Walk),
            Some(Mode::Walk) => (feet[1], Task::Walk),
            Some(Mode::Run) | Some(Mode::Crawl) => (feet[2], Task::Walk),
            None => match lie {
                Lie::Back => (feet[3], Task::GetUp),
                Lie::Front => (feet[4], Task::GetUp),
                Lie::Side => (side.map_or(feet[3], |s| s.getup), Task::GetUp),
            },
        };
        Pilot::for_task(policy, 1.0, task)
    }

    /// Which way a body lies: on its side when the model has a get-up from the side and
    /// the body lies nearer as that capture starts than as the back's or the front's do
    /// (a face-down body's pelvis tips sideways too: by its pelvis alone, 2026-10-29, the
    /// side get-up was handed bodies face down and the brain fell more), else on its front
    /// when the chest faces the floor, else on its back.
    pub fn lie(&self, state: &State) -> Lie {
        let now = state.lie();
        let far = |l: &[f32; 6]| -> f32 { l.iter().zip(now).map(|(a, b)| (a - b).powi(2)).sum() };
        if self
            .side
            .is_some_and(|s| far(&s.lies[2]) < far(&s.lies[0]).min(far(&s.lies[1])))
        {
            Lie::Side
        } else if (state.rot[h::CHEST] * Vec3::Z).y < 0.0 {
            Lie::Front
        } else {
            Lie::Back
        }
    }

    fn switch(&mut self, now: Now) {
        self.switch_lying(now, Lie::Back);
    }

    fn switch_lying(&mut self, now: Now, lie: Lie) {
        self.now = now;
        self.stepping = None;
        self.biting = false;
        self.since = 0.0;
        self.held_for = 0.0;
        self.down_for = 0.0;
        self.ticks = 0;
        let mode = match now {
            Now::Skill => {
                self.driving = self.want;
                Some(self.want)
            }
            Now::GettingUp => None,
            Now::Down => return,
        };
        self.pilot = Self::pilot_for(self.skills, self.side, mode, lie);
        self.held = vec![0.0; self.pilot.policy.act_len];
        self.set_rate();
    }

    /// Asks for a mode, false when it has no such skill: a gait taken up at once from
    /// another, after the get-up when down; between the feet and the crawl it lets go first
    /// (`tick`).
    pub fn ask(&mut self, mode: Mode) -> bool {
        if !self.skills.has(mode) {
            return false;
        }
        let changed = mode != self.want;
        self.want = mode;
        // (a step-up under way is finished first: it hands to the mode asked for, `tick`)
        if changed
            && self.now == Now::Skill
            && self.stepping.is_none()
            && !self.biting
            && self.driving.on_feet()
            && mode.on_feet()
        {
            self.switch(Now::Skill);
        }
        true
    }

    /// The mode as a number for `that`: idle 0, walk 1, run 2, down 3, getting up 4,
    /// crawling 5, stepping up 6, the learned bite 7.
    pub fn code(&self) -> f32 {
        match self.now {
            Now::Skill if self.stepping.is_some() => 6.0,
            Now::Skill if self.biting => 7.0,
            Now::Skill if self.driving == Mode::Crawl => 5.0,
            Now::Skill => self.driving as u8 as f32,
            Now::Down => 3.0,
            Now::GettingUp => 4.0,
        }
    }

    /// One tick: decides and drives, and says what changed, for a caption.
    pub fn tick(
        &mut self,
        world: &mut PhysicsWorld,
        body: &Body,
        state: &State,
        ground: &[BodyId],
        head_up: f32,
    ) -> Result<Option<String>, Box<dyn std::error::Error>> {
        self.since += DT;
        let mut said = None;
        // Between the feet and the crawl: let go, and take up the new one from the floor.
        let crossing = match self.now {
            Now::Skill => self.driving.on_feet() != self.want.on_feet(),
            Now::GettingUp => !self.want.on_feet(),
            Now::Down => false,
        };
        if crossing {
            said = Some(if self.want.on_feet() {
                "stops crawling: lets go".to_string()
            } else {
                "drops to crawl: lets go".to_string()
            });
            self.let_go(world, body);
            return Ok(said);
        }
        match self.now {
            Now::Skill if self.driving == Mode::Crawl => {}
            Now::Skill => {
                // (bite5: the learned bite folded over a window's sill or down over someone
                // lying, its head within `lab::bite::REACH_FALL` of them, has not fallen: it is
                // reaching them, its motors on, as its training let it)
                let reaching = self.biting && self.lunge_reaching();
                let tip = if self.braced {
                    BRACED_UPRIGHT
                } else {
                    TIP_UPRIGHT
                };
                if state.upright() < tip && !reaching {
                    self.held_for += DT;
                } else {
                    self.held_for = 0.0;
                }
                if reaching || self.braced {
                    self.down_for = 0.0;
                } else if state.pos[h::HEAD].y < DOWN_HEAD * head_up {
                    self.down_for += DT;
                } else {
                    self.down_for = 0.0;
                }
                if self.held_for >= TIP_FOR || self.down_for >= DOWN_FOR {
                    self.falls += 1;
                    if self.stepping.is_some() {
                        self.step_falls += 1;
                    }
                    if self.biting {
                        self.lunge_falls += 1;
                    }
                    said = Some(format!("falls out of {}: lets go", self.want.word()));
                    self.let_go(world, body);
                    return Ok(said);
                }
                // up on the step and standing there a moment, or the step-up's clip played
                // out: the mode asked for takes the body back (D-108). Up on it, the step-up
                // is wished to stand still, as its training paid it to once up.
                if let Some(s) = self.stepping {
                    let up = |f: usize| {
                        (state.pos[f] - s.face).dot(s.dir) > 0.0 && state.pos[f].y > s.top
                    };
                    if !self.on_step
                        && up(h::FOOT_L)
                        && up(h::FOOT_R)
                        && state.upright() > CLIMBED_UP
                    {
                        self.on_step = true;
                        self.stepped += 1;
                    }
                    if self.on_step && standing(state, head_up) {
                        self.steady += DT;
                    } else {
                        self.steady = 0.0;
                    }
                    let ended = self.pilot.tracker.as_ref().is_none_or(|t| t.phase >= 1.0);
                    if self.steady >= UP_FOR || ended {
                        let took = self.since;
                        let on = self.on_step;
                        self.switch(Now::Skill);
                        said = Some(format!(
                            "{} after {took:.1} s: {}",
                            if on {
                                "up on the step"
                            } else {
                                "step-up played out"
                            },
                            self.want.word()
                        ));
                    }
                }
            }
            Now::Down => {
                if state.vel[h::PELVIS].length() < REST_SPEED {
                    self.held_for += DT;
                } else {
                    self.held_for = 0.0;
                }
                // A crawl starts as soon as it is at rest; a get-up after it has lain a moment.
                let lie_for = if self.want.on_feet() { LIE_FOR } else { 0.0 };
                if self.held_for >= REST_FOR + lie_for || self.since >= REST_MOST + lie_for {
                    let lie = self.lie(state);
                    if self.want.on_feet() {
                        self.lay = Some(lie);
                        self.switch_lying(Now::GettingUp, lie);
                        said = Some(format!("at rest on its {}: getting up", lie.word()));
                    } else {
                        self.switch(Now::Skill);
                        said = Some(format!("at rest on its {}: crawls", lie.word()));
                    }
                } else {
                    return Ok(None);
                }
            }
            Now::GettingUp => {
                if standing(state, head_up) {
                    self.held_for += DT;
                } else {
                    self.held_for = 0.0;
                }
                if self.held_for >= UP_FOR {
                    self.ups += 1;
                    let took = self.since;
                    self.switch(Now::Skill);
                    said = Some(format!("up after {took:.1} s: {}", self.want.word()));
                } else if self.since >= GETUP_MOST {
                    said = Some(format!("not up in {GETUP_MOST:.0} s: lets go, tries again"));
                    self.let_go(world, body);
                    return Ok(said);
                }
            }
        }
        let wish = match (self.now, self.stepping) {
            (Now::GettingUp, _) => Vec3::ZERO,
            (_, Some(_)) if self.on_step => Vec3::ZERO,
            (_, Some(s)) => s.dir,
            _ if self.biting => self.lunge.0 * self.lunge.1,
            _ => self.wish,
        };
        // (the bite's clip runs at the speed it is told, its pose fading to the stand with it,
        // as the steer task's does, `lab::env`)
        if self.biting
            && let Some(t) = self.pilot.tracker.as_mut()
        {
            t.rate = self.lunge.1;
            t.mix = self.lunge.1;
        }
        // (the step's top is ground to the step-up's feet, as in its training)
        let with_step: Vec<BodyId>;
        let ground = match self.stepping {
            Some(s) => {
                with_step = ground
                    .iter()
                    .copied()
                    .chain(s.body)
                    .chain(s.floor)
                    .collect();
                &with_step[..]
            }
            None => ground,
        };
        let repeat = self.pilot.policy.repeat.max(1) as usize;
        if self.ticks.is_multiple_of(repeat) {
            let obs = learn::observe(world, body, state, ground, wish);
            self.held = if self.biting {
                self.pilot.decide_with(&obs, &self.lunge.2).to_vec()
            } else if self.mirror {
                let held = self.pilot.decide(&learn::mirror_observation(&obs));
                learn::mirror_action(held)
            } else {
                self.pilot.decide(&obs).to_vec()
            };
        }
        self.ticks += 1;
        learn::act(self.pilot.policy.mode, world, body, state, &self.held)?;
        Ok(said)
    }

    /// Down already, motors off (a body rebuilt after a cut): it lies until at rest, then
    /// crawls or gets up as it was asked.
    pub fn down(&mut self) {
        self.switch(Now::Down);
    }

    /// The world rotation of every part the skill at the controls last asked for, read against
    /// `state` (the body as it is this tick): what this tick's `tick` drove, for a caller that
    /// turns some joints further before driving again (the play server's bite, D-88). None
    /// unless a skill on its feet is at the controls.
    pub fn asked(&self, state: &State) -> Option<Vec<glam::Quat>> {
        (self.now == Now::Skill
            && self.driving.on_feet()
            && self.stepping.is_none()
            && !self.biting)
            .then(|| learn::desired_for(self.pilot.policy.mode, state, &self.held))
    }

    fn let_go(&mut self, world: &mut PhysicsWorld, body: &Body) {
        if let Ok(mut r) = world.ragdoll_mut(body.id) {
            r.stop_motors();
        }
        self.switch(Now::Down);
    }
}
