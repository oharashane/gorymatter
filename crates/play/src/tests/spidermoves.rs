//! A spider's physical moves (D-209, `moves`; the owner, 2026-11-28): debris in its way taken up and
//! flung aside, a zombie in its way torn in two, the berserk menu at zombies and players. Each test
//! sets a scene on the far floor and asks what happened through the holds and the legs' motors; no
//! rating or bar of another test is changed.

use super::*;
use crate::moves::{Done, Kind, Prey};

/// Where these stand: the far floor east of the town (its top at 0).
pub(crate) const AT: Vec3 = Vec3::new(1000.0, 0.0, -300.0);

/// The far floor with one player joined, the horde sent away, a step taken.
pub(crate) fn floor() -> Game {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    drop(rx);
    g.join(tx);
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(400.0, 1.0, 400.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(AT.x, -1.0, AT.z))
                .friction(0.9),
        )
        .unwrap();
    crate::tests::smart::clear(&mut g);
    g.step();
    g
}

/// Player `k` standing at `at`.
pub(crate) fn stand_at(g: &mut Game, k: usize, at: Vec3) {
    let cid = g.players[k].character.expect("on their feet");
    g.world
        .character_mut(cid)
        .expect("a character")
        .set_position(RVec3::new(at.x, at.y, at.z))
        .expect("moved");
    let _ = g.world.refresh_character_contacts(cid, &QueryFilter::new());
    g.players[k].vel = Vec3::ZERO;
    for _ in 0..10 {
        g.step();
    }
}

/// A loose box (a crate's size and mass, or a block's) of half size `half` and `mass` kg at `at`,
/// drawn as wood: its body.
pub(crate) fn crate_at(g: &mut Game, at: Vec3, half: Vec3, mass: f32) -> BodyId {
    let body = g
        .world
        .create_body(
            &Shape::new_box(half.into()).unwrap(),
            &BodySettings::new_dynamic()
                .position(RVec3::new(at.x, at.y + half.y, at.z))
                .mass(mass)
                .friction(0.6),
        )
        .unwrap();
    let o = g.add_obj(
        Some(body),
        None,
        vec![Vis {
            kind: "box",
            dims: [half.x, half.y, half.z],
            at: Vec3::ZERO,
            rot: Quat::IDENTITY,
            colour: json!({"p": 6}),
        }],
    );
    g.objs[o].mat = "wood";
    body
}

/// The alley (`Game::moves_alley`): walls from `z0` to `z1` along the floor's middle, `gap` apart.
pub(crate) fn corridor(g: &mut Game, z0: f32, z1: f32, gap: f32) {
    g.moves_alley(AT, z0, z1, gap);
}

/// The town's spider set down at `at` facing `yaw` (its index).
pub(crate) fn spider_here(g: &mut Game, at: Vec3, yaw: f32) -> usize {
    g.spawn_spider(at, yaw).expect("a spider");
    g.spiders.len() - 1
}

/// The moves spider `i` made, as noted.
fn done(g: &Game, i: usize) -> Vec<Done> {
    g.spiders[i].moves.done.clone()
}

/// What happened in a run, a line a second.
fn line(g: &Game, i: usize, t: f32) -> String {
    let s = &g.spiders[i];
    let (p, _, _, _) = s.spider.torso_state(&g.world);
    format!(
        "{t:.0} s: spider at ({:.1}, {:.1}) {:?}, poised {}, speed {:.2}",
        p.x - AT.x,
        p.z - AT.z,
        s.moves
            .act
            .as_ref()
            .map(|a| (a.kind, a.phase, a.holds.len(), a.step)),
        s.poise.is_some(),
        s.speed
    )
}

/// Debris (D-209): a 40 kg crate in the way of a spider hunting a player 16 m ahead is taken by a
/// front foot, lifted and flung out to the side; the spider goes on.
#[test]
fn a_hunting_spider_flings_a_crate_out_of_its_way() {
    let mut g = floor();
    stand_at(&mut g, 0, AT);
    corridor(&mut g, -24.0, 4.0, 3.4);
    let i = spider_here(&mut g, AT + Vec3::new(0.0, 0.0, -16.0), 0.0);
    let b = crate_at(
        &mut g,
        AT + Vec3::new(0.0, 0.0, -10.0),
        Vec3::new(0.35, 0.35, 0.35),
        40.0,
    );
    let start = g.body_at(b);
    let mut flung = None;
    for t in 0..(25.0 / DT) as u64 {
        g.step();
        g.events.clear();
        if t % 60 == 0 {
            println!("{}", line(&g, i, t as f32 * DT));
        }
        let d = done(&g, i);
        if flung.is_none() && d.iter().any(|d| d.kind == Kind::Clear && d.did) {
            flung = Some(t as f32 * DT);
        }
        if flung.is_some() && matches!(g.players[0].mode, Mode::Dead { .. }) {
            break;
        }
    }
    let end = g.body_at(b);
    let d = done(&g, i);
    println!(
        "MOVES crate: flung at {flung:?} s, moved {:.2} m off the line ({:.2} m in all), {:?}",
        (end.x - start.x).abs(),
        end.distance(start),
        d
    );
    assert!(flung.is_some(), "the crate taken up and flung");
    assert!(
        (end.x - start.x).abs() > 1.2 || end.y > start.y + 1.0,
        "flung aside, off its way"
    );
    let c = d.iter().find(|d| d.kind == Kind::Clear && d.did).unwrap();
    assert!(c.held && c.rose > 0.15);
}

