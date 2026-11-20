//! The horde's mix, measured (D-87): one zombie at a time, of a kind on a walk and built a way
//! (`Variant`), made up the street from you standing still in the town, the rest of the horde
//! taken away and the spider told to stand, the same seeds and places for every one. Counted:
//! its falls, the seconds it lay or was getting up, how much nearer it came a minute, its speed
//! on its feet walking and running, and how soon it took hold of you.
//!
//!     MIX="city-zombie:walk-16_15-kerb lq-zombie@1.1 city-zombie/1.25^1.5*" \
//!         cargo test -p play --release mix_measured -- --ignored --nocapture
//!
//! An entry is `model[:walk][%run][@size][/walk_rate][^run_rate][*][~]`: the walk (and the run,
//! in the brain's run's place) a name under `policies/<model>/` or a `.gmpl` path under the repo
//! (none: the kit's first walk, the brain's run), `*` a runner, `~` smart (D-89). `MIX_SEEDS` (1987,7,2026),
//! `MIX_ASIDES` (0,1.5,-1.5,3,-3,6: metres across the street), `MIX_AHEAD` (30 m up it),
//! `MIX_SECS` (60), `MIX_NEAR` and `MIX_FAR` (where a runner starts and stops running: the
//! game's `RUN_NEAR` and `RUN_FAR`) and `MIX_THREADS` (3) set the rest.

use super::*;

/// One entry: the kind, its walk, how it is built, and whether it runs.
#[derive(Clone, Debug)]
struct Entry {
    text: String,
    model: String,
    walk: Option<String>,
    run: Option<String>,
    var: Variant,
    runner: bool,
    /// Smart (D-89): `~` at the end.
    smart: bool,
}

fn parse(text: &str) -> Entry {
    let mut rest = text;
    let smart = rest.ends_with('~');
    rest = rest.trim_end_matches('~');
    let runner = rest.ends_with('*');
    rest = rest.trim_end_matches('*');
    let mut var = Variant::default();
    let mut take = |mark: char, rest: &mut &str| -> Option<f32> {
        let (a, b) = rest.rsplit_once(mark)?;
        let v = b.parse().ok()?;
        *rest = a;
        Some(v)
    };
    if let Some(r) = take('^', &mut rest) {
        var.run_rate = r;
    }
    if let Some(r) = take('/', &mut rest) {
        var.walk_rate = r;
    }
    if let Some(s) = take('@', &mut rest) {
        var.size = s;
    }
    let (rest, run) = match rest.split_once('%') {
        Some((a, r)) => (a, Some(r.to_string())),
        None => (rest, None),
    };
    let (model, walk) = match rest.split_once(':') {
        Some((m, w)) => (m.to_string(), Some(w.to_string())),
        None => (rest.to_string(), None),
    };
    Entry {
        text: text.to_string(),
        model,
        walk,
        run,
        var,
        runner,
        smart,
    }
}

/// What one zombie did.
#[derive(Clone, Copy, Debug, Default)]
struct Approach {
    /// Seconds to take hold of you, if it did.
    took: Option<f32>,
    /// Seconds watched: to taking hold, or all of them.
    secs: f32,
    falls: u32,
    ups: u32,
    /// Seconds down or getting up.
    down: f32,
    /// On its feet in the mode asked for at the end.
    up_at_end: bool,
    /// Metres nearer you at the end than at the start.
    closed: f32,
    /// Its mean speed across the ground on its feet walking and running, m/s, and the seconds
    /// of each.
    walking: f32,
    walk_secs: f32,
    running: f32,
    run_secs: f32,
    /// Its step-ups (D-108): begun, and ended up on a step, upright.
    steps: u32,
    stepped: u32,
}

