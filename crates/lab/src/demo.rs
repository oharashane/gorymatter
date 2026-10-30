//! The demo: the lab's scenes recorded as replays for `demo/player`, with captions written
//! from what was measured in the run, never from what was expected of it.

use std::path::Path;
use std::sync::Arc;

use glam::Vec3;
use oxijolt::*;

use crate::control::{self, Target};
use crate::humanoid::{self as h, State};
use crate::motion::{Clip, repo_root};
use crate::policy::Policy;
use crate::replay::{Kind, Recorder, colour, json_escape};
use crate::world::{DT, block, floor, new_world};
use crate::{climb, crowd, glue, horde, learn, soft, stand, step};

struct Scene {
    id: &'static str,
    title: &'static str,
    blurb: String,
    target: [f32; 3],
    distance: f32,
    height: f32,
    /// The camera keeps its offset from the first recorded object (a humanoid's pelvis)
    /// instead of holding `target`: for a body that goes somewhere.
    follow: bool,
    recorder: Recorder,
    /// What the scene is of, for the viewer's pickers.
    meta: Meta,
}

/// A scene's place in the pickers: which body, what kind of scene (walk, run, crowd,
/// float, drop, clip), which clip and at what reach.
#[derive(Default, Clone)]
struct Meta {
    body: String,
    kind: &'static str,
    clip: String,
    reach: Option<f32>,
    /// The clip's own speed, m/s (from its feet), for a scene with a clip.
    clip_speed: Option<f32>,
    /// What the policy makes over its twenty fresh ten-second episodes, m/s: the number
    /// to read a walker's speed from (the owner, 2026-10-28: "can we measure their actual
    /// speed?").
    speed: Option<f32>,
}

fn standing(state: &State) -> bool {
    state.upright() > 0.85 && state.pos[h::HEAD].y > 1.5
}

/// `standing` for a body of any height: the head at four fifths of where it stands.
fn standing_for(state: &State, spec: &h::Spec) -> bool {
    let head_up = spec.parts[h::HEAD].centre.y + spec.pelvis_height;
    state.upright() > 0.85 && state.pos[h::HEAD].y > 0.8 * head_up
}

/// One humanoid stands, then takes three shoves. The captions say what happened.
fn stand() -> Result<Scene, Box<dyn std::error::Error>> {
    let mut world = new_world(1)?;
    floor(&mut world)?;
    let settings = h::settings(1.0, true);
    let body = h::spawn(&mut world, &settings, Vec3::ZERO, 0.0)?;
    let mut rec = Recorder::new(DT, 0.001);
    rec.humanoid(&body, colour::JACKET);
    rec.caption(
        0.0,
        "Fourteen parts on fourteen torque-limited motors. Nothing else holds him up.",
    );

    let mut target = Target::standing(Vec3::ZERO);
    target.kp = 3.0;
    target.kd = 1.2;
    // Shoves in order, each only if he is still standing; after a fall the scene runs on for
    // a moment and ends.
    let shoves: [(Vec3, f32, &str, &str); 4] = [
        (
            Vec3::Z,
            30.0,
            "30 N·s shove from the front.",
            "The ankles caught it.",
        ),
        (Vec3::X, 30.0, "30 N·s from the side.", "Caught again."),
        (
            Vec3::NEG_Z,
            30.0,
            "30 N·s from behind.",
            "Backward is the weak side: the heel is 7 cm behind the ankle. Past this a step is needed, and this controller cannot take one.",
        ),
        (
            Vec3::NEG_Z,
            60.0,
            "60 N·s from behind.",
            "Too much for ankles alone. Past this a step is needed, and this controller cannot take one.",
        ),
    ];
    let mut next_shove = 0;
    let mut shove_at = 2.0f32;
    let mut fell_at: Option<f32> = None;
    let mut survived = 0.0f32;
    let mut tick = 0;
    loop {
        let t = tick as f32 * DT;
        let state = control::tick(&mut world, &body, &target);
        target.support = control::feet_centre(&state, true, true);
        rec.capture(&world);
        if fell_at.is_none() && !standing(&state) && t > 0.5 {
            fell_at = Some(t);
        }
        if next_shove < shoves.len() && (t - shove_at).abs() < DT * 0.5 && fell_at.is_none() {
            let (dir, size, label, _) = shoves[next_shove];
            world
                .body_mut(body.parts[h::CHEST])?
                .add_impulse((dir * size).into())?;
            rec.caption(t, label);
        }
        // Judge a shove 2.5 s after it: still up, or down.
        if next_shove < shoves.len() && t > shove_at + 2.5 {
            let (_, size, _, caught) = shoves[next_shove];
            let s = State::read(&world, &body);
            if standing(&s) {
                survived = size;
                rec.caption(shove_at + 1.0, caught);
            } else {
                rec.caption(
                    shove_at + 1.0,
                    if shoves[next_shove].0 == Vec3::NEG_Z {
                        shoves[next_shove].3
                    } else {
                        "Down. Past this a step is needed, and this controller cannot take one."
                    },
                );
            }
            next_shove += 1;
            shove_at = t + 0.5;
        }
        tick += 1;
        if next_shove >= shoves.len() || fell_at.is_some_and(|f| t > f + 3.0) {
            break;
        }
        assert!(world.step(DT)?.is_complete());
    }
    let s = State::read(&world, &body);
    Ok(Scene {
        meta: Default::default(),
        id: "stand",
        title: "Standing",
        blurb: format!(
            "A 14-part humanoid stands on joint motors with a balance loop at the ankles, then is shoved harder. Largest shove survived: {survived:.0} N·s. Ends {}.",
            if standing(&s) {
                "standing"
            } else {
                "on the floor"
            }
        ),
        target: [0.0, 0.9, 0.0],
        distance: 3.6,
        height: 1.3,
        follow: false,
        recorder: rec,
    })
}

/// The scripted climb attempt from the spike, as it is.
/// Where a trained standing policy is kept for the demo, when there is one.
pub fn stand_policy_path() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../policies/stand.gmpl")
}

/// The learned stander on the shove ladder, beside the hand-written one on the same ladder
/// in the same run; the captions and the blurb say what each survived.
fn learned_stand() -> Result<Scene, Box<dyn std::error::Error>> {
    let policy = Policy::load(&stand_policy_path())?;
    let mut rec = Recorder::new(DT, 0.001);
    rec.caption(
        0.0,
        "The same body and motors. The joint targets now come from a policy trained in this physics, not a hand-written rule.",
    );
    let learned = learn::ladder(&policy, 1.0, false, Some(&mut rec))?;
    let by_hand = stand::survive(3.0, 1.2, 0.35, 0.0, false)?;
    let fresh = learn::episodes(&policy, 1.0, crate::env::Task::Stand, 20).full;
    let said = |n: f32| {
        if n < 0.0 {
            "fell on its own".to_string()
        } else if n == 0.0 {
            "went down at the first shove, 30 N·s".to_string()
        } else {
            format!("survived up to {n:.0} N·s")
        }
    };
    let end = rec.frames() as f32 * DT;
    rec.caption(
        end - 0.05,
        format!(
            "The policy {}. The hand-written controller on the same ladder {}. On twenty fresh ten-second episodes of random shoves, 20 to 120 N·s every two seconds, the policy stayed up through {fresh}.",
            said(learned),
            said(by_hand)
        ),
    );
    Ok(Scene {
        meta: Default::default(),
        id: "learned",
        title: "Standing, learned",
        blurb: format!(
            "The shove ladder: 30, 60, 90, 120, 160, 200, 240 N·s at the chest, forward, backward, sideways in turn, three seconds to recover after each. Learned: {}. By hand: {}. Fresh random-shove episodes stood through: {fresh} of 20.",
            said(learned),
            said(by_hand)
        ),
        target: [0.0, 0.9, 0.0],
        distance: 3.2,
        height: 1.2,
        follow: false,
        recorder: rec,
    })
}