/// Debris too heavy for its leg (a 2,500 kg block) on the open floor: never lifted (tried, it does
/// not rise and is pushed); the spider goes on round it and reaches the player.
#[test]
fn a_block_too_heavy_to_lift_is_pushed_or_gone_round() {
    let mut g = floor();
    stand_at(&mut g, 0, AT);
    let i = spider_here(&mut g, AT + Vec3::new(0.0, 0.0, -16.0), 0.0);
    let b = crate_at(
        &mut g,
        AT + Vec3::new(0.0, 0.0, -10.0),
        Vec3::new(0.6, 0.5, 0.6),
        2500.0,
    );
    let start = g.body_at(b);
    let mut bitten = None;
    for t in 0..(45.0 / DT) as u64 {
        g.step();
        g.events.clear();
        if t % 60 == 0 {
            println!("{}", line(&g, i, t as f32 * DT));
        }
        if matches!(g.players[0].mode, Mode::Dead { .. }) {
            bitten = Some(t as f32 * DT);
            break;
        }
    }
    let d = done(&g, i);
    println!(
        "MOVES block: bitten at {bitten:?} s, the block moved {:.2} m, {:?}",
        g.body_at(b).distance(start),
        d
    );
    // (tried and not lifted, so pushed; or gone round as its way finds, never lifting it)
    assert!(
        d.iter()
            .filter(|d| d.kind == Kind::Clear)
            .all(|d| d.pushed || !d.did),
        "never lifted"
    );
    assert!(bitten.is_some(), "on to the player");
}

/// Zombies and spiders get along (D-209): a spider and a zombie standing 3 m apart with nobody
/// about for 20 s: neither touches the other, no move is made.
#[test]
fn zombies_and_spiders_get_along() {
    let mut g = floor();
    stand_at(&mut g, 0, AT + Vec3::new(0.0, 0.0, 120.0));
    let i = spider_here(&mut g, AT, 0.0);
    g.spawn_zombie(AT + Vec3::new(3.0, 0.0, 0.0), 0.0)
        .expect("a zombie");
    let z = g.zombies.len() - 1;
    for _ in 0..(20.0 / DT) as u64 {
        g.step();
        g.events.clear();
    }
    let zb = &g.zombies[z];
    println!(
        "MOVES along: zombie alive {}, cut {:?}, spider dead {:?}, moves {:?}",
        zb.brain.is_some(),
        zb.body.spec.parts.iter().filter(|p| p.cut).count(),
        g.spiders[i].dead,
        done(&g, i)
    );
    assert!(zb.brain.is_some() && !zb.body.spec.parts.iter().any(|p| p.cut));
    assert!(g.spiders[i].dead.is_none());
    assert!(done(&g, i).is_empty());
}

/// What a rip came to: torn (s), the halves' least speed apart as flung (m/s, along the line
/// between them), the gap between them 3 s on (m), the most the pull carried and what tears it.
#[derive(Debug, Default)]
pub(crate) struct Ripped {
    pub(crate) torn: Option<f32>,
    pub(crate) apart: f32,
    pub(crate) gap: f32,
    pub(crate) tension: f32,
    pub(crate) rating: f32,
    pub(crate) note: Option<Done>,
}

/// A zombie in the way of a spider hunting a player (berserk or not, `berserk`), `start` one of a
/// few places: torn in two?
pub(crate) fn zombie_rip(start: usize, berserk: bool, secs: f32) -> Ripped {
    let mut g = floor();
    stand_at(&mut g, 0, AT);
    let k = start as f32 - 1.0;
    let i = spider_here(&mut g, AT + Vec3::new(k * 0.3, 0.0, -16.0), 0.0);
    if berserk {
        g.spiders[i].berserk_at = Some(g.tick);
        g.spiders[i].moves.only = Some(Kind::Rip);
    }
    g.spawn_zombie(AT + Vec3::new(k * 0.2, 0.0, -11.0), std::f32::consts::PI)
        .expect("a zombie");
    let z = g.zombies.len() - 1;
    let serial = g.zombies[z].serial;
    let mut r = Ripped::default();
    let mut halves: Option<(BodyId, BodyId, f32)> = None;
    for t in 0..(secs / DT) as u64 {
        g.step();
        g.events.clear();
        let now = t as f32 * DT;
        if t % 60 == 0 {
            println!("{}", line(&g, i, now));
        }
        let z = g.zombie_by_serial(serial);
        if r.torn.is_none()
            && let Some(z) = z
            && g.zombies[z].body.spec.parts[h::PELVIS].cut
        {
            r.torn = Some(now);
            // (the top's chest and the legs' pelvis)
            let top = g.zombies[z].body.parts[h::CHEST];
            let bottom = g
                .pieces
                .iter()
                .rev()
                .find(|p| !p.spec.parts[h::PELVIS].cut)
                .map(|p| p.parts[h::PELVIS]);
            if let Some(b) = bottom {
                halves = Some((top, b, now));
            }
        }
        if let Some((a, b, at)) = halves {
            let (pa, pb) = (g.body_at(a), g.body_at(b));
            let va = g
                .world
                .body(a)
                .map_or(Vec3::ZERO, |x| Vec3::from(x.linear_velocity()));
            let vb = g
                .world
                .body(b)
                .map_or(Vec3::ZERO, |x| Vec3::from(x.linear_velocity()));
            let line = (pa - pb).with_y(0.0).normalize_or_zero();
            r.apart = r.apart.max((va - vb).dot(line));
            if now > at + 3.0 {
                r.gap = pa.with_y(0.0).distance(pb.with_y(0.0));
                break;
            }
        }
    }
    let d = done(&g, i);
    if let Some(n) = d.iter().find(|d| d.kind == Kind::Rip) {
        r.tension = n.tension;
        r.rating = n.rating;
        r.note = Some(*n);
    }
    println!("MOVES zombie rip start {start} berserk {berserk}: {r:?}; moves {d:?}");
    r
}

/// Rip (D-209; the owner: "stab the zombie with both front legs and rip apart in half, fling halves
/// in opposite directions", "the stabs should be one above the other and rip top and bottom halves
/// from each other"): a zombie standing in a hunting spider's way is torn in two at its waist, the
/// halves flung apart.
#[test]
fn a_zombie_in_a_hunting_spiders_way_is_torn_in_two() {
    let runs: Vec<Ripped> = (0..3).map(|s| zombie_rip(s, false, 30.0)).collect();
    let torn = runs.iter().filter(|r| r.torn.is_some()).count();
    println!("MOVES zombie rips: {torn} of 3 torn");
    assert!(torn >= 2, "torn in two in 2 of 3 or more");
    for r in runs.iter().filter(|r| r.torn.is_some()) {
        assert!(r.tension >= r.rating, "torn only past what tears it");
        assert!(r.gap > 1.0, "the halves apart");
    }
}