/// Every zombie of the horde taken away, none to rise in their place, every spider told to
/// stand where it is.
fn clear(g: &mut Game) {
    for z in std::mem::take(&mut g.zombies) {
        for &part in &z.body.parts {
            if let Some(o) = g.objs.iter().position(|o| o.alive && o.body == Some(part)) {
                g.objs[o].alive = false;
                g.removed.push(o);
            }
        }
        let _ = g.world.remove_ragdoll(z.body.id);
    }
    g.horde = 0;
    for s in &mut g.spiders {
        s.told = Some((Vec3::Z, 0.0));
    }
}

/// Where a zombie can be made at `at` or up the street from it (away from you, half a metre at a
/// time): the first place a standing body (a capsule 1.8 m tall and 0.35 m round, 5 cm up)
/// overlaps nothing, as the game makes its risers only where nothing stands (`rise`). Before this
/// (D-93's addition) the place 1.5 m across the street was inside a parked sedan in every town:
/// the zombie trod in place in it, and since D-93, the car meeting flesh as if five times
/// heavier, it fell onto it and lay there; neither was walking or getting up.
fn clear_start(g: &Game, at: Vec3) -> Vec3 {
    const HEIGHT: f32 = 1.8;
    const RADIUS: f32 = 0.35;
    let capsule = Shape::new_capsule(HEIGHT / 2.0 - RADIUS, RADIUS).expect("a capsule");
    for k in 0..40 {
        let p = at + Vec3::Z * (0.5 * k as f32);
        let q = oxijolt::CollideShape::new(
            &capsule,
            (p + Vec3::Y * (HEIGHT / 2.0 + 0.05)).into(),
            Quat::IDENTITY.into(),
        );
        if g.world
            .collide_shape(&q, &QueryFilter::new())
            .is_ok_and(|hits| hits.is_empty())
        {
            if k > 0 {
                eprintln!(
                    "MIX: ({:.1}, {:.1}) taken; made {:.1} m farther up the street",
                    at.x,
                    at.z,
                    0.5 * k as f32
                );
            }
            return p;
        }
    }
    at
}

/// A policy by name under `policies/<model>/`, or a `.gmpl` path under the repo.
fn policy(root: &Path, model: &str, name: &str) -> &'static Policy {
    let path = if name.ends_with(".gmpl") {
        root.join(name)
    } else {
        root.join(gmat::scenario::policy_path(model, name))
    };
    Box::leak(Box::new(Policy::load(&path).expect("the policy")))
}

