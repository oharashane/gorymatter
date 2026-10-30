//! A body's brain: which of its trained skills drives it now. A scenario asks for a mode
//! (idle, walk or run) and the brain runs that skill's policy; as soon as the body starts to
//! fall it lets go (motors off, as the get-up was trained to start), waits for it to come to
//! rest, lies there a moment, hands it to the get-up policy, and once it has stood for a moment goes back to the mode
//! it was asked for. Each switch starts the new skill fresh, as it was trained to start:
//! the gaits from standing, warming up into their clip; the get-up from the floor.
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
}

impl Mode {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "idle" => Some(Mode::Idle),
            "walk" => Some(Mode::Walk),
            "run" => Some(Mode::Run),
            _ => None,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Mode::Idle => "idle",
            Mode::Walk => "walk",
            Mode::Run => "run",
        }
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

/// `policies/<model>/brain.toml`: the policy for each mode, by name.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BrainFile {
    pub idle: String,
    pub walk: String,
    pub run: String,
    pub getup: String,
    /// The get-up for a body lying on its front, when it has one of its own.
    #[serde(default)]
    pub getup_front: Option<String>,
    /// The get-up for a body lying on its side (`SIDE_DOWN`), when it has one.
    #[serde(default)]
    pub getup_side: Option<String>,
}

impl BrainFile {
    /// Idle, walk, run, get-up, get-up from the front.
    pub fn skills(&self) -> [&str; 5] {
        let front = self.getup_front.as_deref().unwrap_or(&self.getup);
        [&self.idle, &self.walk, &self.run, &self.getup, front]
    }
}

pub fn brain_path(model: &str) -> String {
    let stem = Path::new(model)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| model.to_string());
    format!("policies/{stem}/brain.toml")
}

/// The policy files a brain file names: its five skills, and its side get-up if it has one.
pub type SkillPaths = ([PathBuf; 5], Option<PathBuf>);

/// Reads a model's brain file and the policy files it names, relative to `root`.
pub fn load(root: &Path, model: &str) -> Result<(BrainFile, SkillPaths), String> {
    let path = brain_path(model);
    let text = std::fs::read_to_string(root.join(&path)).map_err(|e| format!("{path}: {e}"))?;
    let file: BrainFile = toml::from_str(&text).map_err(|e| format!("{path}: {e}"))?;
    let paths = file.skills().map(|s| root.join(policy_path(model, s)));
    let side = file
        .getup_side
        .as_deref()
        .map(|s| root.join(policy_path(model, s)));
    for p in paths.iter().chain(&side) {
        if !p.exists() {
            return Err(format!("{path}: no policy {}", p.display()));
        }
    }
    Ok((file, (paths, side)))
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

pub struct Brain<'a> {
    /// Idle, walk, run, get-up, get-up from the front.
    skills: [&'a Policy; 5],
    /// The get-up from the side, when the model has one.
    side: Option<&'a Side<'a>>,
    pub want: Mode,
    pub now: Now,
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
}

impl<'a> Brain<'a> {
    pub fn new(
        skills: [&'a Policy; 5],
        side: Option<&'a Side<'a>>,
        want: Mode,
        wish: Vec3,
    ) -> Self {
        let pilot = Self::pilot_for(skills, side, Some(want), Lie::Back);
        Self {
            skills,
            side,
            want,
            now: Now::Skill,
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
        }
    }

    /// A fresh pilot for a mode, or for the get-up from the way it lies when `None`.
    fn pilot_for(
        skills: [&'a Policy; 5],
        side: Option<&'a Side<'a>>,
        mode: Option<Mode>,
        lie: Lie,
    ) -> Pilot<'a> {
        let (policy, task) = match mode {
            Some(Mode::Idle) => (skills[0], Task::Walk),
            Some(Mode::Walk) => (skills[1], Task::Walk),
            Some(Mode::Run) => (skills[2], Task::Walk),
            None => match lie {
                Lie::Back => (skills[3], Task::GetUp),
                Lie::Front => (skills[4], Task::GetUp),
                Lie::Side => (side.map_or(skills[3], |s| s.getup), Task::GetUp),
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
        self.since = 0.0;
        self.held_for = 0.0;
        self.down_for = 0.0;
        self.ticks = 0;
        let mode = match now {
            Now::Skill => Some(self.want),
            Now::GettingUp => None,
            Now::Down => return,
        };
        self.pilot = Self::pilot_for(self.skills, self.side, mode, lie);
        self.held = vec![0.0; self.pilot.policy.act_len];
    }

    /// Asks for a mode: taken up at once when on its feet, after the get-up when not.
    pub fn ask(&mut self, mode: Mode) {
        let changed = mode != self.want;
        self.want = mode;
        if changed && self.now == Now::Skill {
            self.switch(Now::Skill);
        }
    }

    /// The mode as a number for `that`: idle 0, walk 1, run 2, down 3, getting up 4.
    pub fn code(&self) -> f32 {
        match self.now {
            Now::Skill => self.want as u8 as f32,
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
        match self.now {
            Now::Skill => {
                if state.upright() < TIP_UPRIGHT {
                    self.held_for += DT;
                } else {
                    self.held_for = 0.0;
                }
                if state.pos[h::HEAD].y < DOWN_HEAD * head_up {
                    self.down_for += DT;
                } else {
                    self.down_for = 0.0;
                }
                if self.held_for >= TIP_FOR || self.down_for >= DOWN_FOR {
                    self.falls += 1;
                    said = Some(format!("falls out of {}: lets go", self.want.word()));
                    self.let_go(world, body);
                    return Ok(said);
                }
            }
            Now::Down => {
                if state.vel[h::PELVIS].length() < REST_SPEED {
                    self.held_for += DT;
                } else {
                    self.held_for = 0.0;
                }
                if self.held_for >= REST_FOR + LIE_FOR || self.since >= REST_MOST + LIE_FOR {
                    let lie = self.lie(state);
                    self.lay = Some(lie);
                    self.switch_lying(Now::GettingUp, lie);
                    said = Some(format!("at rest on its {}: getting up", lie.word()));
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
        let wish = match self.now {
            Now::GettingUp => Vec3::ZERO,
            _ => self.wish,
        };
        let repeat = self.pilot.policy.repeat.max(1) as usize;
        if self.ticks.is_multiple_of(repeat) {
            let obs = learn::observe(world, body, state, ground, wish);
            self.held = self.pilot.decide(&obs).to_vec();
        }
        self.ticks += 1;
        learn::act(self.pilot.policy.mode, world, body, state, &self.held)?;
        Ok(said)
    }

    fn let_go(&mut self, world: &mut PhysicsWorld, body: &Body) {
        if let Ok(mut r) = world.ragdoll_mut(body.id) {
            r.stop_motors();
        }
        self.switch(Now::Down);
    }
}