/// A player run for a berserk move (`only`), the spider set down `d` m off.
pub(crate) fn player_move(
    kind: Kind,
    start: usize,
    secs: f32,
) -> (Option<f32>, Vec<Done>, Vec<String>) {
    let mut g = floor();
    stand_at(&mut g, 0, AT);
    let k = start as f32 - 1.0;
    let i = spider_here(&mut g, AT + Vec3::new(k * 0.4, 0.0, -9.0), 0.0);
    g.spiders[i].berserk_at = Some(g.tick);
    g.spiders[i].moves.only = Some(kind);
    let mut dead = None;
    let mut rows = Vec::new();
    for t in 0..(secs / DT) as u64 {
        g.step();
        g.events.clear();
        let now = t as f32 * DT;
        if t % 30 == 0 {
            rows.push(line(&g, i, now));
        }
        if dead.is_none() && matches!(g.players[0].mode, Mode::Dead { .. }) {
            dead = Some(now);
        }
        if dead.is_some() && g.spiders[i].moves.act.is_none() {
            break;
        }
    }
    let d = done(&g, i);
    println!(
        "MOVES player {} start {start}: dead {dead:?}, {d:?}",
        kind.word()
    );
    (dead, d, rows)
}

/// Rip at a player (D-209: "actually that would be a cool kill method against players too"): a
/// berserk spider's stab kills, and the body is torn in two at the waist.
#[test]
fn a_berserk_spider_rips_a_player_in_two() {
    let mut torn = 0;
    for s in 0..3 {
        let (dead, d, rows) = player_move(Kind::Rip, s, 25.0);
        for r in &rows {
            println!("{r}");
        }
        if dead.is_some() && d.iter().any(|d| d.kind == Kind::Rip && d.did) {
            torn += 1;
        }
    }
    println!("MOVES player rips: {torn} of 3");
    assert!(torn >= 2);
}

/// Throw up (D-209): a berserk spider takes a player up and throws them; measured how high and how
/// fast they leave its foot (the fall is D-175's).
#[test]
fn a_berserk_spider_throws_a_player_up() {
    let (dead, d, rows) = player_move(Kind::Throw, 1, 20.0);
    for r in &rows {
        println!("{r}");
    }
    let t = d.iter().find(|d| d.kind == Kind::Throw && d.did);
    println!("MOVES throw: dead {dead:?}, {t:?}");
    assert!(t.is_some(), "taken up and thrown");
}

/// Slam (D-209): a berserk spider slams a player on the ground until they die and their body
/// comes apart by the gore's rules.
#[test]
fn a_berserk_spider_slams_a_player() {
    let (dead, d, rows) = player_move(Kind::Slam, 1, 25.0);
    for r in &rows {
        println!("{r}");
    }
    let s = d.iter().find(|d| d.kind == Kind::Slam);
    println!("MOVES slam: dead {dead:?}, {s:?}");
    assert!(
        s.is_some_and(|s| s.held && s.slams >= 1),
        "taken up and slammed"
    );
}

/// The car (D-209; the owner: "pick up a nearby car and smash on top of them, throw a car at
/// them"; "if it can use its grip to remain stationary while picking things up with its
/// strength"): both front feet on an empty sedan beside it, lifted with its other feet gripping the
/// ground: how high it rises and what the holds carry. A measure.
#[test]
#[ignore = "a measure: cargo test spidermoves_car_lift -- --ignored --nocapture"]
fn spidermoves_car_lift() {
    for model in ["mini", "sedan"] {
        let mut g = floor();
        stand_at(&mut g, 0, AT + Vec3::new(0.0, 0.0, 60.0));
        let slot =
            crate::tests::spiders3::car_at(&mut g, model, AT + Vec3::new(0.0, 0.6, 0.0), 0.0);
        for _ in 0..30 {
            g.step();
        }
        let i = spider_here(
            &mut g,
            AT + Vec3::new(4.0, 0.0, 0.0),
            -std::f32::consts::FRAC_PI_2,
        );
        for _ in 0..30 {
            g.step();
        }
        g.begin_move(i, Kind::Smash, Prey::Car(slot), None);
        let mut rows = Vec::new();
        for t in 0..(15.0 / DT) as u64 {
            g.step();
            g.events.clear();
            if t % 30 == 0 {
                rows.push(line(&g, i, t as f32 * DT));
            }
            if g.spiders[i].moves.act.is_none() && t > 60 {
                break;
            }
        }
        for r in &rows {
            println!("{r}");
        }
        println!("MOVES car lift {model}: {:?}", done(&g, i));
    }
}

/// The car brought down on someone or thrown at them (D-209 and its addition; the owner,
/// 2026-11-28: "maybe it can grab/grip the car from the top to lift it all the way up", then "spider
/// work is okay but let's keep working on both a bit more"): a player standing 2.6 m off an empty
/// car's side, the spider 6 m off its other side, told the move at them (`begin_move`, the car the
/// one by them); `starts` runs of each of `models`. Each run's lift, the re-grips, how near the car's
/// middle came over them, how fast it left the feet, and whether they died of it. A measure.
pub(crate) fn car_run(
    model: &'static str,
    kind: Kind,
    start: usize,
) -> (Option<Done>, Option<f32>) {
    let r = car_watch(model, kind, start, 2.6);
    (r.done, r.dead)
}