fn approach(e: &Entry, seed: u32, ahead: f32, aside: f32, secs: f32) -> Approach {
    let root = repo_root();
    let mut g = Game::new(seed, &root).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    g.watch.dry = true;
    g.run_near = list("MIX_NEAR", &RUN_NEAR.to_string())[0];
    g.run_far = list("MIX_FAR", &RUN_FAR.to_string())[0];
    clear(&mut g);
    let feet = g.players[0]
        .character
        .and_then(|c| g.world.character(c).ok())
        .map(|c| Vec3::from(c.position()))
        .expect("the player stands");
    let kind = g.kit_for(&root, &e.model).expect("the kind's kit");
    let walk = match &e.walk {
        None => 0,
        Some(w) => match g.kits[kind].walks.iter().position(|x| x.0 == *w) {
            Some(i) => i,
            None => {
                let p = policy(&root, &e.model, w);
                g.kits[kind].walks.push((w.clone(), p));
                g.kits[kind].walks.len() - 1
            }
        },
    };
    let at = clear_start(&g, feet + Vec3::Z * ahead + Vec3::X * aside);
    g.spawn_zombie_as(kind, walk, e.var, e.runner, at, std::f32::consts::PI)
        .expect("a zombie");
    let z = g.zombies.len() - 1;
    if e.smart {
        g.zombies[z].wits = crate::smart::Wits::smart();
    }
    // (who steps up, D-108: `CLIMBERS`, the game's default when unset)
    if let Some(&c) = list::<f32>("CLIMBERS", "").first() {
        g.settings.set_for_test(settings::K::Climbers, c);
    }
    if let Some(r) = &e.run {
        let kit = &g.kits[kind];
        let mut skills = kit.skills_walking(walk);
        if let Some(feet) = skills.feet.as_mut() {
            feet[2] = policy(&root, &e.model, r);
        }
        g.zombies[z].brain = Some(
            brain::Brain::new(skills, kit.side, Gait::Idle, Vec3::Z)
                .with_rates(e.var.walk_rate, e.var.run_rate)
                .with_step(kit.step),
        );
    }
    let gap = |g: &Game| {
        (State::read(&g.world, &g.zombies[z].body).pos[h::PELVIS] - feet)
            .with_y(0.0)
            .length()
    };
    let start = gap(&g);
    let mut a = Approach::default();
    let (mut walked, mut ran) = (0.0f32, 0.0f32);
    let mut last = State::read(&g.world, &g.zombies[z].body).pos[h::PELVIS];
    let ticks = (secs / DT) as usize;
    let mut t = 0;
    while t < ticks {
        g.step();
        t += 1;
        let Some(br) = g.zombies[z].brain.as_ref() else {
            break;
        };
        let at = State::read(&g.world, &g.zombies[z].body).pos[h::PELVIS];
        let step = (at - last).with_y(0.0).length();
        last = at;
        if br.now != brain::Now::Skill {
            a.down += DT;
        } else if br.want == Gait::Walk {
            walked += step;
            a.walk_secs += DT;
        } else if br.want == Gait::Run {
            ran += step;
            a.run_secs += DT;
        }
        a.falls = br.falls;
        a.ups = br.ups;
        (a.steps, a.stepped) = (br.steps, br.stepped);
        a.up_at_end = br.now == brain::Now::Skill;
        // (held by this one: nothing else is left to)
        let head = State::read(&g.world, &g.zombies[z].body).pos[h::HEAD];
        let by_it = g.players[0].grabber.is_some_and(|w| w.distance(head) < 0.3);
        if g.players[0].grabbed > 0.0 && by_it {
            a.took = Some(t as f32 * DT);
            break;
        }
    }
    a.secs = t as f32 * DT;
    a.closed = start - gap(&g);
    a.walking = walked / a.walk_secs.max(DT);
    a.running = ran / a.run_secs.max(DT);
    a
}

fn list<T: std::str::FromStr>(var: &str, default: &str) -> Vec<T> {
    std::env::var(var)
        .unwrap_or_else(|_| default.into())
        .split(',')
        .filter_map(|s| s.trim().parse().ok())
        .collect()
}

/// What D-87 measured first: every kind and walk the town dealt before it.
const BEFORE: &str = "city-zombie:walk-16_15-kerb city-zombie:walk-12_01-kerb \
    city-zombie:walk-104_02-r100-kerb city-zombie-strong evil-cyborg lq-zombie:walk-lq-zombie \
    lq-zombie:walk-12_01 city-zombie:walk-16_15-kerb* city-zombie:walk-12_01-kerb* \
    city-zombie:walk-104_02-r100-kerb*";

