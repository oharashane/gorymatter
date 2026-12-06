//! The freeze of 2026-12-04 (a diagnosis; nothing here is a fix). What the owner met on dev on
//! 2026-12-03, as tests that fail today and say why:
//!
//!     cargo test -p play --release freeze_ -- --ignored --nocapture --test-threads=1

use super::*;

/// "The respawn button sometimes not working": dev's journal, 2026-12-03 22:59:53 "player 2: in a
/// robot's bubble", then 23:00:26 to 23:00:32 "player 2 asked to respawn" six times and no death,
/// until they left the page. In a bubble a player has no character (`bubble_make` takes it), and
/// `Game::kill_as` returns at once for a player with none; `kill_aboard`'s match has no arm for
/// `Mode::Bubble`. So the pause screen's Respawn (D-196) does nothing while a robot holds you.
/// On foot the same press kills at once (`respawn_from_the_pause_screen`). Fixed (D-194's
/// addition, the owner: "yes respawn should be available at all times"): `Game::bubble_burst`.
#[test]
fn freeze_respawn_in_a_robots_bubble() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    drop(rx);
    g.join(tx);
    crate::tests::smart::clear(&mut g);
    g.step();
    for _ in 0..30 {
        g.step();
    }
    assert!(g.bubble_make(0, None), "a bubble made");
    for _ in 0..60 {
        g.step();
    }
    assert!(g.in_bubble(0));
    let mut asked = 0;
    for n in 0..360 {
        if n % 60 == 0 {
            g.players[0].input.respawns += 1;
            asked += 1;
        }
        g.step();
    }
    let dead = matches!(g.players[0].mode, Mode::Dead { .. });
    println!(
        "FREEZE RESPAWN: asked {asked} times in 6 s in a robot's bubble: dead {dead}, still in the bubble {}",
        g.in_bubble(0)
    );
    assert!(dead || !g.in_bubble(0), "Respawn did nothing in the bubble");
}

/// A watchdog for a test's steps: `beat()` after each; a step that takes longer than `most` s
/// prints where it was (`census::phase_now`) and every thread's stack, then stops the process.
struct Watch {
    beat: std::sync::Arc<std::sync::atomic::AtomicU64>,
    born: Instant,
}

impl Watch {
    fn new(most: f32) -> Watch {
        let beat = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
        let born = Instant::now();
        let b = beat.clone();
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(Duration::from_millis(500));
                let quiet = (born.elapsed().as_millis() as u64)
                    .saturating_sub(b.load(std::sync::atomic::Ordering::Relaxed));
                if quiet as f32 > most * 1000.0 {
                    let (phase, tick) = crate::census::phase_now();
                    eprintln!(
                        "FREEZE HANG: no step for {:.1} s, in \"{phase}\" at tick {tick}",
                        quiet as f32 / 1000.0
                    );
                    crate::census::dump_stacks();
                    std::process::abort();
                }
            }
        });
        Watch { beat, born }
    }

    fn beat(&self) {
        self.beat.store(
            self.born.elapsed().as_millis() as u64,
            std::sync::atomic::Ordering::Relaxed,
        );
    }
}