/// What a car move came to for the one it was at (`car_watch`).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct CarRun {
    pub(crate) done: Option<Done>,
    /// When they died (s); when the car first met them from above (its contact's normal
    /// pointing down on them, s) and how fast it closed on them at most (m/s, any contact).
    pub(crate) dead: Option<f32>,
    pub(crate) above: Option<f32>,
    pub(crate) closing: f32,
    /// Whether they died crushed under the car (`Game::crushes`).
    pub(crate) crushed: bool,
    /// The car's roll toward them at the end (degrees), how far its middle ended from where they
    /// stood (m) and how far it went toward them (m), and how near any of it came to them (m, the
    /// gap between its parts' boxes and their middle at chest height).
    pub(crate) roll_end: f32,
    pub(crate) gap_end: f32,
    pub(crate) toward: f32,
    pub(crate) nearest: f32,
    /// How high the car's middle rose at most over where it stood (m: hoisted whole, not tipped).
    pub(crate) peak: f32,
}

/// `car_run` with the one it is at `gap` m off the car's middle, watched 4 s past the move's end.
pub(crate) fn car_watch(model: &'static str, kind: Kind, start: usize, gap: f32) -> CarRun {
    let mut g = floor();
    stand_at(&mut g, 0, AT);
    let slot = crate::tests::spiders3::car_at(&mut g, model, AT + Vec3::new(-gap, 0.6, 0.0), 0.0);
    for _ in 0..30 {
        g.step();
    }
    let k = start as f32 - 1.0;
    let i = spider_here(
        &mut g,
        AT + Vec3::new(-gap - 6.0, 0.0, k * 0.5),
        std::f32::consts::FRAC_PI_2,
    );
    for _ in 0..30 {
        g.step();
    }
    let id = g.players[0].id;
    g.begin_move(i, kind, Prey::Player(id), None);
    let mut run = CarRun {
        nearest: f32::INFINITY,
        ..Default::default()
    };
    let start = pose(&g.world, g.vehs[slot].built.chassis).map_or(Vec3::ZERO, |p| p.0);
    let mut rows = Vec::new();
    let mut ended: Option<u64> = None;
    for t in 0..(40.0 / DT) as u64 {
        g.step();
        let now = t as f32 * DT;
        if g.events
            .iter()
            .any(|e| e["k"] == "crush" && e["id"] == json!(id))
        {
            run.crushed = true;
        }
        g.events.clear();
        if t % 30 == 0 {
            rows.push(line(&g, i, now));
        }
        if let Some(c) = g.players[0].character
            && let Ok(ch) = g.world.character(c)
        {
            for ct in ch.active_contacts() {
                if !ct.body.is_some_and(|b| g.vehicle_of(b) == Some(slot)) {
                    continue;
                }
                let n = Vec3::from(ct.contact_normal);
                let v = Vec3::from(ct.linear_velocity);
                run.closing = run.closing.max(v.dot(n));
                if std::env::var_os("MOVES_CONTACTS").is_some() && v.length() > 1.0 {
                    let feet = Vec3::from(ch.position());
                    println!(
                        "contact {now:.2} s: at {:.2?} over their feet, normal {n:.2?}, the car's point going {v:.2?}",
                        Vec3::from(ct.position) - feet
                    );
                }
                if n.y < -0.3 && run.above.is_none() {
                    run.above = Some(now);
                }
            }
        }
        if let Some(c) = g.players[0].character
            && let Ok(ch) = g.world.character(c)
        {
            let chest = Vec3::from(ch.position()) + Vec3::Y * 1.3;
            let v = &g.vehs[slot];
            for b in std::iter::once(v.built.chassis).chain(
                v.built
                    .panels
                    .iter()
                    .filter(|p| p.weld.is_some())
                    .map(|p| p.body),
            ) {
                if let Ok(body) = g.world.body(b)
                    && let Some((lo, hi)) = body.world_bounds()
                {
                    let (lo, hi) = (Vec3::from(lo), Vec3::from(hi));
                    let d = (chest.clamp(lo, hi) - chest).length();
                    run.nearest = run.nearest.min(d);
                }
            }
        }
        if let Some((c, _)) = pose(&g.world, g.vehs[slot].built.chassis) {
            run.peak = run.peak.max(c.y - start.y);
        }
        if run.dead.is_none() && matches!(g.players[0].mode, Mode::Dead { .. }) {
            run.dead = Some(now);
        }
        if g.spiders[i].moves.act.is_none() && t > 60 && ended.is_none() {
            ended = Some(t);
        }
        if ended.is_some_and(|e| t > e + (4.0 / DT) as u64) {
            break;
        }
    }
    if std::env::var_os("MOVES_ROWS").is_some() {
        for r in &rows {
            println!("{r}");
        }
    }
    if let Some((c, r)) = pose(&g.world, g.vehs[slot].built.chassis) {
        let up = r * Vec3::Y;
        run.roll_end = up.x.atan2(up.y).to_degrees();
        run.gap_end = (c - AT).with_y(0.0).length();
        run.toward = c.x - start.x;
    }
    run.done = done(&g, i).into_iter().find(|d| d.kind == kind);
    run
}

/// The car flipped toward someone standing beside it (D-209's third addition; the owner: "pick up a
/// nearby car and smash on top of them", "keep trying"): a player 2.0 m off an empty car's middle (its
/// far side about 1.3 m from them), the spider 6 m off its other side, told the flip at them; a mini
/// and a sedan, three starts each. The car on its side toward them (rolled 60 to 120 degrees) 4 s
/// after the move in 2 of 3 or more of each; whether it crushed them is printed, not asked (D-209's
/// third addition: the flip stays off).
#[test]
fn a_spider_flips_a_car_onto_its_side() {
    for model in ["mini", "sedan"] {
        let (mut tipped, mut crushed) = (0, 0);
        for s in 0..3 {
            let r = car_watch(model, Kind::Flip, s, 2.0);
            println!(
                "MOVES flip {model} start {s}: crushed {}, dead {:?}, rolled {:.0} degrees when let go, the car ended rolled {:.0}, {:?}",
                r.crushed,
                r.dead,
                r.done.map_or(0.0, |d| d.roll),
                r.roll_end,
                r.done.map(|d| (d.held, d.did, d.force))
            );
            if (60.0..=120.0).contains(&r.roll_end) {
                tipped += 1;
            }
            if r.crushed {
                crushed += 1;
            }
        }
        println!("MOVES flip {model}: on its side in {tipped} of 3, crushed them in {crushed}");
        assert!(tipped >= 2, "a {model} on its side in {tipped} of 3");
    }
}