#[test]
#[ignore = "slow: 18 approaches of up to 60 s an entry; MIX=... cargo test --release mix_measured -- --ignored --nocapture"]
fn mix_measured() {
    let entries: Vec<Entry> = std::env::var("MIX")
        .unwrap_or_else(|_| BEFORE.into())
        .split_whitespace()
        .map(parse)
        .collect();
    let seeds: Vec<u32> = list("MIX_SEEDS", "1987,7,2026");
    let asides: Vec<f32> = list("MIX_ASIDES", "0,1.5,-1.5,3,-3,6");
    let ahead: f32 = list("MIX_AHEAD", "30")[0];
    let secs: f32 = list("MIX_SECS", "60")[0];
    let threads: usize = list("MIX_THREADS", "3")[0];
    let mut runs = Vec::new();
    for (k, _) in entries.iter().enumerate() {
        for &seed in &seeds {
            for &aside in &asides {
                runs.push((k, seed, aside));
            }
        }
    }
    let next = std::sync::Mutex::new(0usize);
    let out = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|sc| {
        for _ in 0..threads {
            sc.spawn(|| {
                loop {
                    let i = {
                        let mut n = next.lock().unwrap();
                        *n += 1;
                        *n - 1
                    };
                    let Some(&(k, seed, aside)) = runs.get(i) else {
                        break;
                    };
                    let a = approach(&entries[k], seed, ahead, aside, secs);
                    eprintln!(
                        "MIXRUN: {} seed {seed} aside {aside}: took {:?}, {:.1} s, falls {}, ups {}, down {:.1} s, closed {:.1} m, walk {:.2} m/s ({:.1} s), run {:.2} m/s ({:.1} s), up at end {}, step-ups {} (up {})",
                        entries[k].text,
                        a.took.map(|t| (t * 10.0).round() / 10.0),
                        a.secs,
                        a.falls,
                        a.ups,
                        a.down,
                        a.closed,
                        a.walking,
                        a.walk_secs,
                        a.running,
                        a.run_secs,
                        a.up_at_end,
                        a.steps,
                        a.stepped
                    );
                    out.lock().unwrap().push((k, a));
                }
            });
        }
    });
    let out = out.into_inner().unwrap();
    eprintln!(
        "MIX: entry | runs | took hold | s to take hold (mean) | falls | falls a minute | lay a fall (s) | down (% of the time) | m nearer a minute | walking m/s | running m/s (s a run) | step-ups (up)"
    );
    for (k, e) in entries.iter().enumerate() {
        let a: Vec<&Approach> = out.iter().filter(|o| o.0 == k).map(|o| &o.1).collect();
        let n = a.len() as f32;
        let took: Vec<f32> = a.iter().filter_map(|a| a.took).collect();
        let secs: f32 = a.iter().map(|a| a.secs).sum();
        let falls: u32 = a.iter().map(|a| a.falls).sum();
        let down: f32 = a.iter().map(|a| a.down).sum();
        let closed: f32 = a.iter().map(|a| a.closed).sum();
        let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len().max(1) as f32;
        let walking: Vec<f32> = a
            .iter()
            .filter(|a| a.walk_secs > 2.0)
            .map(|a| a.walking)
            .collect();
        let running: Vec<f32> = a
            .iter()
            .filter(|a| a.run_secs > 1.0)
            .map(|a| a.running)
            .collect();
        let run_secs: Vec<f32> = a
            .iter()
            .filter(|a| a.run_secs > 0.0)
            .map(|a| a.run_secs)
            .collect();
        eprintln!(
            "MIX: {} | {} | {} | {:.1} | {} | {:.2} | {:.1} | {:.0}% | {:.1} | {:.2} | {:.2} ({:.1} s) | {} ({})",
            e.text,
            n,
            took.len(),
            mean(&took),
            falls,
            falls as f32 / (secs / 60.0),
            down / falls.max(1) as f32,
            100.0 * down / secs,
            closed / (secs / 60.0),
            mean(&walking),
            mean(&running),
            mean(&run_secs),
            a.iter().map(|a| a.steps).sum::<u32>(),
            a.iter().map(|a| a.stepped).sum::<u32>()
        );
    }
}