/// Where a trained climbing policy is kept for the demo, when there is one.
pub fn climb_policy_path() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../policies/climb.gmpl")
}

/// The learned climber: of the twenty measured episodes (`learn::episodes`, seeds from
/// 10,000, in order), the first that climbed and then stood the full ten seconds, recorded;
/// the captions say how many before it climbed and fell, and the blurb gives the count over
/// all twenty. If none stood, the first episode is recorded.
fn learned_climb() -> Result<Scene, Box<dyn std::error::Error>> {
    use crate::env::{Env, Task};
    let policy = Policy::load(&climb_policy_path())?;
    let fresh = learn::episodes(&policy, 1.0, Task::Climb, 20);
    // Find the episode to show: run the measured seeds in order, unrecorded.
    let mut seed = 10_000u64;
    let mut skipped = 0u32;
    for i in 0..20u64 {
        let mut probe = Env::with_step(10_000 + i, policy.repeat, step::STEP_HEIGHT);
        let mut obs = probe.observe();
        let mut decisions = 0u32;
        let stood = loop {
            let s = probe.step(&policy.act(&obs));
            decisions += 1;
            if s.done {
                break decisions * policy.repeat >= crate::env::EPISODE_TICKS;
            }
            obs = s.obs;
        };
        if stood && probe.climbed() {
            seed = 10_000 + i;
            skipped = i as u32;
            break;
        }
    }
    let mut env = Env::with_step(seed, policy.repeat, step::STEP_HEIGHT);
    let mut rec = Recorder::new(DT, 0.001);
    rec.fixed(
        &env.world,
        env.ground()[1],
        Kind::Box,
        [1.0, step::STEP_HEIGHT / 2.0, 0.5],
        colour::BLOCK,
    );
    rec.humanoid(&env.body, colour::JACKET);
    rec.caption(
        0.0,
        "The 25 cm step again. The joint targets come from a policy trained on this task; the body still moves only by torque and contact.",
    );
    let start = State::read(&env.world, &env.body).pos[h::PELVIS].y;
    let mut obs = env.observe();
    let mut peak = 0.0f32;
    let mut climbed_at: Option<f32> = None;
    let mut t = 0.0f32;
    loop {
        let action = policy.act(&obs);
        // Record every tick of the decision, as the env steps them.
        let s = env.step_recording(&action, &mut rec);
        t += policy.repeat as f32 * DT;
        let state = State::read(&env.world, &env.body);
        peak = peak.max(state.pos[h::PELVIS].y - start);
        if climbed_at.is_none() && env.climbed() {
            climbed_at = Some(t);
            rec.caption(t, "Both feet on the step, upright.");
        }
        if s.done {
            break;
        }
        obs = s.obs;
    }
    let state = State::read(&env.world, &env.body);
    let verdict = match climbed_at {
        Some(at) if standing(&state) => format!("Climbed at {at:.1} s and stayed up."),
        Some(at) => format!("Climbed at {at:.1} s, then fell."),
        None => format!("Did not climb: pelvis peaked {peak:.2} m above its start."),
    };
    rec.caption(t - 0.05, verdict.clone());
    let which = match skipped {
        0 => "The first of the twenty measured episodes.".to_string(),
        1 => "Measured episode 2 of twenty; episode 1 climbed and then fell.".to_string(),
        n => format!(
            "Measured episode {} of twenty; the {n} before it climbed and then fell.",
            n + 1
        ),
    };
    rec.caption(0.6, which.clone());
    Ok(Scene {
        meta: Default::default(),
        id: "learned-climb",
        title: "Step, learned",
        blurb: format!(
            "{verdict} {which} Over the twenty the policy climbed {} times and stood the full ten seconds {} times.",
            fresh.climbed, fresh.full
        ),
        target: [0.0, 0.7, 0.4],
        distance: 3.4,
        height: 1.1,
        follow: false,
        recorder: rec,
    })
}