/// The car flipped through the berserk menu (D-209's third addition): an empty car 2.0 m off a
/// player standing, a berserk spider set down 9 m off (beyond the car's end, `start` 0.4 m apart)
/// with the flip its only move, so it comes within its 4 m first and goes round the car to its other
/// side. Whether it flipped the car and crushed them within 40 s. A measure.
#[test]
#[ignore = "a measure: cargo test spidermoves_car_flip_menu -- --ignored --nocapture"]
fn spidermoves_car_flip_menu() {
    for model in ["mini", "sedan"] {
        let mut crushed = 0;
        for start in 0..3 {
            if std::env::var("MOVES_CAR_START").is_ok_and(|v| v != start.to_string())
                || std::env::var("MOVES_CAR_MODEL").is_ok_and(|v| v != model)
            {
                continue;
            }
            let mut g = floor();
            stand_at(&mut g, 0, AT);
            let slot =
                crate::tests::spiders3::car_at(&mut g, model, AT + Vec3::new(-2.0, 0.6, 0.0), 0.0);
            for _ in 0..30 {
                g.step();
            }
            let k = start as f32 - 1.0;
            let i = spider_here(&mut g, AT + Vec3::new(k * 0.4, 0.0, -9.0), 0.0);
            g.spiders[i].berserk_at = Some(g.tick);
            g.spiders[i].moves.only = Some(Kind::Flip);
            let id = g.players[0].id;
            let mut hit = false;
            let mut dead = None;
            for t in 0..(40.0 / DT) as u64 {
                g.step();
                if g.events
                    .iter()
                    .any(|e| e["k"] == "crush" && e["id"] == json!(id))
                {
                    hit = true;
                }
                g.events.clear();
                if std::env::var_os("MOVES_ROWS").is_some() && t % 30 == 0 {
                    let (c, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
                    let f = r * Vec3::Z;
                    println!(
                        "{} | car at ({:.2}, {:.2}) heading {:.0}",
                        line(&g, i, t as f32 * DT),
                        c.x - AT.x,
                        c.z - AT.z,
                        f.x.atan2(f.z).to_degrees()
                    );
                }
                if dead.is_none() && matches!(g.players[0].mode, Mode::Dead { .. }) {
                    dead = Some(t as f32 * DT);
                    break;
                }
            }
            let _ = slot;
            if hit {
                crushed += 1;
            }
            println!(
                "MOVES flip menu {model} start {start}: crushed {hit}, dead {dead:?}, moves {:?}",
                done(&g, i)
                    .iter()
                    .map(|d| (d.kind.word(), d.held, d.did, (d.roll).round()))
                    .collect::<Vec<_>>()
            );
        }
        println!("MOVES flip menu {model}: crushed in {crushed} of 3");
    }
}

/// The car flipped onto them, measured (D-209's third addition; the owner, 2026-11-28/29: "pick up a nearby car
/// and smash on top of them", "keep trying"): a player standing `MOVES_CAR_GAP` m (2.6 unless set) off
/// an empty car's middle, the spider 6 m off its other side, told the flip at them; a mini and a
/// sedan, three starts each. Whether its holds took the sill, how far it rolled the car, whether the
/// car came down on them and whether they died of it. A measure.
#[test]
#[ignore = "a measure: cargo test spidermoves_car_flip -- --ignored --nocapture"]
fn spidermoves_car_flip() {
    let gap: f32 = std::env::var("MOVES_CAR_GAP")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(2.6);
    let models: Vec<&'static str> = match std::env::var("MOVES_CAR_MODEL").as_deref() {
        Ok("mini") => vec!["mini"],
        Ok("sedan") => vec!["sedan"],
        _ => vec!["mini", "sedan"],
    };
    for &model in &models {
        let (mut over, mut killed) = (0, 0);
        for s in 0..3 {
            if std::env::var("MOVES_CAR_START").is_ok_and(|v| v != s.to_string()) {
                continue;
            }
            let r = car_watch(model, Kind::Flip, s, gap);
            if r.above.is_some() {
                over += 1;
            }
            if r.crushed {
                killed += 1;
            }
            println!(
                "MOVES car flip {model} gap {gap} start {s}: {}, the car on them from above at {:?} s, closing {:.1} m/s at most, dead {:?} (crushed {}), the car ended rolled {:.0} degrees, its middle {:.2} m from them, went {:.2} m toward them, came within {:.2} m of their chest, its middle rose {:.2} m at most",
                match r.done {
                    Some(d) => format!(
                        "held {}, rolled {:.0} degrees when let go, holds {:.1} kN at most, done {}, {:.1} s",
                        d.held,
                        d.roll,
                        d.force / 1000.0,
                        d.did,
                        d.secs
                    ),
                    None => "no move".to_string(),
                },
                r.above,
                r.closing,
                r.dead,
                r.crushed,
                r.roll_end,
                r.gap_end,
                r.toward,
                r.nearest,
                r.peak
            );
        }
        println!("MOVES car flip {model} gap {gap}: on them {over} of 3, crushed {killed} of 3");
    }
}