/// D-87: how much of the horde runs. Of the six it starts with and the next 1,000 to rise
/// (their kinds drawn as `rise` draws them, the runners as `spawn_zombie_of` does), the share
/// that are runners, and of what kind.
#[test]
#[ignore = "cargo test --release runner_share -- --ignored --nocapture"]
fn runner_share() {
    for seed in [1987, 7, 2026] {
        let mut g = Game::new(seed, &repo_root()).expect("a game");
        let mut r = g.rng;
        let mut kinds: std::collections::BTreeMap<String, (u32, u32)> =
            std::collections::BTreeMap::new();
        for i in 0..1006 {
            let kind = if i < 6 {
                horde_kind(&g.kits, i)
            } else {
                r ^= r << 13;
                r ^= r >> 17;
                r ^= r << 5;
                riser_kind(&g.kits, r as u64)
            };
            let runs = g.kits[kind].model == "city-zombie" && g.runner_draw();
            let e = kinds.entry(g.kits[kind].model.clone()).or_default();
            e.0 += 1;
            e.1 += runs as u32;
        }
        let runners: u32 = kinds.values().map(|k| k.1).sum();
        eprintln!("RUNNER SHARE: seed {seed}: {runners} runners of 1006: {kinds:?}");
    }
}

/// D-87: the town is city zombies; each is one of its walk's `BUILDS`, its run at `RUN_RATE`,
/// in one of the page's clothes; over many, every build and most clothes come up. D-92: and the
/// strong zombie, one of the six and an eighth of those that rise, on the city zombie's 104_02
/// walk, at `STRONG_SIZE` in `STRONG_TINT`, which no city zombie wears.
#[test]
fn the_town_is_city_zombies_built_many_ways() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let models: Vec<&str> = g.kits.iter().map(|k| k.model.as_str()).collect();
    assert_eq!(models, ["city-zombie", "city-zombie-strong"]);
    assert!(!g.zombies.is_empty());
    let allowed = |walk: &str, v: &Variant| {
        BUILDS
            .iter()
            .any(|b| b.0 == walk && b.1 == v.size && b.2 == v.walk_rate)
    };
    let mut strong = 0;
    for z in &g.zombies {
        let walk = g.kits[z.kind].walks[z.walk].0.clone();
        if g.kits[z.kind].model == "city-zombie-strong" {
            strong += 1;
            // (or, every other one, the walk trained on slopes: D-186's third addition)
            assert!(
                [
                    "policies/city-zombie/walk-104_02-r100-kerb.gmpl",
                    "policies/city-zombie/walk-104_02-r100-slope.gmpl"
                ]
                .contains(&walk.as_str()),
                "{walk}"
            );
            assert_eq!((z.var.size, z.var.tint), (STRONG_SIZE, STRONG_TINT));
            assert!(!z.runner, "the strong zombie does not run");
            continue;
        }
        assert!(allowed(&walk, &z.var), "{walk} {:?}", z.var);
        assert_eq!(z.var.run_rate, RUN_RATE);
        assert!(u32::from(z.var.tint) < TINTS);
    }
    assert_eq!(strong, 1, "one strong zombie of the six");
    let mut seen = std::collections::BTreeSet::new();
    let mut tints = std::collections::BTreeSet::new();
    for i in 0..2000 {
        let walk = i % g.kits[0].walks.len();
        let v = g.variant_draw(0, walk);
        let name = g.kits[0].walks[walk].0.clone();
        assert!(allowed(&name, &v), "{name} {v:?}");
        seen.insert(format!("{name} {} {}", v.size, v.walk_rate));
        tints.insert(v.tint);
    }
    assert_eq!(seen.len(), BUILDS.len(), "every build dealt: {seen:?}");
    assert!(
        tints.len() as u32 > TINTS * 9 / 10,
        "{} clothes",
        tints.len()
    );
    assert!(
        !tints.contains(&STRONG_TINT),
        "no city zombie wears the strong one's"
    );
    // (those that rise: an eighth strong, drawn as `rise` draws them)
    let mut r = g.rng;
    let risers = 8000;
    let strong = (0..risers)
        .filter(|_| {
            r ^= r << 13;
            r ^= r >> 17;
            r ^= r << 5;
            g.kits[riser_kind(&g.kits, r as u64)].model == "city-zombie-strong"
        })
        .count();
    eprintln!("RISERS: {strong} strong of {risers}");
    assert!((800..1200).contains(&strong), "{strong} strong of {risers}");
}
