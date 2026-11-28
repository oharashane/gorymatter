//! A zombie or a spider stuck dies (D-61; the owner, 2026-11-03: "let's make it so zombies or
//! spiders who are stuck, or missing over half of their legs, haven't moved in 10s, die"; then
//! "let's bump the stuck creatures rule from 10s to 30s", "rework the leg rule: any leg missing
//! for a zombie, and 4+ for spider", and "idle spiders can just stay idle, so yea i guess only
//! while hunting but motionless"). Short of legs is the same rule as stuck: hunting and not
//! moving, whatever it has lost; idle, it lives.
//!
//! Each one alive has a clock: where its body's middle (a zombie's pelvis, a spider's
//! cephalothorax) was when the clock last started, and when. The clock starts again whenever it
//! is not after anyone, or its middle has gone `MOVE` m across the ground from there; it runs
//! while it is after someone (a zombie asked to walk, run or crawl toward a player, a spider
//! told to move) and still more than `NEAR` m from them. Run to `STILL_FOR` s, it dies its own
//! death: a zombie's motors off and its brain gone (as a headless one lies), a spider as a car
//! kills it (D-51: limp, its corpse `AGAIN_AFTER` s, a new one far off, whole).
//!
//! A zombie knocked down is not cut short getting up: while it is down or getting up, and has
//! been for less than the brain's own first try (`DOWN_GRACE`), it does not die; and the first
//! time it is back on its feet the clock starts again (once, so one that falls and stands again
//! and again in the same place still dies).

use super::*;

/// How long without moving, seconds.
pub(crate) const STILL_FOR: f32 = 30.0;
/// How far its middle must go across the ground from where its clock started to count as
/// moving, m. (At 1 m a zombie walking into a wall, falling, getting up and wandering along it
/// never died: it went 1 to 2 m every few seconds, and stayed within 3 m of where it first met
/// the wall for 90 s.)
pub(crate) const MOVE: f32 = 3.0;
/// Within this of whoever it is after (its middle to their feet, m), it is at them, not stuck:
/// a zombie's grab reaches 0.75 m from its head, a spider's bite 0.6 m past its front.
pub(crate) const NEAR: f32 = 2.0;
/// A zombie down or getting up this long (s) has had the brain's first try at getting up (it
/// lies still at most 4 s, then tries for 12) and counts as stuck again.
const DOWN_GRACE: f32 = 16.0;

/// Who: a zombie by its pelvis's body (a cut rebuilds it, and starts its clock again), or a
/// spider by its place in the list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Who {
    Zombie(BodyId),
    Spider(usize),
}

#[derive(Clone, Copy, Debug)]
struct Clock {
    at: Vec3,
    since: u64,
    /// Since when it has been down or getting up (a zombie), and the get-ups its brain had
    /// counted, and whether a get-up has started the clock since it last moved.
    down: Option<u64>,
    ups: u32,
    rose: bool,
}

impl Clock {
    fn new(at: Vec3, tick: u64, ups: u32) -> Self {
        Self {
            at,
            since: tick,
            down: None,
            ups,
            rose: false,
        }
    }
}

/// A death the rule made (or, `dry`, would have made).
#[derive(Clone, Debug)]
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) struct Verdict {
    pub(crate) tick: u64,
    pub(crate) who: Who,
    /// Whether it was short of a leg (any off).
    pub(crate) maimed: bool,
    pub(crate) at: Vec3,
    /// How far it was from whoever it was after (m; infinite: nobody).
    pub(crate) gap: f32,
    /// A zombie's kind.
    pub(crate) kind: usize,
}

/// The clocks, and what the rule did.
#[derive(Default)]
pub(crate) struct Watch {
    zombies: Vec<(BodyId, Clock)>,
    spiders: Vec<Option<Clock>>,
    /// Tests: nobody dies; what would have is written down and its clock starts again.
    pub(crate) dry: bool,
    /// The last `SAID` deaths it made (or would have).
    pub(crate) said: Vec<Verdict>,
}

impl Watch {
    /// Spider `i` taken out of the list (a spawned one gone, D-177's addition): its clock goes and
    /// those after it move up one.
    pub(crate) fn spider_gone(&mut self, i: usize) {
        if i < self.spiders.len() {
            self.spiders.remove(i);
        }
    }
}

const SAID: usize = 256;