#[test]
#[ignore = "a measure: cargo test spidermoves_car_smash -- --ignored --nocapture"]
fn spidermoves_car_smash() {
    let kinds: Vec<Kind> = match std::env::var("MOVES_CAR_KIND").as_deref() {
        Ok("hurl") => vec![Kind::Hurl],
        Ok("both") => vec![Kind::Smash, Kind::Hurl],
        _ => vec![Kind::Smash],
    };
    let models: Vec<&'static str> = match std::env::var("MOVES_CAR_MODEL").as_deref() {
        Ok("mini") => vec!["mini"],
        Ok("sedan") => vec!["sedan"],
        _ => vec!["mini", "sedan"],
    };
    for &kind in &kinds {
        for &model in &models {
            let mut worked = 0;
            for s in 0..3 {
                if std::env::var("MOVES_CAR_START").is_ok_and(|v| v != s.to_string()) {
                    continue;
                }
                let (d, dead) = car_run(model, kind, s);
                // (brought down or thrown with its middle over them, within the carry's reach)
                let ok = d.is_some_and(|d| d.did && d.over < 0.6);
                if ok {
                    worked += 1;
                }
                println!(
                    "MOVES car {} {model} start {s}: {}, dead {dead:?}",
                    kind.word(),
                    match d {
                        Some(d) => format!(
                            "held {}, rose {:.2} m, holds {:.1} kN at most, re-gripped {}, over them within {:.2} m, let go at {:.1} m/s ({:.1} up), done {}",
                            d.held,
                            d.rose,
                            d.force / 1000.0,
                            d.regrips,
                            d.over,
                            d.out,
                            d.up,
                            d.did
                        ),
                        None => "no move".to_string(),
                    }
                );
            }
            println!(
                "MOVES car {} {model}: over them in {worked} of 3",
                kind.word()
            );
        }
    }
}

/// Lasso (D-209: "pick up zombies by the leg like a lasso and throw them at other zombies or
/// players"): a berserk spider with a zombie standing beside it takes the zombie by a leg, swings it
/// and lets go toward the player. Measured: how fast it left the foot and how far it flew toward
/// the player.
#[test]
fn a_berserk_spider_throws_a_zombie_by_its_leg() {
    let mut g = floor();
    stand_at(&mut g, 0, AT);
    let i = spider_here(&mut g, AT + Vec3::new(0.0, 0.0, -3.6), 0.0);
    g.spawn_zombie(AT + Vec3::new(3.0, 0.0, -4.5), 0.0)
        .expect("a zombie");
    let z = g.zombies.len() - 1;
    let serial = g.zombies[z].serial;
    g.spiders[i].berserk_at = Some(g.tick);
    g.spiders[i].moves.only = Some(Kind::Lasso);
    let mut thrown: Option<(f32, Vec3)> = None;
    let mut nearest = f32::INFINITY;
    let mut rows = Vec::new();
    for t in 0..(25.0 / DT) as u64 {
        g.step();
        g.events.clear();
        let now = t as f32 * DT;
        if t % 30 == 0 {
            rows.push(line(&g, i, now));
        }
        let lasso = done(&g, i)
            .into_iter()
            .find(|d| d.kind == Kind::Lasso && d.did);
        if let Some(zi) = g.zombie_by_serial(serial) {
            let p = State::read(&g.world, &g.zombies[zi].body).pos[h::PELVIS];
            if thrown.is_none() && lasso.is_some() {
                thrown = Some((now, p));
            }
            if let Some((at, _)) = thrown
                && now < at + 2.0
            {
                nearest = nearest.min(p.with_y(0.0).distance(AT.with_y(0.0)));
            }
        }
        if thrown.is_some_and(|t| now > t.0 + 2.0) {
            break;
        }
    }
    for r in &rows {
        println!("{r}");
    }
    let d = done(&g, i);
    println!("MOVES lasso: thrown {thrown:?}, came within {nearest:.2} m of the player, {d:?}");
    let l = d.iter().find(|d| d.kind == Kind::Lasso);
    assert!(
        l.is_some_and(|l| l.held && l.did),
        "taken by the leg and thrown"
    );
}

/// Car `slot`'s door nearest `near` torn off and left lying (a part to use as a weapon): its body.
fn door_lying(g: &mut Game, slot: usize, near: Vec3) -> BodyId {
    let k = g.car_door(slot, near).expect("a door");
    let p = &mut g.vehs[slot].built.panels[k];
    p.detach(&mut g.world);
    p.body
}

/// Weapon (D-209: "use ripped off doors or car parts and swipe and fling as weapons"): a berserk
/// spider with a torn-off door lying by it takes it up, swings it at the player and flings it.
#[test]
fn a_berserk_spider_swings_a_door_at_a_player() {
    let mut g = floor();
    stand_at(&mut g, 0, AT);
    let slot = crate::tests::spiders3::car_at(&mut g, "sedan", AT + Vec3::new(5.5, 0.6, -2.0), 0.0);
    for _ in 0..30 {
        g.step();
    }
    let (c, _) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let door = door_lying(&mut g, slot, c - Vec3::X * 2.0);
    for _ in 0..60 {
        g.step();
    }
    let at = g.body_at(door);
    println!(
        "MOVES swipe: the door {:.1} kg, loose {}, {:.2} m over the floor",
        g.world
            .body(door)
            .ok()
            .and_then(|b| b.mass())
            .unwrap_or(0.0),
        g.loose(door),
        at.y
    );
    let i = spider_here(&mut g, AT + Vec3::new(0.0, 0.0, -9.0), 0.0);
    g.spiders[i].berserk_at = Some(g.tick);
    g.spiders[i].moves.only = Some(Kind::Swipe);
    let mut rows = Vec::new();
    for t in 0..(25.0 / DT) as u64 {
        g.step();
        g.events.clear();
        if t % 30 == 0 {
            rows.push(line(&g, i, t as f32 * DT));
        }
        if done(&g, i).iter().any(|d| d.kind == Kind::Swipe) {
            break;
        }
    }
    for r in &rows {
        println!("{r}");
    }
    let d = done(&g, i);
    println!(
        "MOVES swipe: the door moved {:.2} m, the player {}, {d:?}",
        g.body_at(door).distance(at),
        if matches!(g.players[0].mode, Mode::Dead { .. }) {
            "dead"
        } else {
            "alive"
        }
    );
    let s = d.iter().find(|d| d.kind == Kind::Swipe);
    assert!(
        s.is_some_and(|s| s.held && s.did),
        "the door taken up and flung"
    );
}