/// The hang of 2026-12-03 23:02:15, tried on purpose: the journal's last lines were "player 3
/// bailed out of the trash at 54 km/h", "a lamp's post went down (148.7 kN, 146.3 kN·m)", "a loose
/// wand went (left)"; on 2026-11-21 15:34:30 "a tow crashed (140 km/h): its tank tore", "the tow's
/// wheel 1 knocked off at 44.6 m/s". Here each of `FREEZE_MODELS` (trash, tow and a sedan unless
/// given) is driven by player 0 at a lit lamp's post at each of `FREEZE_KMH` (54, 100, 140 unless
/// given), the player bailing out 4 m short (Q), then 8 s; every step timed. Prints each trial's
/// longest step and what it was in; a step over 20 s prints every thread's stack and stops.
///
///     cargo test -p play --release freeze_truck_into_a_post -- --ignored --nocapture
#[test]
#[ignore = "a measure (the freeze diagnosis)"]
fn freeze_truck_into_a_post() {
    let models = std::env::var("FREEZE_MODELS").unwrap_or_else(|_| "trash,tow,sedan".into());
    let speeds: Vec<f32> = crate::tests::smart::list("FREEZE_KMH", "54,100,140");
    let watch = Watch::new(20.0);
    for model in models.split(',') {
        for &kmh in &speeds {
            for (bail, enter) in [(true, true), (false, true), (false, false)] {
                let mut g = Game::new(1987, &repo_root()).expect("a game");
                // (the robots' service trucks, as a server's world has them)
                (g.trash.on, g.tow.on) = (true, true);
                let (tx, rx) = mpsc::channel();
                drop(rx);
                g.join(tx);
                g.step();
                watch.beat();
                let Some(slot) = g.vehs.iter().position(|v| v.model == model) else {
                    println!(
                        "FREEZE POST: no {model} in a test's town: {:?}",
                        g.vehs.iter().map(|v| v.model).collect::<Vec<_>>()
                    );
                    break;
                };
                // a lit post with nothing near, as the lamp post's own test picks
                let i = (0..g.posts.len())
                    .find(|&i| {
                        let p = &g.posts[i];
                        let base = pose(&g.world, p.body).unwrap().0;
                        !p.lights.is_empty()
                            && g.vehs.iter().all(|v| {
                                pose(&g.world, v.built.chassis)
                                    .is_none_or(|(c, _)| (c - base).with_y(0.0).length() > 20.0)
                            })
                    })
                    .expect("a lit post");
                let base = pose(&g.world, g.posts[i].body).unwrap().0;
                let out = g.posts[i].reach.normalize();
                let (m, group) = (g.vehs[slot].model, g.vehs[slot].group);
                let mut file = vehicle::load(&repo_root().join(vehicle::model_path(m))).unwrap();
                tune(&mut file);
                g.despawn_vehicle(slot);
                let dir = -out;
                let start = base.with_y(0.0) + out * 16.0;
                g.spawn_vehicle(
                    m,
                    file,
                    group,
                    start,
                    dir.x.atan2(dir.z).to_degrees(),
                    false,
                    None,
                )
                .unwrap();
                for _ in 0..10 {
                    g.step();
                    watch.beat();
                }
                let entered = enter && g.enter_running(0, slot).is_ok();
                if entered {
                    g.players[0].mode = Mode::Drive { veh: slot };
                }
                let v = &g.vehs[slot];
                let bodies: Vec<BodyId> = std::iter::once(v.built.chassis)
                    .chain(v.built.panels.iter().map(|p| p.body))
                    .collect();
                for b in bodies {
                    if let Ok(mut b) = g.world.body_mut(b) {
                        b.activate();
                        let _ = b.set_linear_velocity((dir * kmh / 3.6).into());
                    }
                }
                let (mut most, mut most_in, mut bailed) = (0.0f64, ("", 0u64), false);
                let mut speed_most = 0.0f32;
                for t in 0..(8.0 / DT) as usize {
                    let c = g.vehs[slot].built.chassis;
                    let at = pose(&g.world, c).map_or(Vec3::ZERO, |p| p.0);
                    if bail && !bailed && (at - base).with_y(0.0).length() < 8.0 {
                        g.players[0].input.quits += 1;
                        bailed = true;
                    }
                    g.players[0].input.f = if t < 30 { 1.0 } else { 0.0 };
                    let t0 = Instant::now();
                    g.step();
                    watch.beat();
                    let took = t0.elapsed().as_secs_f64() * 1000.0;
                    if took > most {
                        most = took;
                        most_in = (model, g.tick);
                    }
                    // (the fastest body in the world: a blow-up shows here first)
                    if t % 6 == 0 {
                        for p in g.world.active_body_poses() {
                            if let Ok(b) = g.world.body(p.id) {
                                let s = Vec3::from(b.linear_velocity()).length();
                                if !(s <= speed_most) {
                                    speed_most = s;
                                }
                            }
                        }
                    }
                }
                println!(
                    "FREEZE POST {model} at {kmh:.0} km/h, bail {bail}, a player in it {enter} (in the seat {entered}, bailed {bailed}, mode {:?}): the post {}, the longest step {most:.1} ms at tick {}, the fastest body seen {speed_most:.1} m/s, {} awake",
                    std::mem::discriminant(&g.players[0].mode),
                    if g.posts[i].weld.is_none() {
                        "down"
                    } else {
                        "standing"
                    },
                    most_in.1,
                    g.world.active_body_poses().len()
                );
            }
        }
    }
}