impl Game {
    /// After the step: every zombie and spider that has not moved `MOVE` m in `STILL_FOR` s
    /// while after someone out of reach dies.
    pub(crate) fn stuck(&mut self) {
        #[cfg(test)]
        let t0 = Instant::now();
        let tick = self.tick;
        let still = self.settings.ticks(crate::settings::K::StuckFor);
        let aggro = self.settings.get(crate::settings::K::Aggro);
        let grace = (DOWN_GRACE / DT).round() as u64;
        // whoever they are after: zombies as `zombies` finds them, spiders as `spiders` does
        let people: Vec<Vec3> = self
            .players
            .iter()
            .filter_map(|p| match (p.character, p.eye) {
                (Some(c), _) => self
                    .world
                    .character(c)
                    .ok()
                    .map(|c| Vec3::from(c.position())),
                (None, Some(e)) => self
                    .objs
                    .get(e)
                    .and_then(|o| o.body)
                    .and_then(|b| pose(&self.world, b))
                    .map(|(p, _)| p),
                _ => None,
            })
            .collect();
        let nearest = |from: Vec3, among: &[Vec3]| {
            among
                .iter()
                .map(|p| p.distance(from))
                .fold(f32::INFINITY, f32::min)
        };
        let mut dies: Vec<(Who, bool, Vec3, f32, usize)> = Vec::new();
        // (one at a limb, putting it back on, is busy, not stuck: one died stuck holding a leg to
        // its hip, D-206)
        let at_limb: Vec<u64> = self.reattach.jobs.iter().map(|j| j.serial).collect();
        // zombies
        let mut kept: Vec<(BodyId, Clock)> = Vec::with_capacity(self.zombies.len());
        for z in &self.zombies {
            let Some(br) = z.brain.as_ref() else { continue };
            let pelvis = z.body.parts[h::PELVIS];
            let Some((at, _)) = pose(&self.world, pelvis) else {
                continue;
            };
            let maimed = [
                h::THIGH_L,
                h::SHIN_L,
                h::FOOT_L,
                h::THIGH_R,
                h::SHIN_R,
                h::FOOT_R,
            ]
            .iter()
            .any(|&a| z.body.spec.parts[a].cut);
            let gap = nearest(at, &people);
            // (a smart one standing a moment to look is hunting still, D-89)
            let after = match br.want {
                brain::Mode::Walk | brain::Mode::Run => true,
                // (a crawler after whoever it sees or feels, or a sound, D-179)
                brain::Mode::Crawl if self.smart_tune.telepathy => {
                    gap < if z.hunts { HUNT } else { aggro }
                }
                brain::Mode::Crawl => z.eyes.on.is_some() || z.wits.heard.is_some(),
                brain::Mode::Idle => z.wits.hunting_still(),
            };
            let trying = z.settle == 0 && after && gap > NEAR && !at_limb.contains(&z.serial);
            let mut c = self
                .watch
                .zombies
                .iter()
                .find(|w| w.0 == pelvis)
                .map_or(Clock::new(at, tick, br.ups), |w| w.1);
            if !trying || (at - c.at).with_y(0.0).length() > MOVE {
                c = Clock::new(at, tick, br.ups);
            }
            if br.now == brain::Now::Skill {
                c.down = None;
            } else if c.down.is_none() {
                c.down = Some(tick);
            }
            if br.ups > c.ups {
                c.ups = br.ups;
                if !c.rose {
                    c.since = tick;
                    c.rose = true;
                }
            }
            let getting_up = c.down.is_some_and(|d| tick < d + grace);
            if tick >= c.since + still && !getting_up {
                dies.push((Who::Zombie(pelvis), maimed, at, gap, z.kind));
                c = Clock::new(at, tick, br.ups);
            }
            kept.push((pelvis, c));
        }
        self.watch.zombies = kept;
        // spiders
        let spots = self.player_spots();
        self.watch.spiders.resize(self.spiders.len(), None);
        for i in 0..self.spiders.len() {
            let s = &self.spiders[i];
            if s.dead.is_some() {
                self.watch.spiders[i] = None;
                continue;
            }
            let at = s.spider.torso_state(&self.world).0;
            if !at.is_finite() {
                continue;
            }
            let maimed = !s.spider.legs_off().is_empty();
            let gap = nearest(at, &spots);
            // (after someone, D-100: an idle spider going home or into the dark is not hunting)
            let trying = s.hunting && s.speed > 0.0 && gap > NEAR;
            let mut c = self.watch.spiders[i].unwrap_or(Clock::new(at, tick, 0));
            if !trying || (at - c.at).with_y(0.0).length() > MOVE {
                c = Clock::new(at, tick, 0);
            }
            if tick >= c.since + still {
                dies.push((Who::Spider(i), maimed, at, gap, 0));
                c = Clock::new(at, tick, 0);
            }
            self.watch.spiders[i] = Some(c);
        }
        for (who, maimed, at, gap, kind) in dies {
            if self.watch.said.len() >= SAID {
                self.watch.said.remove(0);
            }
            self.watch.said.push(Verdict {
                tick,
                who,
                maimed,
                at,
                gap,
                kind,
            });
            if self.watch.dry {
                continue;
            }
            match who {
                Who::Zombie(pelvis) => {
                    let Some(z) = self
                        .zombies
                        .iter()
                        .position(|z| z.body.parts[h::PELVIS] == pelvis)
                    else {
                        continue;
                    };
                    if let Ok(mut r) = self.world.ragdoll_mut(self.zombies[z].body.id) {
                        r.stop_motors();
                    }
                    let was = self.zombie_alive(z);
                    self.zombies[z].brain = None;
                    self.tally_zombie(z, was, "zombies_stuck", None);
                    println!(
                        "play: a zombie died stuck{} at ({:.1}, {:.1})",
                        if maimed { ", short of a leg," } else { "" },
                        at.x,
                        at.z
                    );
                }
                Who::Spider(i) => {
                    println!(
                        "play: a spider died stuck{} at ({:.1}, {:.1})",
                        if maimed { ", short of legs," } else { "" },
                        at.x,
                        at.z
                    );
                    self.spider_dies(i, Vec3::ZERO, 0.0, Value::Null);
                }
            }
        }
        #[cfg(test)]
        tests::cost(t0.elapsed().as_secs_f64() * 1e6);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::spider::tests::{AT, far_game, hunt_set};
    use std::cell::Cell;

    thread_local! {
        /// `stuck`'s time on this thread: the most in one tick, all of it, the ticks (µs).
        static COST: Cell<(f64, f64, u32)> = const { Cell::new((0.0, 0.0, 0)) };
    }

    pub(crate) fn cost(us: f64) {
        COST.with(|c| {
            let (most, all, n) = c.get();
            c.set((most.max(us), all + us, n + 1));
        });
    }

    /// The most and the mean `stuck` took a tick since last asked (µs), and starts again.
    pub(crate) fn cost_taken() -> (f64, f64) {
        COST.with(|c| {
            let (most, all, n) = c.replace((0.0, 0.0, 0));
            (most, all / n.max(1) as f64)
        })
    }

    /// Player 0 stood at `at`, on what is under it.
    fn put(g: &mut Game, at: Vec3) {
        let floor = g.floor_at(at.x, at.z, at.y + 1.0);
        if let Some(cid) = g.players[0].character {
            let _ = g
                .world
                .character_mut(cid)
                .unwrap()
                .set_position(v3(at.with_y(floor + 0.05)));
        }
    }

    /// Player 0's feet, if they stand.
    fn feet(g: &Game) -> Option<Vec3> {
        g.players[0]
            .character
            .and_then(|c| g.world.character(c).ok())
            .map(|c| Vec3::from(c.position()))
    }

    /// How one went: when it died (s from the start) and whether it was short of a leg then,
    /// how many it bit, how far its middle went from where it began and at most from there.
    #[derive(Debug, Default)]
    struct Fate {
        died: Option<f32>,
        maimed: Option<bool>,
        bites: u32,
        first_bite: Option<f32>,
        went: f32,
        farthest: f32,
    }

    /// The spider of D-38's hunt (20 m from a player standing in the town) without `off` (at
    /// the hip), `secs` s.
    fn spider_fate(off: &[usize], secs: f32) -> Fate {
        let off: Vec<(usize, usize)> = off.iter().map(|&l| (l, 0)).collect();
        let (mut g, _) = hunt_set(&off, lab::spider::StandIn::Walk);
        let start = g.spiders[0].spider.torso_state(&g.world).0;
        let mut f = Fate::default();
        for t in 1..=(secs / DT) as u64 {
            g.step();
            let s = &g.spiders[0];
            if f.died.is_none() && s.dead.is_some() {
                f.died = Some(t as f32 * DT);
                f.maimed = g
                    .watch
                    .said
                    .iter()
                    .rev()
                    .find(|v| v.who == Who::Spider(0))
                    .map(|v| v.maimed);
            }
            if f.died.is_none() {
                let at = s.spider.torso_state(&g.world).0;
                f.went = (at - start).with_y(0.0).length();
                f.farthest = f.farthest.max(f.went);
            }
            f.bites = s.bitten;
            if f.first_bite.is_none() && s.bitten > 0 {
                f.first_bite = Some(t as f32 * DT);
            }
        }
        f
    }

    /// A zombie 8 m from a player on the far floor (both on the ground, facing each other),
    /// set up by `set` once it has settled (1 s), `secs` s from then; the player standing at
    /// `you` (`AT`, or elsewhere), put back there each time they are bitten and up again.
    fn zombie_fate(you: Vec3, set: impl FnOnce(&mut Game, usize), secs: f32) -> Fate {
        zombie_fate_from(you, AT + Vec3::Z * 8.0, set, secs)
    }

    /// As `zombie_fate`, the zombie starting at `from`. It is followed by its pelvis, not by
    /// its place in the list: one of the town's zombies dying and going to remains moves those
    /// after it up.
    fn zombie_fate_from(
        you: Vec3,
        from: Vec3,
        set: impl FnOnce(&mut Game, usize),
        secs: f32,
    ) -> Fate {
        let mut g = far_game();
        put(&mut g, you);
        // (the zombie after the player as D-61 had it, seen or not: since D-179 one behind a wall
        // does not know they are there; the rule is what these scenes measure)
        g.smart_tune.telepathy = true;
        // (on the walk these zombies walked when D-61 measured them: the town's deal before it,
        // which D-87 changed, gave them `walk-104_02-r100-kerb`; walled off on its 16_15 walk one
        // wandered 3 m or more along the wall every 30 s of 70)
        if let Some(w) = g.kits[0]
            .walks
            .iter()
            .position(|w| w.0 == "walk-104_02-r100-kerb")
        {
            g.kits[0].next_walk = w;
        }
        g.spawn_zombie(from, std::f32::consts::PI)
            .expect("a zombie");
        let first = g.zombies.last().expect("a zombie").body.parts[h::PELVIS];
        let find = |g: &Game, pelvis: BodyId| {
            g.zombies
                .iter()
                .position(|q| q.body.parts[h::PELVIS] == pelvis)
        };
        for _ in 0..60 {
            g.step();
        }
        let z = find(&g, first).expect("the zombie");
        set(&mut g, z);
        // (and by its pelvis as `set` left it: a part cut off builds its body again)
        let pelvis = g.zombies[z].body.parts[h::PELVIS];
        let index = |g: &Game| find(g, pelvis);
        let at = |g: &Game| pose(&g.world, pelvis).map_or(Vec3::ZERO, |p| p.0);
        let start = at(&g);
        let bites0 = g
            .events
            .iter()
            .filter(|e| e["k"] == "bite" || e["k"] == "turning")
            .count();
        let mut f = Fate::default();
        for t in 1..=(secs / DT) as u64 {
            g.step();
            if f.died.is_some() {
                // (dead, it is remains and goes from the list `DEAD_LIES` on)
                break;
            }
            let Some(z) = index(&g) else {
                break;
            };
            if g.zombies[z].brain.is_none() {
                f.died = Some(t as f32 * DT);
                f.maimed = g
                    .watch
                    .said
                    .iter()
                    .rev()
                    .find(|v| v.who == Who::Zombie(pelvis))
                    .map(|v| v.maimed);
            }
            if f.died.is_none() {
                f.went = (at(&g) - start).with_y(0.0).length();
                f.farthest = f.farthest.max(f.went);
            }
            // (bitten, the player is put back where they stood once up again)
            if g.players[0].character.is_some() && feet(&g).is_some_and(|p| p.distance(you) > 1.0) {
                put(&mut g, you);
            }
        }
        f.bites = (g
            .events
            .iter()
            .filter(|e| e["k"] == "bite" || e["k"] == "turning")
            .count()
            - bites0) as u32;
        f
    }

    #[test]
    fn a_spider_that_cannot_walk_dies_and_one_that_can_lives() {
        // "zombies or spiders who are stuck, or missing over half of their legs, haven't moved
        // in 10s, die", the window 30 s, and "idle spiders can just stay idle" (D-61). In
        // D-38's hunt: three off its left side (it creeps, D-57), all four of its left, the
        // front four and five off it dies; every other leg off (L1 L3 R2 R4), which walks, it
        // bites, and lives on with nobody left to hunt
        for (off, dies) in [
            (vec![0, 1, 4, 5], Some(true)),
            (vec![0, 1, 2, 4, 5], Some(true)),
            (vec![0, 2, 5, 7], Some(false)),
            (vec![0, 1, 2], Some(true)),
            (vec![0, 1, 2, 3], Some(true)),
        ] {
            let f = spider_fate(&off, 75.0);
            eprintln!(
                "STUCK spider without {off:?}: died at {:?} s; bit {} (first at {:?} s); its \
                 body went {:.1} m (at most {:.1}) while alive",
                f.died, f.bites, f.first_bite, f.went, f.farthest
            );
            match dies {
                Some(true) => assert!(f.died.is_some(), "{off:?} off it lives on"),
                Some(false) => assert!(
                    f.first_bite.is_some() && f.died.is_none(),
                    "{off:?} off it died"
                ),
                None => {}
            }
        }
    }

    /// Where the walled-off zombie starts, across from the player at `AT` (m to the side, behind
    /// the wall 20 m across that stands 4 m from them).
    const WALLED_FROM: [f32; 5] = [-4.0, -2.0, 0.0, 2.0, 4.0];
    /// How long each walled-off zombie is watched (s): four times the rule's 30 s, so one that
    /// wanders its 3 m along the wall once or twice and starts its clock again still meets it.
    const WALLED_FOR: f32 = 120.0;

    #[test]
    fn a_zombie_walled_off_or_short_of_legs_dies() {
        // a zombie behind a wall 20 m across from the player it is after; with no legs; with
        // one leg; lying under a car dropped on it. Walled off, one walks into the wall, falls,
        // gets up and wanders along it (D-61: 1 to 2 m every few seconds, within about 3 m of
        // where it met it), so whether its 3 m in 30 s holds in one run swings with everything
        // else in the world, down to how many bodies there are: one run at one place died at
        // 45.5 s with no bus in the town and lived 70 s with one, 1 km off. So it is watched from
        // five places along the wall, each four times the rule's window, and most must die of
        // the rule, none biting through the wall.
        let wall = |g: &mut Game, _z: usize| {
            g.world
                .create_body(
                    &Shape::new_box(oxijolt::Vec3::new(10.0, 1.5, 0.25)).unwrap(),
                    &BodySettings::new_static().position(v3(AT + Vec3::new(0.0, 1.5, 4.0))),
                )
                .unwrap();
        };
        let walled: Vec<Fate> = WALLED_FROM
            .iter()
            .map(|&dx| zombie_fate_from(AT, AT + Vec3::new(dx, 0.0, 8.0), wall, WALLED_FOR))
            .collect();
        for (dx, f) in WALLED_FROM.iter().zip(&walled) {
            eprintln!(
                "STUCK zombie behind a wall, {dx:+.0} m along it: died at {:?} s ({:?}); bit {}; \
                 its pelvis went {:.1} m (at most {:.1}) while alive",
                f.died, f.maimed, f.bites, f.went, f.farthest
            );
        }
        let walled_died = walled.iter().filter(|f| f.maimed == Some(false)).count();
        eprintln!(
            "STUCK walled off: {walled_died} of {} died of the rule in {WALLED_FOR} s",
            walled.len()
        );
        // (its legs lie by it: nobody puts a limb back on here, or the one-legged one picked up
        // its own leg and walked on whole, D-206)
        let legless = zombie_fate(
            AT,
            |g, z| {
                g.reattach.off = true;
                g.cut_zombie(z, h::THIGH_L).unwrap();
                g.cut_zombie(z, h::THIGH_R).unwrap();
            },
            70.0,
        );
        let one_leg = zombie_fate(
            AT,
            |g, z| {
                g.reattach.off = true;
                g.cut_zombie(z, h::THIGH_L).unwrap();
            },
            70.0,
        );
        let pinned = zombie_fate(
            AT,
            |g, z| {
                // knocked flat, then a sedan dropped on its middle from half a metre
                if let Ok(mut r) = g.world.ragdoll_mut(g.zombies[z].body.id) {
                    r.stop_motors();
                }
                if let Some(b) = g.zombies[z].brain.as_mut() {
                    b.down();
                }
                for _ in 0..90 {
                    g.step();
                }
                let p = pose(&g.world, g.zombies[z].body.parts[h::PELVIS])
                    .unwrap()
                    .0;
                let slot = g.vehs.iter().position(|v| v.model == "sedan").unwrap();
                let group = g.vehs[slot].group;
                let mut file =
                    vehicle::load(&repo_root().join(vehicle::model_path("sedan"))).unwrap();
                tune(&mut file);
                g.despawn_vehicle(slot);
                g.spawn_vehicle("sedan", file, group, p.with_y(0.5), 1.2, false, None)
                    .unwrap();
            },
            70.0,
        );
        for (name, f) in [
            ("with no legs", &legless),
            ("with one leg", &one_leg),
            ("under a sedan", &pinned),
        ] {
            eprintln!(
                "STUCK zombie {name}: died at {:?} s ({:?}); bit {}; its pelvis went {:.1} m (at \
                 most {:.1}) while alive",
                f.died, f.maimed, f.bites, f.went, f.farthest
            );
        }
        // (most of them, and none through the wall: a learned walker's path along a wall is
        // chaos, D-61)
        assert!(
            walled_died * 5 >= walled.len() * 3,
            "walled off, {walled_died} of {} died",
            walled.len()
        );
        assert!(walled.iter().all(|f| f.bites == 0), "bit through the wall");
        assert_eq!(legless.maimed, Some(true), "legless it lives");
        assert!(pinned.died.is_some(), "pinned it lives");
        assert!(one_leg.died.is_some() || one_leg.bites > 0);
    }

    #[test]
    fn a_zombie_at_you_idle_or_getting_up_lives() {
        // not stuck: one that walks up and bites, again and again (the player put back each
        // time); one with nobody within its reach, and one without its legs so (idle, it may
        // stay idle); one shoved over that gets up and comes on
        let at_you = zombie_fate(AT, |_, _| {}, 70.0);
        let idle = zombie_fate(AT - Vec3::Z * 150.0, |_, _| {}, 70.0);
        let idle_legless = zombie_fate(
            AT - Vec3::Z * 150.0,
            |g, z| {
                g.cut_zombie(z, h::THIGH_L).unwrap();
                g.cut_zombie(z, h::THIGH_R).unwrap();
            },
            70.0,
        );
        let shoved = zombie_fate(
            AT,
            |g, z| {
                let chest = g.zombies[z].body.parts[h::CHEST];
                if let Ok(mut b) = g.world.body_mut(chest) {
                    b.add_impulse((Vec3::Z * 200.0).into()).unwrap();
                }
            },
            70.0,
        );
        for (name, f) in [
            ("at you", &at_you),
            ("idle", &idle),
            ("idle, legless", &idle_legless),
            ("shoved over", &shoved),
        ] {
            eprintln!(
                "LIVES zombie {name}: died at {:?} s; bit {}; its pelvis went {:.1} m (at most \
                 {:.1})",
                f.died, f.bites, f.went, f.farthest
            );
            assert!(f.died.is_none(), "the zombie {name} died");
        }
        assert!(at_you.bites > 0 && shoved.bites > 0 && idle.bites == 0 && idle_legless.bites == 0);
    }

    /// A zombie behind a wall, second by second (`cargo test --release -p play walled_trace --
    /// --ignored --nocapture`; `STUCK_WALL` the wall's half width, m, 10 unless set).
    #[test]
    #[ignore]
    fn walled_trace() {
        let half: f32 = std::env::var("STUCK_WALL")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(10.0);
        let mut g = far_game();
        put(&mut g, AT);
        g.spawn_zombie(AT + Vec3::Z * 8.0, std::f32::consts::PI)
            .expect("a zombie");
        let z = g.zombies.len() - 1;
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(half, 1.5, 0.25)).unwrap(),
                &BodySettings::new_static().position(v3(AT + Vec3::new(0.0, 1.5, 4.0))),
            )
            .unwrap();
        for t in 0..(90.0 / DT) as u64 {
            g.step();
            if t % 60 == 0 {
                let Some(br) = g.zombies[z].brain.as_ref() else {
                    eprintln!("WALL {:.0} s: dead", t as f32 * DT);
                    break;
                };
                let st = State::read(&g.world, &g.zombies[z].body);
                let p = st.pos[h::PELVIS];
                eprintln!(
                    "WALL {:.0} s: pelvis ({:.2}, {:.2}, {:.2}), {:?} {:?}, falls {}, ups {}",
                    t as f32 * DT,
                    p.x - AT.x,
                    p.y,
                    p.z - AT.z,
                    br.want,
                    br.now,
                    br.falls,
                    br.ups
                );
            }
        }
    }

    /// What is about a point in the town (`cargo test --release -p play probe_town -- --ignored
    /// --nocapture`; `STUCK_AT` x,z): the ground in a ring 1 and 2 m out, and things within 4 m.
    #[test]
    #[ignore]
    fn probe_town() {
        let at: Vec<f32> = std::env::var("STUCK_AT")
            .unwrap_or("-28.3,-24.6".into())
            .split(',')
            .filter_map(|x| x.trim().parse().ok())
            .collect();
        let g = Game::new(1987, &repo_root()).expect("a game");
        let p = Vec3::new(at[0], 0.0, at[1]);
        for r in [1.0f32, 2.0] {
            let ring: Vec<String> = (0..8)
                .map(|i| {
                    let a = i as f32 * std::f32::consts::TAU / 8.0;
                    format!(
                        "{:.2}",
                        g.floor_at(p.x + r * a.sin(), p.z + r * a.cos(), 20.0)
                    )
                })
                .collect();
            eprintln!("PROBE ground {r} m out (from +z round toward +x): {ring:?}");
        }
        for v in &g.vehs {
            if let Some((q, _)) = pose(&g.world, v.built.chassis) {
                if (q - p).with_y(0.0).length() < 6.0 {
                    eprintln!("PROBE a {} at ({:.1}, {:.1})", v.model, q.x, q.z);
                }
            }
        }
        for (w, _) in &g.city.wrecks {
            if (*w - p).with_y(0.0).length() < 6.0 {
                eprintln!("PROBE a wreck at ({:.1}, {:.1})", w.x, w.z);
            }
        }
        for o in g.objs.iter().filter(|o| o.alive) {
            if let Some((q, _)) = o.body.and_then(|b| pose(&g.world, b)) {
                if (q - p).with_y(0.0).length() < 4.0 {
                    eprintln!(
                        "PROBE a {} thing at ({:.1}, {:.1}, {:.1})",
                        o.mat, q.x, q.y, q.z
                    );
                }
            }
        }
    }

    /// Where the player is for a run in the town.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Stand {
        /// Where you start, standing.
        Still,
        /// Walking round in a circle about where you start.
        Moving,
        /// On the flat roof nearest the start that nothing can climb to.
        Roof,
        /// Inside the shop nearest the start.
        Shop,
    }

    /// The flat roof nearest `from` (3 to 12 m up, flat 1.5 m about), on a grid of 2 m.
    fn roof_near(g: &Game, from: Vec3) -> Vec3 {
        let mut best: Option<(f32, Vec3)> = None;
        for i in -35..=35 {
            for j in -35..=35 {
                let (x, z) = (from.x + i as f32 * 2.0, from.z + j as f32 * 2.0);
                let h = g.floor_at(x, z, 40.0);
                if !(3.0..12.0).contains(&h) {
                    continue;
                }
                let flat = [(1.5, 0.0), (-1.5, 0.0), (0.0, 1.5), (0.0, -1.5)]
                    .iter()
                    .all(|(dx, dz)| (g.floor_at(x + dx, z + dz, 40.0) - h).abs() < 0.05);
                let d = (Vec3::new(x, 0.0, z) - from.with_y(0.0)).length();
                if flat && best.is_none_or(|b| d < b.0) {
                    best = Some((d, Vec3::new(x, h, z)));
                }
            }
        }
        best.expect("a roof").1
    }

    /// The middle of the shop floor nearest `from` (D-37's insides).
    fn shop_near(g: &Game, from: Vec3) -> Vec3 {
        g.city
            .parts
            .iter()
            .filter_map(|p| match p {
                city::Part::Quad { p0, u, v, s, .. } if s == "tile" || s == "shopfloor" => {
                    Some(Vec3::from(*p0) + (Vec3::from(*u) + Vec3::from(*v)) * 0.5)
                }
                _ => None,
            })
            .min_by(|a, b| a.distance(from).total_cmp(&b.distance(from)))
            .expect("a shop")
    }

    /// Open ground about 20 m from `from` (20 to 32 m out): level with the street, flat 1.5 m
    /// about, nothing within 3 m.
    fn ground_near(g: &Game, from: Vec3) -> Vec3 {
        for r in [20.0f32, 24.0, 28.0, 32.0] {
            for i in 0..32 {
                let a = i as f32 * std::f32::consts::TAU / 32.0;
                let p = from.with_y(0.0) + Vec3::new(a.sin(), 0.0, a.cos()) * r;
                let h = g.floor_at(p.x, p.z, 20.0);
                let flat = [(1.5, 0.0), (-1.5, 0.0), (0.0, 1.5), (0.0, -1.5)]
                    .iter()
                    .all(|(dx, dz)| (g.floor_at(p.x + dx, p.z + dz, 20.0) - h).abs() < 0.05);
                let clear = g.objs.iter().all(|o| {
                    !o.alive
                        || o.body
                            .and_then(|b| pose(&g.world, b))
                            .is_none_or(|(q, _)| (q - p).with_y(0.0).length() > 3.0)
                });
                if h < 0.3 && flat && clear {
                    return p.with_y(h);
                }
            }
        }
        panic!("no open ground near {from}");
    }

    /// One run in the town (seed 1987, its horde and the zombies that climb out, the spider put
    /// 20 m from you), `secs` s, the rule as it is or `dry` (nobody dies; each that would have
    /// is watched 20 s on: "moved on" if it went 2 m or came within `NEAR` of someone, "stayed"
    /// if not).
    fn town(stand: Stand, dry: bool, secs: f32) {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, rx) = mpsc::channel();
        drop(rx);
        g.join(tx);
        let start = feet(&g).expect("the player stands");
        let spot = match stand {
            Stand::Still | Stand::Moving => start,
            Stand::Roof => roof_near(&g, start),
            Stand::Shop => shop_near(&g, start),
        };
        put(&mut g, spot);
        let lair = ground_near(&g, spot);
        let to = spot - lair;
        g.spawn_spider(lair, to.x.atan2(to.z)).expect("a spider");
        g.watch.dry = dry;
        let trace = std::env::var("STUCK_TRACE").is_ok();
        cost_taken();
        let mut open: Vec<(Verdict, u64, bool)> = Vec::new();
        let mut judged: Vec<(Verdict, &str)> = Vec::new();
        let mut seen = 0;
        let mut bites = 0;
        let mut yaw = 0.0f32;
        for _ in 0..(secs / DT) as u64 {
            if stand == Stand::Moving {
                yaw += 0.01;
                g.players[0].input.f = 1.0;
                g.players[0].input.yaw = yaw;
            }
            g.step();
            // (`STUCK_TRACE`: the spider and you each second)
            if trace && g.tick % 60 == 0 {
                let s = &g.spiders[0];
                let (p, r, v, _) = s.spider.torso_state(&g.world);
                let ahead = r * Vec3::Z;
                eprintln!(
                    "TRACE {:.0} s: spider ({:.1}, {:.2}, {:.1}) facing {:.0} deg, {:.2} m/s, told \
                     {:.2} of its top; you at {}; dead {}",
                    g.tick as f32 * DT,
                    p.x,
                    p.y,
                    p.z,
                    ahead.x.atan2(ahead.z).to_degrees(),
                    v.with_y(0.0).length(),
                    s.speed,
                    feet(&g).map_or("-".into(), |f| format!("({:.1}, {:.1})", f.x, f.z)),
                    s.dead.is_some()
                );
            }
            bites += g
                .events
                .iter()
                .filter(|e| e["k"] == "bite" || e["k"] == "turning")
                .count();
            g.events.clear();
            // (bitten and up again elsewhere: back where this run has them)
            if let Some(p) = feet(&g) {
                let off = match stand {
                    Stand::Moving => p.distance(start) > 15.0,
                    _ => p.distance(spot) > 1.5,
                };
                if off && g.players[0].mode == Mode::Walk {
                    put(&mut g, if stand == Stand::Moving { start } else { spot });
                }
            }
            let tick = g.tick;
            for v in g.watch.said.iter().skip(seen) {
                open.push((v.clone(), tick + (20.0 / DT) as u64, false));
            }
            seen = g.watch.said.len();
            let people = g.player_spots();
            for o in open.iter_mut() {
                let now = match o.0.who {
                    Who::Zombie(p) => g
                        .zombies
                        .iter()
                        .find(|z| z.brain.is_some() && z.body.parts[h::PELVIS] == p)
                        .and_then(|z| pose(&g.world, z.body.parts[h::PELVIS]))
                        .map(|q| q.0),
                    Who::Spider(i) => g
                        .spiders
                        .get(i)
                        .filter(|s| s.dead.is_none())
                        .map(|s| s.spider.torso_state(&g.world).0),
                };
                if let Some(at) = now {
                    let near = people.iter().any(|p| p.distance(at) < NEAR);
                    if (at - o.0.at).with_y(0.0).length() > 2.0 || near {
                        o.2 = true;
                    }
                }
            }
            open.retain(|o| {
                if tick >= o.1 {
                    judged.push((o.0.clone(), if o.2 { "moved on" } else { "stayed" }));
                    false
                } else {
                    true
                }
            });
        }
        for o in open {
            judged.push((
                o.0,
                if o.2 {
                    "moved on"
                } else {
                    "watched under 20 s"
                },
            ));
        }
        let (most, mean) = cost_taken();
        let spider_bites = g.spiders[0].bitten;
        let count = |maimed: bool, z: bool| {
            judged
                .iter()
                .filter(|j| j.0.maimed == maimed && matches!(j.0.who, Who::Zombie(_)) == z)
                .count()
        };
        eprintln!(
            "TOWN {stand:?} {} {secs} s: you at ({:.1}, {:.1}, {:.1}), the spider put {:.1} m off; \
             {} deaths (zombies whole {}, short of a leg {}; spiders whole {}, short of legs {}); \
             you bitten {bites} times ({spider_bites} by the spider); zombies at the end {}, alive \
             {}; stuck() a tick {most:.1} µs at most, {mean:.2} on average",
            if dry { "dry" } else { "live" },
            spot.x,
            spot.y,
            spot.z,
            (lair - spot).with_y(0.0).length(),
            judged.len(),
            count(false, true),
            count(true, true),
            count(false, false),
            count(true, false),
            g.zombies.len(),
            g.zombies.iter().filter(|z| z.brain.is_some()).count(),
        );
        for (v, j) in &judged {
            eprintln!(
                "  {:.1} s {:?} maimed {} kind {} at ({:.1}, {:.1}, {:.1}), {:.1} m from you: {j}",
                v.tick as f32 * DT,
                v.who,
                v.maimed,
                v.kind,
                v.at.x,
                v.at.y,
                v.at.z,
                v.gap
            );
        }
    }

    /// The rule in the town (`cargo test --release -p play stuck_town_table -- --ignored
    /// --nocapture`; `STUCK_WHERE` still, moving, roof, shop (all unless set), `STUCK_SECS`
    /// (180), `STUCK_DRY` 1 for dry only, 0 for live only, both unless set).
    #[test]
    #[ignore]
    fn stuck_town_table() {
        let wheres: Vec<Stand> = std::env::var("STUCK_WHERE")
            .unwrap_or("still,moving,roof,shop".into())
            .split(',')
            .filter_map(|w| match w.trim() {
                "still" => Some(Stand::Still),
                "moving" => Some(Stand::Moving),
                "roof" => Some(Stand::Roof),
                "shop" => Some(Stand::Shop),
                _ => None,
            })
            .collect();
        let secs: f32 = std::env::var("STUCK_SECS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(180.0);
        let dries: Vec<bool> = match std::env::var("STUCK_DRY").as_deref() {
            Ok("1") => vec![true],
            Ok("0") => vec![false],
            _ => vec![true, false],
        };
        for &w in &wheres {
            for &d in &dries {
                town(w, d, secs);
            }
        }
    }
}