/// The menu (D-209: "there should be a few options for berserk spiders to choose from ...
/// sometimes using many of those in a row"): a berserk spider at a player standing with a zombie
/// and a lying door about, `RUNS` starts; which moves come up, how many in a row. A measure.
#[test]
#[ignore = "a measure: cargo test spidermoves_menu -- --ignored --nocapture"]
fn spidermoves_menu() {
    let runs: usize = std::env::var("RUNS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(6);
    let mut counts: std::collections::BTreeMap<&'static str, (u32, u32)> = Default::default();
    for r in 0..runs {
        let mut g = floor();
        stand_at(&mut g, 0, AT);
        let i = spider_here(
            &mut g,
            AT + Vec3::new(r as f32 * 0.3 - 0.75, 0.0, -9.0),
            0.0,
        );
        g.spawn_zombie(AT + Vec3::new(2.5, 0.0, -7.0), 0.0).ok();
        g.spiders[i].berserk_at = Some(g.tick);
        let mut seq = Vec::new();
        for _ in 0..(40.0 / DT) as u64 {
            g.step();
            g.events.clear();
            if matches!(g.players[0].mode, Mode::Dead { .. }) && g.spiders[i].moves.act.is_none() {
                break;
            }
        }
        for d in done(&g, i) {
            let e = counts.entry(d.kind.word()).or_default();
            e.0 += 1;
            e.1 += d.did as u32;
            seq.push(format!(
                "{}{}",
                d.kind.word(),
                if d.did { "" } else { "(no)" }
            ));
        }
        println!("MOVES menu run {r}: {}", seq.join(" > "));
    }
    println!("MOVES menu: chosen and done {counts:?}");
}

/// What the moves cost (D-209, phase 4): `n` berserk spiders each at a player of its own 30 m
/// apart, every one in the menu's moves, the step's time over 20 s from 2 s; against the same with
/// the moves off. A measure.
#[test]
#[ignore = "a measure: cargo test spidermoves_cost -- --ignored --nocapture"]
fn spidermoves_cost() {
    for n in [1usize, 4] {
        for on in [false, true] {
            let mut g = Game::new(1987, &repo_root()).expect("a game");
            for _ in 0..n {
                let (tx, rx) = mpsc::channel();
                drop(rx);
                g.join(tx);
            }
            g.world
                .create_body(
                    &Shape::new_box(oxijolt::Vec3::new(400.0, 1.0, 400.0)).unwrap(),
                    &BodySettings::new_static()
                        .position(RVec3::new(AT.x, -1.0, AT.z))
                        .friction(0.9),
                )
                .unwrap();
            crate::tests::smart::clear(&mut g);
            g.den.tune.moves = on;
            for k in 0..n {
                let base = AT + Vec3::new(k as f32 * 30.0 - 45.0, 0.0, 0.0);
                stand_at(&mut g, k, base);
                let i = spider_here(&mut g, base + Vec3::new(0.0, 0.0, -9.0), 0.0);
                g.spiders[i].berserk_at = Some(g.tick);
                g.spawn_zombie(base + Vec3::new(2.5, 0.0, -7.0), 0.0).ok();
            }
            for _ in 0..(2.0 / DT) as u64 {
                g.step();
                g.events.clear();
            }
            let t0 = std::time::Instant::now();
            let steps = (20.0 / DT) as u64;
            let mut moving = 0u64;
            for _ in 0..steps {
                g.step();
                g.events.clear();
                moving += g.spiders.iter().filter(|s| s.moves.act.is_some()).count() as u64;
            }
            let ms = t0.elapsed().as_secs_f64() * 1000.0 / steps as f64;
            let made: usize = g.spiders.iter().map(|s| s.moves.done.len()).sum();
            println!(
                "MOVES cost: {n} spiders, moves {on}: {ms:.2} ms a step, {:.1} spider-s in a move, {made} moves",
                moving as f64 * DT as f64
            );
        }
    }
}

/// One toss run (D-209's addition): a berserk spider tossing player 0 (`player_move`'s scene),
/// `secs` s or until they are dead and the move over. Each toss's let-go, the highest the thrown
/// body rose over the floor after it, and how they died if they did: the time, and whether by the
/// landing (thrown and meeting the ground at speed: the most downward speed in the second before,
/// m/s) or by something else (a bite).
pub(crate) struct Tossed {
    pub(crate) tosses: Vec<Done>,
    pub(crate) highest: f32,
    pub(crate) dead: Option<f32>,
    pub(crate) into: f32,
    pub(crate) by_landing: bool,
}

pub(crate) fn toss_run(start: usize, secs: f32) -> Tossed {
    let mut g = floor();
    stand_at(&mut g, 0, AT);
    let k = start as f32 - 1.0;
    let i = spider_here(&mut g, AT + Vec3::new(k * 0.4, 0.0, -9.0), 0.0);
    g.spiders[i].berserk_at = Some(g.tick);
    g.spiders[i].moves.only = Some(Kind::Throw);
    let mut out = Tossed {
        tosses: Vec::new(),
        highest: 0.0,
        dead: None,
        into: 0.0,
        by_landing: false,
    };
    let mut fall: VecDeque<(f32, bool)> = VecDeque::new();
    for t in 0..(secs / DT) as u64 {
        g.step();
        g.events.clear();
        let now = t as f32 * DT;
        let thrown = match g.players[0].mode {
            Mode::Thrown { body, .. } => g.world.body(body).ok().map(|b| {
                (
                    Vec3::from(b.position()).y - AT.y,
                    Vec3::from(b.linear_velocity()).y,
                )
            }),
            _ => None,
        };
        if let Some((y, vy)) = thrown
            && !g.spiders[i]
                .moves
                .act
                .as_ref()
                .is_some_and(|a| !a.holds.is_empty())
        {
            out.highest = out.highest.max(y);
            if std::env::var_os("MOVES_TRACK").is_some() && t % 3 == 0 && y > 0.6 {
                println!("track {now:.2} s: thrown body {y:.2} m up, going up {vy:.2} m/s");
            }
        }
        fall.push_back((thrown.map_or(0.0, |x| x.1), thrown.is_some()));
        if fall.len() > 60 {
            fall.pop_front();
        }
        if out.dead.is_none() && matches!(g.players[0].mode, Mode::Dead { .. }) {
            out.dead = Some(now);
            out.into = -fall.iter().map(|f| f.0).fold(0.0, f32::min);
            out.by_landing = fall.iter().rev().take(36).any(|f| f.1) && out.into > 8.0;
        }
        if out.dead.is_some() && g.spiders[i].moves.act.is_none() {
            break;
        }
    }
    out.tosses = done(&g, i)
        .into_iter()
        .filter(|d| d.kind == Kind::Throw && d.did)
        .collect();
    out
}

/// The toss (D-209 and its addition; the owner, 2026-11-28: "make the legs stronger, or use two
/// legs to toss", then "spider work is okay but let's keep working on both a bit more"): both front
/// feet under a player, swung up together, three starts; how fast the body leaves its feet, how high
/// it rises, and whether the landing kills (D-175: 13.7 m/s into the ground at the world's gravity).
/// `MOVEK_TOSS_*` set the swing's numbers. A measure.
#[test]
#[ignore = "a measure: cargo test spidermoves_toss -- --ignored --nocapture"]
fn spidermoves_toss() {
    let mut killed = 0;
    for s in 0..3 {
        let r = toss_run(s, 20.0);
        if r.by_landing {
            killed += 1;
        }
        println!(
            "MOVES toss start {s}: up {:?} m/s, out {:?} m/s, highest {:.1} m, dead {:?} by the landing {} (into the ground at {:.1} m/s)",
            r.tosses
                .iter()
                .map(|t| (t.up * 10.0).round() / 10.0)
                .collect::<Vec<_>>(),
            r.tosses
                .iter()
                .map(|t| (t.out * 10.0).round() / 10.0)
                .collect::<Vec<_>>(),
            r.highest,
            r.dead,
            r.by_landing,
            r.into
        );
    }
    println!("MOVES toss: killed by the landing in {killed} of 3");
}

/// The crush rule (D-209's third addition, `Game::crushes`), measured: a box of each mass let fall
/// from each height over the head of a player standing on the far floor. Whether they died crushed,
/// and how fast it came down on them. A measure.
#[test]
#[ignore = "a measure: cargo test crush_measured -- --ignored --nocapture"]
fn crush_measured() {
    for mass in [100.0, 300.0, 1000.0] {
        for over in [0.05, 0.3, 1.0, 3.0] {
            let mut g = floor();
            stand_at(&mut g, 0, AT);
            let id = g.players[0].id;
            let half = Vec3::new(0.5, 0.25, 0.5);
            let b = crate_at(&mut g, AT + Vec3::Y * (1.8 + over), half, mass);
            let mut crushed = false;
            let mut fastest: f32 = 0.0;
            for _ in 0..(3.0 / DT) as u64 {
                if let Ok(body) = g.world.body(b) {
                    fastest = fastest.max(-Vec3::from(body.linear_velocity()).y);
                }
                g.step();
                if g.events
                    .iter()
                    .any(|e| e["k"] == "crush" && e["id"] == json!(id))
                {
                    crushed = true;
                }
                g.events.clear();
                if crushed {
                    break;
                }
            }
            println!(
                "MOVES crush {mass:.0} kg from {over:.2} m over their head: crushed {crushed}, falling at {fastest:.1} m/s at most, dead {}",
                matches!(g.players[0].mode, Mode::Dead { .. })
            );
        }
    }
}

/// The crush rule and a car on its wheels (D-193's addition of 2026-12-02): a sedan rocked hard on
/// its springs toward a player standing at its side (as the spider rocks it tearing at its door)
/// swings its roof's edge down past their shoulder, but it stands on its wheels and is not coming
/// down on them: no crush; a 300 kg box let fall 0.3 m onto their head still crushes them (the flip,
/// a car tipped onto them off its wheels, is `a_spider_flips_a_car_onto_its_side`).
#[test]
fn a_car_rocked_against_someone_beside_it_does_not_crush_them() {
    let crushed = |g: &Game| g.events.iter().any(|e| e["k"] == "crush");
    let mut rocked = Vec::new();
    for roll in [1.5f32, 2.5] {
        let mut g = floor();
        let slot =
            crate::tests::spiders3::car_at(&mut g, "sedan", AT + Vec3::new(0.0, 0.6, 0.0), 0.0);
        for _ in 0..30 {
            g.step();
        }
        let (c, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        let half = g.vehs[slot].file.chassis.size[0] / 2.0;
        stand_at(
            &mut g,
            0,
            (c + r * Vec3::new(half + 0.35, 0.0, 0.0)).with_y(AT.y + 0.05),
        );
        g.events.clear();
        // (rolled toward them about its length, its +x side going down)
        if let Ok(mut b) = g.world.body_mut(g.vehs[slot].built.chassis) {
            b.activate();
            let _ = b.set_angular_velocity((r * Vec3::new(0.0, 0.0, -roll)).into());
        }
        let mut hit = false;
        for _ in 0..90 {
            g.step();
            hit |= crushed(&g);
            g.events.clear();
        }
        println!(
            "MOVES crush: a sedan rocked at {roll} rad/s toward a player at its side: crushed {hit}, dead {}",
            matches!(g.players[0].mode, Mode::Dead { .. })
        );
        rocked.push(hit);
    }
    let mut g = floor();
    stand_at(&mut g, 0, AT);
    crate_at(&mut g, AT + Vec3::Y * 2.1, Vec3::new(0.5, 0.25, 0.5), 300.0);
    let mut boxed = false;
    for _ in 0..90 {
        g.step();
        boxed |= crushed(&g);
        g.events.clear();
    }
    println!("MOVES crush: 300 kg from 0.3 m over their head: crushed {boxed}");
    assert!(
        rocked.iter().all(|h| !h),
        "a rocked car crushed them: {rocked:?}"
    );
    assert!(boxed, "the box crushed them");
}