/// The capsule man's walking policies, kept for reference in `policies/capsule/walk*.gmpl`
/// (the earlier demos' walkers, `lab demo legacy`), in name order. Each carries the clip it
/// tracks and its correction share (GMPL version 3); a version 2 file tracks the procedural
/// walk.
pub fn walk_policy_paths() -> Vec<std::path::PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../policies/capsule");
    let mut out: Vec<_> = std::fs::read_dir(&dir)
        .map(|d| {
            d.filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| {
                    p.extension().is_some_and(|x| x == "gmpl")
                        && p.file_stem()
                            .and_then(|s| s.to_str())
                            .is_some_and(|s| s.starts_with("walk"))
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}

/// A scene id from a file stem: lower case, dashes.
fn slug(stem: &str) -> String {
    stem.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect()
}

/// Ten seconds of the walk task under `driver`, recorded: the body, the captions `open`
/// at the start and the verdict at the end. Returns the scene's recorder, how long it
/// stayed up, and how far the pelvis went.
fn record_walk(
    driver: learn::Driver,
    seed: u64,
    open: &str,
    clip: Option<Clip>,
    share: Option<f32>,
    body: Option<Arc<h::Spec>>,
) -> Result<(Recorder, f32, f32, bool), Box<dyn std::error::Error>> {
    use crate::env::{Env, Task};
    let (mode, repeat) = match driver {
        learn::Driver::Policy(p) => (p.mode, p.repeat),
        learn::Driver::Nobody { mode, repeat } => (mode, repeat),
    };
    let mut env = Env::new(seed, Task::Walk, repeat);
    if let Some(b) = body {
        env.set_body(b);
    }
    env.set_mode(mode);
    if let Some(c) = clip {
        env.set_clip(c);
    }
    if let Some(s) = share {
        env.set_share(s);
    }
    let mut rec = Recorder::new(DT, 0.001);
    rec.humanoid(&env.body, colour::JACKET);
    rec.caption(0.0, open);
    let mut pilot = match driver {
        learn::Driver::Policy(p) => Some(learn::Pilot::for_env(p, 1.0)),
        learn::Driver::Nobody { .. } => None,
    };
    let zero = vec![0.0f32; learn::ACT_LEN];
    let mut obs = env.observe();
    let mut t = 0.0f32;
    loop {
        let action = match pilot.as_mut() {
            Some(p) => p.decide(&obs).to_vec(),
            None => zero.clone(),
        };
        let s = env.step_recording(&action, &mut rec);
        t += repeat as f32 * DT;
        if s.done {
            break;
        }
        obs = s.obs;
    }
    let state = State::read(&env.world, &env.body);
    let went = state.pos[h::PELVIS].z;
    let up = standing_for(&state, env.spec());
    Ok((rec, t, went, up))
}

/// A clip fed straight to the motors, nobody balancing: what animation alone does to a
/// body that is fully physical.
fn clip_alone(clip: Clip, id: String, title: String) -> Result<Scene, Box<dyn std::error::Error>> {
    clip_alone_on(None, clip, id, title, false)
}

/// `clip_alone` on `body` (the default body when `None`); `own` when the clip is the
/// model's own animation rather than a capture.
fn clip_alone_on(
    body: Option<Arc<h::Spec>>,
    clip: Clip,
    id: String,
    title: String,
    own: bool,
) -> Result<Scene, Box<dyn std::error::Error>> {
    let driver = learn::Driver::Nobody {
        mode: crate::policy::Mode::Track,
        repeat: 2,
    };
    let what = match &clip {
        Clip::Data(_) if own => {
            "The model's own animation (the game's frames, read joint by joint) fed straight to the motors. Nothing balances it."
        }
        Clip::Data(_) => {
            "A real person's walk cycle (motion capture, retargeted joint by joint) fed straight to the motors. Nothing balances it."
        }
        _ => {
            "A walk cycle, hand-made with human amplitudes, fed straight to the motors. Nothing balances it."
        }
    };
    let body_name = body
        .as_ref()
        .map(|b| body_stem(b))
        .unwrap_or_else(|| "capsule".to_string());
    let (mut rec, t, went, up) = record_walk(driver, 10_000, what, Some(clip.clone()), None, body)?;
    let verdict = if up {
        format!("Still up after {t:.1} s, {went:.2} m along.")
    } else {
        format!(
            "Down after {t:.1} s. The clip says where the legs want to go; it cannot say how to stay up."
        )
    };
    rec.caption(t - 0.05, verdict.clone());
    Ok(Scene {
        meta: Meta {
            body: body_name,
            kind: "clip",
            clip: match &clip {
                Clip::Data(d) => clip_stem(&d.name),
                _ => "hand-made".to_string(),
            },
            reach: None,
            clip_speed: Some(clip.speed()),
            speed: None,
        },
        id: Box::leak(id.into_boxed_str()),
        title: Box::leak(title.into_boxed_str()),
        blurb: format!(
            "The reference walk, {}, on the physical body with no controller around it: {verdict}",
            clip.name()
        ),
        target: [0.0, 0.9, 0.0],
        distance: 3.4,
        height: 1.2,
        follow: true,
        recorder: rec,
    })
}

/// A learned walker: a policy trained to stay near its clip and make its speed, correcting
/// the clip by up to its share of each joint's range; the first of the measured episodes,
/// recorded, with the twenty's numbers in the blurb.
fn learned_walker(path: &Path) -> Result<Scene, Box<dyn std::error::Error>> {
    use crate::env::Task;
    let policy = Policy::load(path)?;
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("walk");
    let clip = policy.clip_handle()?.unwrap_or_else(|| Task::Walk.clip());
    let body = policy.body_handle()?;
    let body_name = body_stem(&body);
    let fresh = learn::episodes(&policy, 1.0, Task::Walk, 20);
    // Metres over ten-second episodes: the mean speed made, the number a title carries.
    let speed = fresh.distance / (crate::env::EPISODE_TICKS as f32 * crate::world::DT);
    // What the file name says it is: a walk, a run, or standing to an idle or a sleep (the
    // walk task on a clip that goes nowhere).
    let (kind, what): (&'static str, &str) = if stem.starts_with("run") {
        ("run", "run")
    } else if stem.starts_with("idle") {
        ("idle", "idle")
    } else if stem.starts_with("sleep") {
        ("sleep", "asleep on its feet")
    } else {
        ("walk", "walk")
    };
    let (mut rec, t, went, up) = record_walk(
        learn::Driver::Policy(&policy),
        10_000,
        "The same clip, with a policy trained in this physics turning each joint a little further to keep the body up and at speed.",
        Some(clip.clone()),
        Some(policy.share),
        Some(body.clone()),
    )?;
    let verdict = if up {
        format!(
            "Still up after {t:.1} s, {went:.2} m along ({:.2} m/s).",
            went / t.max(0.01)
        )
    } else {
        format!("Down after {t:.1} s, {went:.2} m along.")
    };
    rec.caption(t - 0.05, verdict.clone());
    Ok(Scene {
        meta: Meta {
            body: body_name.clone(),
            kind,
            clip: match &clip {
                Clip::Data(d) => clip_stem(&d.name),
                _ => "hand-made".to_string(),
            },
            reach: Some(policy.share),
            clip_speed: Some(clip.speed()),
            speed: Some(speed),
        },
        id: Box::leak(format!("learned-{}-{}", slug(&body_name), slug(stem)).into_boxed_str()),
        title: Box::leak(
            format!(
                "{}: {}, learned on {}, reach {:.2}, {:.2} m/s{}",
                body_name,
                what,
                match &clip {
                    Clip::Data(d) => clip_stem(&d.name),
                    _ => "hand-made clip".to_string(),
                },
                policy.share,
                speed,
                // A variant's tag after the clip in the file name, unless it only says the
                // reach (`r025`).
                match stem.rsplit_once('-') {
                    Some((_, tag))
                        if !tag.starts_with('r')
                            || !tag[1..].chars().all(|c| c.is_ascii_digit()) =>
                    {
                        if tag.chars().any(|c| c.is_ascii_alphabetic()) && !tag.contains('_') {
                            format!(" ({tag})")
                        } else {
                            String::new()
                        }
                    }
                    _ => String::new(),
                }
            )
            .into_boxed_str(),
        ),
        blurb: format!(
            "Tracking {} with a correction share of {:.2}. {verdict} Over twenty fresh ten-second episodes: {} stayed up, mean {:.2} m forward, {:.2} rad rms from the clip.",
            clip.name(),
            policy.share,
            fresh.full,
            fresh.distance,
            fresh.pose_error.sqrt()
        ),
        target: [0.0, 0.9, 0.0],
        distance: 3.4,
        height: 1.2,
        follow: true,
        recorder: rec,
    })
}

fn step_attempt() -> Result<Scene, Box<dyn std::error::Error>> {
    let mut rec = Recorder::new(DT, 0.001);
    let outcome = step::attempt(1.0, Some(&mut rec))?;
    Ok(Scene {
        meta: Default::default(),
        id: "step",
        title: "Step, scripted",
        blurb: format!(
            "The spike's fixed sequence of poses: shift, lift, reach, plant, push. The pelvis rose {:.2} m at most of the 0.25 needed; {}.",
            outcome.peak,
            if outcome.climbed {
                "climbed"
            } else {
                "did not climb"
            }
        ),
        target: [0.0, 0.8, 0.3],
        distance: 3.4,
        height: 1.0,
        follow: false,
        recorder: rec,
    })
}

/// The closed-loop climb, as it stands.
fn climb_scene() -> Result<Scene, Box<dyn std::error::Error>> {
    let mut rec = Recorder::new(DT, 0.001);
    let plan = climb::Plan::default();
    let out = climb::attempt(&plan, Some(&mut rec), false)?;
    Ok(Scene {
        meta: Default::default(),
        id: "climb",
        title: "Step, closed loop",
        blurb: format!(
            "A foot aimed at the step and swung there, then both legs push the pelvis over it, legs shaped by inverse kinematics every tick from where the body is. The pelvis rose {:.2} m at most of the 0.25 needed; {}.",
            out.peak,
            if out.climbed {
                "climbed"
            } else {
                "did not climb yet"
            }
        ),
        target: [0.0, 0.8, 0.3],
        distance: 3.4,
        height: 1.0,
        follow: false,
        recorder: rec,
    })
}

/// A hundred driven humanoids, shoved.
fn horde() -> Result<Scene, Box<dyn std::error::Error>> {
    let mut rec = Recorder::new(DT * 2.0, 0.002);
    let count = 100;
    let out = horde::scene(count, 1.0, 11, 480, 7, Some((&mut rec, 2)));
    rec.caption(
        0.0,
        format!(
            "{count} humanoids: {} bodies, {} motorised joints.",
            out.bodies,
            count * 13
        ),
    );
    rec.caption(
        1.0,
        "Everyone is shoved, 0 to 300 N·s in a random direction.",
    );
    rec.caption(
        3.0,
        format!(
            "Step cost on 11 cores: {:.2} ms p50, {:.2} ms p95. The controller adds {:.0} µs per humanoid.",
            out.step.p50_ms,
            out.step.p95_ms,
            out.control.mean_ms * 1000.0 / count as f64
        ),
    );
    rec.caption(
        6.0,
        if out.standing == 0 {
            "None standing at the end: the fallen take the rest down with them.".to_string()
        } else {
            format!("{} still standing at the end.", out.standing)
        },
    );
    Ok(Scene {
        meta: Default::default(),
        id: "horde",
        title: "Horde",
        blurb: format!(
            "{count} driven ragdolls ({} bodies) shoved so about half fall and pile: {:.2} ms per step on 11 worker threads.",
            out.bodies, out.step.p50_ms
        ),
        target: [0.0, 0.6, 0.0],
        distance: 13.0,
        height: 7.0,
        follow: false,
        recorder: rec,
    })
}

/// The slab wall on breakable welds, hit by a cannonball.
fn wall() -> Result<Scene, Box<dyn std::error::Error>> {
    let mut rec = Recorder::new(DT, 0.002);
    let out = glue::scene(Some(&mut rec), false)?;
    rec.caption(
        0.0,
        format!(
            "{} concrete slabs of {:.0} kg on {} welds. Each weld's load is read from the solver every tick.",
            out.slabs, glue::SLAB_MASS, out.welds
        ),
    );
    rec.caption(
        1.0,
        "A 300 kg ball at 30 m/s: a small car's worth of momentum.",
    );
    rec.caption(
        2.2,
        format!(
            "{} welds broke over their {:.0} kN limit; {} slabs fell or tipped. Nothing was scripted.",
            out.broken,
            glue::BREAK_FORCE / 1000.0,
            out.fallen
        ),
    );
    Ok(Scene {
        meta: Default::default(),
        id: "wall",
        title: "Slab wall",
        blurb: format!(
            "A wall of {} slabs welded together; welds break when the solver reports more than they hold. {} broke, {} slabs fell.",
            out.slabs, out.broken, out.fallen
        ),
        target: [0.0, 1.0, 0.0],
        distance: 9.0,
        height: 3.5,
        follow: false,
        recorder: rec,
    })
}

/// Two node-and-beam cubes, rubbery and stiff, dropped on slab edges, then a brick on each.
fn beams() -> Result<Scene, Box<dyn std::error::Error>> {
    let mut world = new_world(2)?;
    floor(&mut world)?;
    let mut rec = Recorder::new(DT, 0.001);
    let setups = [
        (-1.6f32, 1.0e-4f32, colour::SOFT_A),
        (1.6, 1.0e-6, colour::SOFT_B),
    ];
    let mut cubes = Vec::new();
    for (x, compliance, tint) in setups {
        let slab = block(&mut world, Vec3::new(0.6, 0.15, 1.0), x + 0.8, 0.0)?;
        rec.fixed(&world, slab, Kind::Box, [0.6, 0.15, 1.0], colour::BLOCK);
        let (shared, faces) = soft::cube(compliance)?;
        let id = world.create_soft_body(
            &shared,
            &SoftBodySettings::default()
                .position(RVec3::new(x, 2.5, 0.0))
                .num_iterations(8)
                .friction(0.6),
        )?;
        rec.soft(id, soft::N * soft::N * soft::N, faces, tint);
        cubes.push((x, id));
    }
    rec.caption(
        0.0,
        format!(
            "Two node-and-beam cubes, {} nodes and {} beams each: the shape of a BeamNG body. Left is rubbery, right is stiff.",
            soft::N * soft::N * soft::N,
            soft::beam_count()
        ),
    );
    rec.caption(
        1.2,
        "Dropped on a slab edge: they tumble, flex and keep their shape.",
    );
    let brick_shape = Shape::new_box(oxijolt::Vec3::new(0.3, 0.3, 0.3))?;
    let mut bricks = Vec::new();
    let mut results = Vec::new();
    for tick in 0..(9.0 / DT) as usize {
        let t = tick as f32 * DT;
        if tick == (4.0 / DT) as usize {
            for (_, id) in &cubes {
                let (_, top, centre) = soft::extent(&world, *id);
                let brick = world.create_body(
                    &brick_shape,
                    &BodySettings::new_dynamic()
                        .position(RVec3::new(centre.x, top + 0.3 + 1.0, centre.z))
                        .mass(40.0)
                        .motion_quality(MotionQuality::LinearCast),
                )?;
                rec.rigid(brick, Kind::Box, [0.3, 0.3, 0.3], colour::BRICK);
                bricks.push(brick);
            }
            rec.caption(t, "A 40 kg brick dropped on each from a metre up.");
        }
        if tick == (7.0 / DT) as usize {
            for ((_, id), brick) in cubes.iter().zip(&bricks) {
                let (_, top, _) = soft::extent(&world, *id);
                let y = world.body(*brick)?.position().y;
                results.push(if y > top - 0.05 {
                    "carried"
                } else if y < 0.35 {
                    "fell through"
                } else {
                    "sank in"
                });
            }
            rec.caption(
                t,
                format!(
                    "Rubbery: brick {}. Stiff: brick {}. Jolt soft bodies collide by vertex only, so a car body gets a rigid hull for collision and the beams for crumple.",
                    results[0], results[1]
                ),
            );
        }
        rec.capture(&world);
        assert!(world.step(DT)?.is_complete());
    }
    Ok(Scene {
        meta: Default::default(),
        id: "beams",
        title: "Beam cubes",
        blurb: format!(
            "Node-and-beam soft bodies, rubbery and stiff, dropped on an edge and then loaded with a 40 kg brick: {} and {}.",
            results[0], results[1]
        ),
        target: [0.0, 0.8, 0.0],
        distance: 6.5,
        height: 2.5,
        follow: false,
        recorder: rec,
    })
}

/// The bodies the demo shows: every `bodies/*.gmbd`, in name order. The capsule man has no
/// file and is not shown; his policies stay in `policies/capsule` for reference.
pub fn body_paths() -> Vec<std::path::PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bodies");
    let mut out: Vec<_> = std::fs::read_dir(&dir)
        .map(|d| {
            d.filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.extension().is_some_and(|x| x == "gmbd"))
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}

/// A body's short name: its file's stem (`capsule` for the built-in one).
fn body_stem(spec: &h::Spec) -> String {
    Path::new(&spec.name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(&spec.name)
        .to_string()
}

/// The crawling policies of a body: `policies/<body>/crawl*.gmpl`, in name order.
fn crawl_policies_for(body: &str) -> Vec<std::path::PathBuf> {
    let dir = repo_root().join("policies").join(body);
    let mut out: Vec<_> = std::fs::read_dir(&dir)
        .map(|d| {
            d.filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| {
                    p.extension().is_some_and(|x| x == "gmpl")
                        && p.file_stem()
                            .and_then(|s| s.to_str())
                            .is_some_and(|s| s.starts_with("crawl"))
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}

/// Whether a body file is another body with parts cut off (`gmbd-cut`).
fn is_cut(path: &Path) -> bool {
    std::fs::read(path).is_ok_and(|b| b.starts_with(b"gmbd-cut"))
}

/// The walking policies of a body: `policies/<body>/walk*.gmpl`, in name order.
fn walk_policies_for(body: &str) -> Vec<std::path::PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../policies")
        .join(body);
    let mut out: Vec<_> = std::fs::read_dir(&dir)
        .map(|d| {
            d.filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| {
                    p.extension().is_some_and(|x| x == "gmpl")
                        && p.file_stem().and_then(|s| s.to_str()).is_some_and(|s| {
                            s.starts_with("walk")
                                || s.starts_with("run")
                                || s.starts_with("steer")
                                || s.starts_with("getup")
                                || s.starts_with("idle")
                                || s.starts_with("sleep")
                        })
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}

/// The steer demo's commands: when each starts (seconds), the turn from the last heading
/// (degrees, left positive) and the speed as a share of the clip's.
const STEER_SCRIPT: [(f32, f32, f32); 5] = [
    (0.0, 0.0, 1.0),
    (2.5, 90.0, 1.0),
    (5.0, 0.0, 0.0),
    (6.5, -135.0, 0.5),
    (8.5, 0.0, 1.0),
];

/// A steerable walker: a policy trained on commands (a direction and a speed) redrawn
/// every few seconds, shown following a fixed script of them, with the twenty measured
/// episodes' numbers in the blurb.
fn learned_steer(path: &Path) -> Result<Scene, Box<dyn std::error::Error>> {
    use crate::env::{Command, Env, Task};
    let policy = Policy::load(path)?;
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("steer");
    let clip = policy.clip_handle()?.unwrap_or_else(|| Task::Steer.clip());
    let body = policy.body_handle()?;
    let body_name = body_stem(&body);
    let fresh = learn::episodes(&policy, 1.0, Task::Steer, 20);
    let mut env = Env::new(10_000, Task::Steer, policy.repeat);
    env.set_body(body.clone());
    env.set_mode(policy.mode);
    env.set_clip(clip.clone());
    env.set_share(policy.share);
    let mut rec = Recorder::new(DT, 0.001);
    rec.humanoid(&env.body, colour::JACKET);
    let mut pilot = learn::Pilot::for_env(&policy, 1.0);
    let mut yaw = 0.0f32;
    let mut next = 0usize;
    let mut obs = env.observe();
    let mut t = 0.0f32;
    let up_at_end;
    loop {
        if next < STEER_SCRIPT.len() && t >= STEER_SCRIPT[next].0 {
            let (_, turn, speed) = STEER_SCRIPT[next];
            yaw += turn.to_radians();
            env.set_command(Command::new(yaw, speed));
            rec.caption(
                t,
                match (turn as i32, speed) {
                    (0, s) if s == 0.0 => "Command: stop.".to_string(),
                    (0, s) => format!(
                        "Command: straight on at {:.0}% of the clip's speed.",
                        s * 100.0
                    ),
                    (d, s) if d > 0 => {
                        format!("Command: {d} degrees to the left, at {:.0}%.", s * 100.0)
                    }
                    (d, s) => format!(
                        "Command: {} degrees to the right, at {:.0}%.",
                        -d,
                        s * 100.0
                    ),
                },
            );
            next += 1;
        }
        let action = pilot.decide(&obs).to_vec();
        let s = env.step_recording(&action, &mut rec);
        t += policy.repeat as f32 * DT;
        if s.done {
            let state = State::read(&env.world, &env.body);
            up_at_end = standing_for(&state, env.spec());
            break;
        }
        obs = s.obs;
    }
    let verdict = if up_at_end {
        format!("Still up after {t:.1} s of commands.")
    } else {
        format!("Down after {t:.1} s.")
    };
    rec.caption(t - 0.05, verdict.clone());
    Ok(Scene {
        meta: Meta {
            body: body_name.clone(),
            kind: "steer",
            clip: match &clip {
                Clip::Data(d) => clip_stem(&d.name),
                _ => "hand-made".to_string(),
            },
            reach: Some(policy.share),
            clip_speed: Some(clip.speed()),
            speed: None,
        },
        id: Box::leak(format!("learned-{}-{}", slug(&body_name), slug(stem)).into_boxed_str()),
        title: Box::leak(
            format!(
                "{}: steered, learned on {}, reach {:.2}",
                body_name,
                match &clip {
                    Clip::Data(d) => clip_stem(&d.name),
                    _ => "hand-made clip".to_string(),
                },
                policy.share
            )
            .into_boxed_str(),
        ),
        blurb: format!(
            "A policy trained on commands it sees (a direction and a speed, redrawn every few seconds), here following a script: ahead, a left turn, a stop, a right turn at half speed, ahead. {verdict} Over twenty fresh ten-second episodes of random commands: {} stayed up, speed off the command by {:.2} m/s, facing off by {:.2} rad, {:.2} rad rms from the clip.",
            fresh.full,
            fresh.steer_speed_error,
            fresh.steer_turn_error,
            fresh.pose_error.sqrt()
        ),
        target: [0.0, 0.9, 0.0],
        distance: 3.6,
        height: 1.3,
        follow: true,
        recorder: rec,
    })
}

/// A getting-up policy: the body toppled with its motors off (the task's own start), then
/// the policy from wherever it lies; the twenty measured episodes' numbers in the blurb.
fn learned_getup(path: &Path) -> Result<Scene, Box<dyn std::error::Error>> {
    use crate::env::{Env, Task};
    let policy = Policy::load(path)?;
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("getup");
    let clip = policy.clip_handle()?.unwrap_or_else(|| Task::GetUp.clip());
    let body = policy.body_handle()?;
    let body_name = body_stem(&body);
    let fresh = learn::episodes(&policy, 1.0, Task::GetUp, 20);
    let mut env = Env::new(10_003, Task::GetUp, policy.repeat);
    env.set_body(body.clone());
    env.set_mode(policy.mode);
    env.set_clip(clip.clone());
    env.set_share(policy.share);
    let mut rec = Recorder::new(DT, 0.001);
    rec.humanoid(&env.body, colour::JACKET);
    rec.caption(
        0.0,
        if clip.lie().is_some() {
            "Laid down as its capture starts, motors off. The policy takes over from here, motors on, tracking the capture's rise."
        } else {
            "Toppled with the motors off and left to lie. The policy takes over from here, motors on, and has to get to its feet."
        },
    );
    let mut pilot = learn::Pilot::for_env(&policy, 1.0);
    let mut obs = env.observe();
    let mut t = 0.0f32;
    let mut stood_at: Option<f32> = None;
    let up_at_end;
    loop {
        let action = pilot.decide(&obs).to_vec();
        let s = env.step_recording(&action, &mut rec);
        t += policy.repeat as f32 * DT;
        if stood_at.is_none() {
            if let Some(secs) = env.got_up() {
                stood_at = Some(secs);
                rec.caption(t, format!("On its feet after {secs:.1} s."));
            }
        }
        if s.done {
            let state = State::read(&env.world, &env.body);
            up_at_end = standing_for(&state, env.spec());
            break;
        }
        obs = s.obs;
    }
    let verdict = match (stood_at, up_at_end) {
        (Some(secs), true) => format!("Up after {secs:.1} s and still standing at {t:.1} s."),
        (Some(secs), false) => format!("Up after {secs:.1} s, down again by {t:.1} s."),
        (None, _) => format!("Never got up in {t:.1} s."),
    };
    rec.caption(t - 0.05, verdict.clone());
    Ok(Scene {
        meta: Meta {
            body: body_name.clone(),
            kind: "getup",
            clip: match &clip {
                Clip::Data(d) => clip_stem(&d.name),
                _ => "stand".to_string(),
            },
            reach: Some(policy.share),
            clip_speed: Some(clip.speed()),
            speed: None,
        },
        id: Box::leak(format!("learned-{}-{}", slug(&body_name), slug(stem)).into_boxed_str()),
        title: Box::leak(
            format!(
                "{}: getting up, {}, learned, reach {:.2}",
                body_name, stem, policy.share
            )
            .into_boxed_str(),
        ),
        blurb: format!(
            "A policy trained from {} to reach its feet and stay there. {verdict} Over twenty fresh episodes: {} of 20 got to their feet, mean {:.1} s to stand, {} still up at the end.",
            if clip.lie().is_some() {
                "the floor, laid down as its capture starts and tracking the capture's rise"
            } else {
                "toppled starts (the motors cut and a shove, then left to lie)"
            },
            fresh.stood,
            fresh.stood_secs,
            fresh.full
        ),
        target: [0.0, 0.6, 0.0],
        distance: 3.4,
        height: 1.1,
        follow: true,
        recorder: rec,
    })
}

/// A crawling policy (`Task::Crawl`): the body toppled with its motors off, then the policy
/// from wherever it lies, paid only for getting along the floor; the twenty measured
/// episodes' distance in the blurb.
fn learned_crawl(path: &Path) -> Result<Scene, Box<dyn std::error::Error>> {
    use crate::env::{Env, Task};
    let policy = Policy::load(path)?;
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("crawl");
    let body = policy.body_handle()?;
    let body_name = body_stem(&body);
    let fresh = learn::episodes(&policy, 1.0, Task::Crawl, 20);
    let mut env = Env::new(10_004, Task::Crawl, policy.repeat);
    env.set_body(body.clone());
    env.set_mode(policy.mode);
    if let Some(clip) = policy.clip_handle()? {
        env.set_clip(clip);
    }
    env.set_share(policy.share);
    // The limbs it has lost, by the part each was cut at.
    let lost = |a: usize, b: usize| (body.parts[a].cut, body.parts[b].cut);
    let mut cut: Vec<&str> = Vec::new();
    match lost(h::THIGH_L, h::THIGH_R) {
        (true, true) => cut.push("legs"),
        (true, false) => cut.push("left leg"),
        (false, true) => cut.push("right leg"),
        _ => {}
    }
    match lost(h::UPPER_ARM_L, h::UPPER_ARM_R) {
        (true, true) => cut.push("arms"),
        (true, false) => cut.push("left arm"),
        (false, true) => cut.push("right arm"),
        _ => {}
    }
    let mut rec = Recorder::new(DT, 0.001);
    rec.humanoid(&env.body, colour::JACKET);
    rec.caption(
        0.0,
        "Toppled with the motors off and left to lie. The policy takes over here; it was never shown how to move, only paid for getting along the floor one way.",
    );
    let mut pilot = learn::Pilot::for_env(&policy, 1.0);
    let mut obs = env.observe();
    let mut t = 0.0f32;
    loop {
        let action = pilot.decide(&obs).to_vec();
        let s = env.step_recording(&action, &mut rec);
        t += policy.repeat as f32 * DT;
        if s.done {
            break;
        }
        obs = s.obs;
    }
    let went = env.went();
    let verdict = format!("{went:.2} m in {t:.1} s.");
    rec.caption(t - 0.05, verdict.clone());
    let without = if cut.is_empty() {
        "the whole body".to_string()
    } else {
        format!("no {}", cut.join(" and no "))
    };
    Ok(Scene {
        meta: Meta {
            body: body_name.clone(),
            kind: "crawl",
            clip: String::new(),
            reach: None,
            clip_speed: None,
            speed: Some(fresh.distance / (crate::env::EPISODE_TICKS as f32 * DT)),
        },
        id: Box::leak(format!("learned-{}-{}", slug(&body_name), slug(stem)).into_boxed_str()),
        title: Box::leak(
            format!(
                "{body_name}: {}, learned with no capture, {:.2} m in 10 s",
                if stem.contains("fours") {
                    "on all fours"
                } else {
                    "crawling"
                },
                fresh.distance
            )
            .into_boxed_str(),
        ),
        blurb: format!(
            "A policy trained from nothing on {body_name} ({without}): no capture to follow, only paid for its speed along the floor one way, less what effort and jerk cost. It found this way by itself. {verdict} Over twenty fresh episodes from the floor: {:.2} m in 10 s on average.",
            fresh.distance
        ),
        target: [0.0, 0.3, 0.0],
        distance: 3.4,
        height: 1.4,
        follow: true,
        recorder: rec,
    })
}

/// A body with its motors off, dropped from half a metre with a push: what it is made of,
/// and what it does with nothing driving it.
fn dropped(path: &Path) -> Result<Scene, Box<dyn std::error::Error>> {
    let spec = Arc::new(h::Spec::load(path)?);
    let name = body_stem(&spec);
    let mut world = new_world(1)?;
    floor(&mut world)?;
    let settings = h::settings_for(&spec, 0.0, true);
    let body = h::spawn_with(
        &mut world,
        spec.clone(),
        &settings,
        Vec3::new(0.0, 0.5, 0.0),
        0.5,
    )?;
    let faces: usize = spec
        .parts
        .iter()
        .map(|p| p.mesh.as_ref().map_or(0, |m| m.faces.len()))
        .sum();
    let mut rec = Recorder::new(DT, 0.001);
    rec.humanoid(&body, colour::JACKET);
    rec.caption(
        0.0,
        format!(
            "{name}: fourteen rigid pieces cut from the model, {:.2} m tall, {:.0} kg, {faces} faces. Motors off. Dropped from half a metre with a shove.",
            spec.height(),
            spec.mass
        ),
    );
    if let Ok(mut b) = world.body_mut(body.parts[h::CHEST]) {
        let _ = b.add_impulse(oxijolt::Vec3::new(-20.0, 0.0, 30.0));
    }
    let mut still_since: Option<f32> = None;
    let mut rested_at: Option<f32> = None;
    let frames = (5.0 / DT) as usize;
    for tick in 0..frames {
        rec.capture(&world);
        assert!(world.step(DT)?.is_complete());
        let t = (tick + 1) as f32 * DT;
        let state = State::read(&world, &body);
        let fastest = state.vel.iter().map(|v| v.length()).fold(0.0, f32::max);
        if fastest < 0.05 {
            still_since.get_or_insert(t);
            if rested_at.is_none() && t - still_since.unwrap() > 0.5 {
                rested_at = Some(still_since.unwrap());
            }
        } else {
            still_since = None;
        }
    }
    let verdict = match rested_at {
        Some(t) => format!("At rest after {t:.1} s."),
        None => "Still moving after 5 s.".to_string(),
    };
    rec.caption(4.95, verdict.clone());
    Ok(Scene {
        meta: Meta {
            body: name.clone(),
            kind: "drop",
            ..Default::default()
        },
        id: Box::leak(format!("body-{}", slug(&name)).into_boxed_str()),
        title: Box::leak(format!("{name}: dropped").into_boxed_str()),
        blurb: format!(
            "{name} with the motors off, dropped from half a metre: {:.2} m tall, {:.0} kg, {faces} faces in fourteen rigid pieces. {verdict}",
            spec.height(),
            spec.mass
        ),
        target: [0.0, 0.5, 0.0],
        distance: 3.2,
        height: 1.0,
        follow: false,
        recorder: rec,
    })
}

/// The scenes of the earlier demos (the capsule man, the horde, the wall, the beams), kept
/// recordable as `lab demo legacy`.
fn legacy_builders() -> Vec<(String, Build)> {
    let plain = |f: fn() -> Result<Scene, Box<dyn std::error::Error>>| -> Build { Box::new(f) };
    let mut builders: Vec<(String, Build)> = vec![
        ("stand".into(), plain(stand)),
        ("step".into(), plain(step_attempt)),
        ("climb".into(), plain(climb_scene)),
        ("horde".into(), plain(horde)),
        ("wall".into(), plain(wall)),
        ("beams".into(), plain(beams)),
    ];
    if climb_policy_path().exists() {
        builders.insert(3, ("learned-climb".into(), plain(learned_climb)));
    }
    if stand_policy_path().exists() {
        builders.insert(1, ("learned".into(), plain(learned_stand)));
    }
    let mut at = builders
        .iter()
        .position(|(n, _)| n == "horde")
        .unwrap_or(builders.len());
    let mut clips: Vec<(String, Clip)> = vec![("procedural".into(), Clip::Walk)];
    let policies = walk_policy_paths();
    for p in &policies {
        if let Ok(policy) = Policy::load(p) {
            if let Ok(Some(c)) = policy.clip_handle() {
                let key = c.file_name();
                if !clips.iter().any(|(k, _)| *k == key) {
                    clips.push((key, c));
                }
            }
        }
    }
    for (key, clip) in clips {
        let stem = Path::new(&key)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(&key)
            .to_string();
        let id = if key == "procedural" {
            "walk-clip".to_string()
        } else {
            format!("clip-{}", slug(&stem))
        };
        let title = if key == "procedural" {
            "Walk, clip alone".to_string()
        } else {
            format!("Walk, clip alone: {}", stem.trim_start_matches("walk-"))
        };
        builders.insert(
            at,
            (
                id.clone(),
                Box::new(move || clip_alone(clip.clone(), id.clone(), title.clone())),
            ),
        );
        at += 1;
    }
    for p in policies {
        let stem = p
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("walk")
            .to_string();
        builders.insert(
            at,
            (
                format!("learned-{}", slug(&stem)),
                Box::new(move || learned_walker(&p)),
            ),
        );
        at += 1;
    }
    builders
}

/// A body with no walker yet, shown for what it is: hung in zero gravity with its motors
/// holding the standing pose, turned once around in eight seconds.
fn float(path: &Path) -> Result<Scene, Box<dyn std::error::Error>> {
    let spec = Arc::new(h::Spec::load(path)?);
    let name = body_stem(&spec);
    let mut world = new_world(1)?;
    world.set_gravity(oxijolt::Vec3::new(0.0, 0.0, 0.0))?;
    let settings = h::settings_for(&spec, 1.0, true);
    let body = h::spawn_with(&mut world, spec.clone(), &settings, Vec3::ZERO, 0.0)?;
    let faces: usize = spec
        .parts
        .iter()
        .map(|p| p.mesh.as_ref().map_or(0, |m| m.faces.len()))
        .sum();
    let mut rec = Recorder::new(DT, 0.001);
    rec.humanoid(&body, colour::JACKET);
    rec.caption(
        0.0,
        format!(
            "{name}: fourteen rigid pieces cut from the model, {:.2} m tall, {:.0} kg, {faces} faces. No walker trained on it yet; gravity off, the motors hold the standing pose.",
            spec.height(),
            spec.mass
        ),
    );
    let seconds = 8.0f32;
    let omega = Vec3::new(0.0, std::f32::consts::TAU / seconds, 0.0);
    let pose = Clip::Stand.pose(0.0, 0.0);
    for tick in 0..(seconds / DT) as usize {
        let state = State::read(&world, &body);
        learn::act(
            crate::policy::Mode::Targets,
            &mut world,
            &body,
            &state,
            &pose,
        )?;
        // A turntable: every part moves as one rigid turn about the pelvis's vertical.
        let centre = state.pos[h::PELVIS];
        for (i, id) in body.parts.iter().enumerate() {
            let mut b = world.body_mut(*id)?;
            b.set_linear_velocity(omega.cross(state.pos[i] - centre).into())?;
            b.set_angular_velocity(omega.into())?;
        }
        if tick.is_multiple_of(2) {
            rec.capture(&world);
        }
        assert!(world.step(DT)?.is_complete());
    }
    Ok(Scene {
        meta: Meta {
            body: name.clone(),
            kind: "float",
            ..Default::default()
        },
        id: Box::leak(format!("body-{}", slug(&name)).into_boxed_str()),
        title: Box::leak(format!("{name}: no walker yet").into_boxed_str()),
        blurb: format!(
            "{name}, {:.2} m tall, {:.0} kg, {faces} faces in fourteen rigid pieces, turned once around in zero gravity. No walker has been trained on it yet.",
            spec.height(),
            spec.mass
        ),
        target: [0.0, 0.9, 0.0],
        distance: 3.4,
        height: 1.1,
        follow: false,
        recorder: rec,
    })
}

/// A crowd of `count` on `cast`'s walkers (`crowd::scene`): every body of the cast in
/// turn, each on one of its walkers drawn at random, facing a random way.
fn crowd_scene(
    cast: Vec<crowd::Cast>,
    count: usize,
    id: String,
    title: String,
    who: String,
) -> Result<Scene, Box<dyn std::error::Error>> {
    let walkers: usize = cast.iter().map(|c| c.policies.len()).sum();
    let mut rec = Recorder::new(DT * 2.0, 0.001);
    let seconds = 12.0f32;
    let out = crowd::scene(
        &cast,
        count,
        7,
        (seconds / DT) as usize,
        Some((&mut rec, 2)),
    )?;
    rec.caption(
        0.0,
        format!(
            "{count} {who}, each on one of {walkers} learned walker{}, from a random point in its stride, facing a random way. Every walker was trained alone; nothing trained them for each other.",
            if walkers == 1 { "" } else { "s" }
        ),
    );
    let verdict = format!(
        "{} of {count} still on their feet after {seconds:.0} s; {:.2} m/s each along their own way, on average.",
        out.up, out.speed
    );
    rec.caption(seconds - 0.1, verdict.clone());
    Ok(Scene {
        meta: Meta {
            body: who
                .strip_prefix("copies of ")
                .unwrap_or("everyone")
                .to_string(),
            kind: "crowd",
            ..Default::default()
        },
        id: Box::leak(id.into_boxed_str()),
        title: Box::leak(title.into_boxed_str()),
        blurb: format!(
            "{count} {who} walking at once in one world on the same {walkers} learned walker{}, random headings and phases; they bump, block and trip each other, which nothing trained them for. {verdict}",
            if walkers == 1 { "" } else { "s" }
        ),
        target: [0.0, 0.8, 0.0],
        distance: 13.0,
        height: 6.5,
        follow: false,
        recorder: rec,
    })
}

/// Every walker trained on `stem`, loaded.
fn load_walkers(stem: &str) -> Vec<Policy> {
    walk_policies_for(stem)
        .iter()
        .filter_map(|p| Policy::load(p).ok())
        .collect()
}

/// A body's own animations: `clips/walk-<body>.gmcl` and `clips/run-<body>.gmcl`, the
/// model's game animation read into clips, when they exist.
fn own_clips(stem: &str) -> Vec<(String, Clip)> {
    ["walk", "run"]
        .iter()
        .filter_map(|kind| {
            let name = format!("clips/{kind}-{stem}.gmcl");
            match Clip::from_name(&name) {
                Ok(Some(c)) if repo_root().join(&name).exists() => Some((kind.to_string(), c)),
                _ => None,
            }
        })
        .collect()
}

/// The demo: a crowd of every body that walks, then each body's own animation alone (for
/// the comparison with what it learned), its learned walkers and a crowd of its own, then
/// the bodies no walker has been trained on yet, floating.
fn body_builders() -> Vec<(String, Build)> {
    let mut builders: Vec<(String, Build)> = Vec::new();
    let mut floats: Vec<(String, Build)> = Vec::new();
    let mut walking: Vec<(String, std::path::PathBuf)> = Vec::new();
    for path in body_paths() {
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("body")
            .to_string();
        for p in crawl_policies_for(&stem) {
            let pstem = p
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("crawl")
                .to_string();
            builders.push((
                format!("learned-{}-{}", slug(&stem), slug(&pstem)),
                Box::new(move || learned_crawl(&p)),
            ));
        }
        // A cut body shows what it learned and nothing else: no floating, no crowd.
        if is_cut(&path) {
            continue;
        }
        let policies = walk_policies_for(&stem);
        let mut own: Vec<(String, Build)> = Vec::new();
        for (kind, clip) in own_clips(&stem) {
            let id = format!("clip-{}-{kind}", slug(&stem));
            let title = format!("{stem}: its own {kind}, clip alone");
            let p = path.clone();
            own.push((
                id.clone(),
                Box::new(move || {
                    let spec = Arc::new(h::Spec::load(&p)?);
                    clip_alone_on(Some(spec), clip.clone(), id.clone(), title.clone(), true)
                }),
            ));
        }
        if policies.is_empty() {
            let p = path.clone();
            floats.extend(own);
            floats.push((format!("body-{}", slug(&stem)), Box::new(move || float(&p))));
            continue;
        }
        builders.extend(own);
        walking.push((stem.clone(), path.clone()));
        for p in policies {
            let pstem = p
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("walk")
                .to_string();
            let steered = pstem.starts_with("steer");
            let rising = pstem.starts_with("getup");
            builders.push((
                format!("learned-{}-{}", slug(&stem), slug(&pstem)),
                Box::new(move || {
                    if steered {
                        learned_steer(&p)
                    } else if rising {
                        learned_getup(&p)
                    } else {
                        learned_walker(&p)
                    }
                }),
            ));
        }
        let id = format!("crowd-{}", slug(&stem));
        let title = format!("{stem}: a crowd");
        let p = path.clone();
        let s = stem.clone();
        builders.push((
            id.clone(),
            Box::new(move || {
                let cast = vec![crowd::Cast {
                    spec: Arc::new(h::Spec::load(&p)?),
                    policies: load_walkers(&s),
                }];
                crowd_scene(
                    cast,
                    16,
                    id.clone(),
                    title.clone(),
                    format!("copies of {s}"),
                )
            }),
        ));
    }
    if walking.len() > 1 {
        let names = walking.clone();
        let count = 2 * walking.len();
        builders.insert(
            0,
            (
                "crowd-everyone".into(),
                Box::new(move || {
                    let cast = names
                        .iter()
                        .map(|(s, p)| {
                            Ok(crowd::Cast {
                                spec: Arc::new(h::Spec::load(p)?),
                                policies: load_walkers(s),
                            })
                        })
                        .collect::<Result<Vec<_>, Box<dyn std::error::Error>>>()?;
                    crowd_scene(
                        cast,
                        count,
                        "crowd-everyone".into(),
                        "Everyone: a crowd".into(),
                        format!("walkers of {} bodies", names.len()),
                    )
                }),
            ),
        );
    }
    builders.extend(floats);
    builders
}

/// Diagnostic sets, recorded on request into a directory of their own: every body dropped
/// with its motors off (`lab demo bodies`), and every body walking to each clip its walkers
/// track, or the default one, with nobody balancing (`lab demo clips`).
fn diagnostic_builders(clips_not_drops: bool) -> Vec<(String, Build)> {
    let mut builders: Vec<(String, Build)> = Vec::new();
    for path in body_paths() {
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("body")
            .to_string();
        if !clips_not_drops {
            let p = path.clone();
            builders.push((
                format!("body-{}", slug(&stem)),
                Box::new(move || dropped(&p)),
            ));
            continue;
        }
        let mut clips: Vec<(String, Clip)> = Vec::new();
        for policy in load_walkers(&stem) {
            if let Ok(Some(c)) = policy.clip_handle() {
                let key = c.file_name();
                if !clips.iter().any(|(k, _)| *k == key) {
                    clips.push((key, c));
                }
            }
        }
        if clips.is_empty() {
            if let Ok(Some(c)) = Clip::from_name(DEFAULT_CLIP) {
                clips.push((c.file_name(), c));
            }
        }
        for (key, clip) in clips {
            let clip_stem = clip_stem(&key);
            let id = format!("clip-{}-{}", slug(&stem), slug(&clip_stem));
            let title = format!("{stem}: {clip_stem} alone, nobody balancing");
            let p = path.clone();
            builders.push((
                id.clone(),
                Box::new(move || {
                    let spec = Arc::new(h::Spec::load(&p)?);
                    clip_alone_on(Some(spec), clip.clone(), id.clone(), title.clone(), false)
                }),
            ));
        }
    }
    builders
}

/// A clip's name for a title: the file's stem without its `walk-` or `run-` prefix.
fn clip_stem(name: &str) -> String {
    let stem = Path::new(name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(name);
    stem.trim_start_matches("walk-")
        .trim_start_matches("run-")
        .to_string()
}

/// The recording a body walks to when no policy has been trained on it yet.
const DEFAULT_CLIP: &str = "clips/walk-16_15.gmcl";

type Build = Box<dyn Fn() -> Result<Scene, Box<dyn std::error::Error>>>;

/// The scene ids in `demo/removed.txt`: scenes the owner removed from the lab page.
fn removed() -> Vec<String> {
    std::fs::read_to_string(repo_root().join("demo/removed.txt"))
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(String::from)
        .collect()
}

/// Records the demo to `out_dir`: every scene (`lab demo`) or one by id (`lab demo ID`).
/// The earlier demos' scenes (`lab demo legacy`), every body dropped (`lab demo bodies`)
/// and every body walking to a clip alone (`lab demo clips`) go to a subdirectory of their
/// own, each with its own manifest, and leave the demo's alone.
pub fn run(out_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let arg = std::env::args().nth(2);
    let (builders, sub, only): (Vec<(String, Build)>, Option<&str>, Option<String>) =
        match arg.as_deref() {
            Some("legacy") => (legacy_builders(), Some("legacy"), None),
            Some("bodies") => (diagnostic_builders(false), Some("bodies"), None),
            Some("clips") => (diagnostic_builders(true), Some("clips"), None),
            _ => (body_builders(), None, arg),
        };
    let out_dir = match sub {
        Some(s) => out_dir.join(s),
        None => out_dir.to_path_buf(),
    };
    let out_dir = out_dir.as_path();
    std::fs::create_dir_all(out_dir)?;
    let listed = crate::runs::listed(out_dir);
    let mut entries = Vec::new();
    if builders.is_empty() {
        println!("no bodies in bodies/: nothing to record");
    }
    // The owner's removals apply to the page's demo, not the diagnostic sets.
    let removed = if sub.is_none() { removed() } else { Vec::new() };
    for (name, build) in builders {
        if removed.contains(&name) {
            continue;
        }
        if let Some(only) = &only {
            if *only != name {
                continue;
            }
        }
        let scene = build()?;
        let file = format!("{}.bin", scene.id);
        let path = out_dir.join(&file);
        let before = crate::runs::digest(&path).ok();
        let bytes = scene.recorder.write(&path)?;
        // A recording unlike the one listed under this scene's name is a new run.
        let digest = crate::runs::digest(&path)?;
        let run = crate::runs::run_of(listed.get(scene.id), before.as_deref(), &digest);
        let id = crate::runs::id(scene.id, run);
        println!(
            "{id}: {} frames, {} KB -> {file}{}",
            scene.recorder.frames(),
            bytes / 1024,
            if run > 1 {
                format!(" (run {run})")
            } else {
                String::new()
            }
        );
        let text = format!("{}.txt", scene.id);
        entries.push(format!(
            "{{\"id\":\"{id}\",\"base\":\"{}\",\"run\":{run},\"digest\":\"{digest}\",\"title\":\"{}\",\"file\":\"{file}\",\"text\":\"{text}\",\"bytes\":{bytes},\"frames\":{},\"blurb\":\"{}\",\"body\":\"{}\",\"kind\":\"{}\",\"clip\":\"{}\",\"reach\":{},\"clip_speed\":{},\"speed\":{},\"camera\":{{\"target\":[{:.2},{:.2},{:.2}],\"distance\":{:.2},\"height\":{:.2},\"follow\":{}}},\"captions\":{}}}",
            scene.id,
            json_escape(&crate::runs::title(scene.title, run)),
            scene.recorder.frames(),
            json_escape(&scene.blurb),
            json_escape(&scene.meta.body),
            scene.meta.kind,
            json_escape(&scene.meta.clip),
            scene
                .meta
                .reach
                .map(|r| format!("{r:.2}"))
                .unwrap_or_else(|| "null".to_string()),
            scene
                .meta
                .clip_speed
                .map(|v| format!("{v:.2}"))
                .unwrap_or_else(|| "null".to_string()),
            scene
                .meta
                .speed
                .map(|v| format!("{v:.2}"))
                .unwrap_or_else(|| "null".to_string()),
            scene.target[0],
            scene.target[1],
            scene.target[2],
            scene.distance,
            scene.height,
            scene.follow,
            scene.recorder.captions_json()
        ));
    }
    if only.is_none() {
        // The scenario runs `gm run` recorded (kind "test") stay listed beside the demo's.
        if sub.is_none() {
            if let Ok(tests) = std::fs::read_to_string(out_dir.join("tests.jsonl")) {
                entries.extend(
                    tests
                        .lines()
                        .filter(|l| !l.trim().is_empty())
                        .map(String::from),
                );
            }
        }
        let manifest = format!("{{\"scenes\":[{}]}}\n", entries.join(",\n"));
        std::fs::write(out_dir.join("manifest.json"), manifest)?;
        println!("manifest.json written with {} scenes", entries.len());
    } else if let Some(entry) = entries.first() {
        // One scene: it takes its last run's place in the manifest, the rest as they were.
        let entry: serde_json::Value = serde_json::from_str(entry)?;
        let base = crate::runs::base_of(&entry).to_string();
        let mut scenes = crate::runs::scenes(out_dir);
        match scenes.iter().position(|s| crate::runs::base_of(s) == base) {
            Some(at) => scenes[at] = entry,
            None => scenes.push(entry),
        }
        crate::runs::write_manifest(out_dir, &scenes)?;
        println!("{base} put in manifest.json in place of its last run");
    }
    Ok(())
}