/// Objects are told to the page by their index in `Game::objs`, 16 bits of it in every snapshot
/// (`Game::snapshot`, `i as u16`; the page reads `getUint16`), and `add_obj` only ever pushes: an
/// object gone leaves its index dead for good. An empty world makes them steadily (zombies risen
/// and cleared, their pieces, debris, wrecks' parts), so a server left up passes 65,535. Here the
/// world of 1987 has as many made and taken away as brings its count there, then a crate set down
/// awake: its index is past 65,535, and the snapshot's 16 bits of it are the index of an object
/// made at the start that is still there. Failed then: the snapshot held that id twice (the old
/// object's pose and the crate's), so a page moved the old object to where the crate was. Fixed:
/// past 65,535 objects the snapshot's ids are 32 bits, its count's top bit saying so
/// (`Game::wide_ids`), and index 65,535 (the "none" of an eye or a hand) is never an object's.
#[test]
fn freeze_object_ids_wrap_past_65535() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    drop(rx);
    g.join(tx);
    g.step();
    let at_start = g.objs.len();
    while g.objs.len() < 65_536 + 40 {
        let o = g.add_obj(None, None, Vec::new());
        g.remove_obj(o);
    }
    let made = g.objs.len() - at_start;
    let crate_obj = g
        .spawn_loose(
            "crate",
            Vec3::new(1000.0, 5.0, 1000.0),
            Quat::IDENTITY,
            &[],
            true,
        )
        .expect("a crate");
    g.step();
    let snap = g.snapshot(true);
    let count = u16::from_le_bytes([snap[4], snap[5]]);
    let wide = count & 0x8000 != 0;
    let n = (count & 0x7fff) as usize;
    let size = if wide { 32 } else { 30 };
    let mut seen: HashMap<u32, u32> = HashMap::new();
    for k in 0..n {
        let o = 6 + k * size;
        let id = if wide {
            u32::from_le_bytes([snap[o], snap[o + 1], snap[o + 2], snap[o + 3]])
        } else {
            u16::from_le_bytes([snap[o], snap[o + 1]]) as u32
        };
        *seen.entry(id).or_default() += 1;
    }
    let short = crate_obj as u16;
    let alive = g.objs.iter().filter(|o| o.alive).count();
    println!(
        "FREEZE IDS: {at_start} objects at the start, {made} made and taken away, the crate is object {crate_obj} (16 bits of it {short}: object {short} is {}); the full snapshot's ids wide {wide}, {n} poses for {alive} objects alive, the crate's id {} times, {} ids more than once; object 65,535 alive {}",
        if g.objs[short as usize].alive {
            "alive"
        } else {
            "gone"
        },
        seen.get(&(crate_obj as u32)).copied().unwrap_or(0),
        seen.values().filter(|&&c| c > 1).count(),
        g.objs[65_535].alive
    );
    assert!(
        crate_obj > u16::MAX as usize,
        "the crate is object {crate_obj}"
    );
    assert!(wide, "the snapshot's ids are 16 bits");
    assert_eq!(n, alive, "poses for every object alive");
    assert_eq!(
        seen.get(&(crate_obj as u32)),
        Some(&1),
        "the crate's pose once"
    );
    assert!(seen.values().all(|&c| c == 1), "an id sent twice");
    assert!(
        !g.objs[65_535].alive,
        "object 65,535 is the snapshot's none"
    );
}

/// The watchdog's stacks (`census::dump_stacks`): gdb, started by the process itself, attaches to
/// it and prints every thread's stack. Run to see that it does on this machine:
///
///     cargo test -p play --release freeze_stacks -- --ignored --nocapture
#[test]
#[ignore = "a check by eye (the freeze diagnosis)"]
fn freeze_stacks_print() {
    let t0 = Instant::now();
    crate::census::dump_stacks();
    println!("FREEZE STACKS: took {:.1} s", t0.elapsed().as_secs_f32());
}

/// The audit for the fix above (D-194's addition, the owner: "yes respawn should be available at
/// all times"): the pause screen's Respawn kills at once from every way a player can be: on foot,
/// at a car's wheel, on a motorbike, beside a driver, at a beam car's wheel, thrown and rolling,
/// in a robot's bubble. Each from the town of 1987, its horde away.
#[test]
fn respawn_works_from_every_mode() {
    let mut out = Vec::new();
    for case in [
        "walk", "drive", "bike", "shotgun", "beam", "thrown", "bubble",
    ] {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        for _ in 0..2 {
            let (tx, rx) = mpsc::channel();
            drop(rx);
            g.join(tx);
        }
        crate::tests::smart::clear(&mut g);
        for _ in 0..30 {
            g.step();
        }
        let find = |g: &Game, m: &str| g.vehs.iter().position(|v| v.model == m);
        let ok = match case {
            "walk" => true,
            "drive" => find(&g, "sedan").is_some_and(|s| g.enter_running(0, s).is_ok()),
            "bike" => find(&g, "motorbike").is_some_and(|s| g.enter_running(0, s).is_ok()),
            "shotgun" => find(&g, "sedan").is_some_and(|s| {
                g.enter_running(1, s).is_ok()
                    && g.ride_shotgun_in(0, crate::seats::Car::Jolt(s), 0).is_ok()
            }),
            "beam" => {
                if g.beams.is_empty() {
                    false
                } else {
                    g.enter_beam_running(0, 0);
                    true
                }
            }
            "thrown" => {
                g.fall_rolls(0, Vec3::new(4.0, 0.0, 0.0), 6.0);
                true
            }
            "bubble" => g.bubble_make(0, None),
            _ => false,
        };
        for _ in 0..20 {
            g.step();
        }
        let mode = match g.players[0].mode {
            Mode::Walk => "on foot",
            Mode::Drive { .. } => "driving",
            Mode::Beam { .. } => "a beam car",
            Mode::Thrown { .. } => "thrown",
            Mode::Ride { .. } => "riding",
            Mode::Bubble { .. } => "a bubble",
            Mode::Dead { .. } => "dead",
        };
        g.players[0].input.respawns += 1;
        g.step();
        let dead = matches!(g.players[0].mode, Mode::Dead { .. });
        println!("RESPAWN AUDIT {case}: set up {ok}, {mode} when asked, dead the next tick {dead}");
        out.push((case, ok, dead));
    }
    let holes: Vec<&str> = out.iter().filter(|c| c.1 && !c.2).map(|c| c.0).collect();
    let unset: Vec<&str> = out.iter().filter(|c| !c.1).map(|c| c.0).collect();
    // (the town of 1987 may have no beam car)
    assert!(unset.iter().all(|&c| c == "beam"), "not set up: {unset:?}");
    assert!(holes.is_empty(), "Respawn did nothing: {holes:?}");
}
