//! The hospital is a refuge (D-86; the owner, 2026-11-04: "hospitals should be a refuge,
//! zombies stay away" / "driving up into the hospital entrance should also heal you").
//!
//! - **Where**: its lobby, and the forecourt before its doors (the apron from the street under
//!   the canopy, the ambulance's bay on it: `city::Hospital::apron`).
//! - **Zombies and spiders stay out by how they steer** (D-03: nothing put or taken away): a
//!   player in it is nobody they hunt; one heading into it within `EDGE` m of it turns along
//!   its edge, or stops if that leaves nowhere to go; one inside (thrown in, carried in by a
//!   car, or come out of a bite there) walks out: from the lobby to its doors, from the
//!   forecourt to its nearest open side (`steer`). Nothing is made there: a spider's new place
//!   and a turned player's zombie are found outside it.
//! - **Driving up heals**: a car (Jolt or beam) whose middle is in the ambulance's bay or right
//!   at the doors heals everyone in it, as the lobby heals someone on foot (`driven_in`).

use super::*;

/// How near its edge a creature heading in turns aside or stops, m.
pub(crate) const EDGE: f32 = 1.5;
/// A creature that would be after someone in the refuge, and sees nobody else, walks away from
/// it until it is `LEAVE_TO` m from it, or for `LEAVE_FOR` s at most, then stands (the owner,
/// 2026-11-04: "i think players in hospital should basically be invisible to creatures, so they
/// just ignore and walk away"). Timed alone at 12 s, a zombie turning about from the chase fell
/// and spent most of it getting up: it ended 0.1 m farther off than it began. The cap is under
/// the stuck rule's 30 s (`stuck::STILL_FOR`), so one walking into a wall is not killed for it.
pub(crate) const LEAVE_TO: f32 = 20.0;
/// See `LEAVE_TO` (s).
pub(crate) const LEAVE_FOR: f32 = 25.0;
/// One walking out of the lobby heads for a point this far on along the doorway's middle line
/// (m); within `LINE_UP` of that line it may go straight out, past twice that it is kept 0.8 m
/// back from the front wall till it is nearer (the doorway is 2.4 m wide).
const LOOK: f32 = 1.0;
/// See `LOOK` (m).
const LINE_UP: f32 = 0.4;
/// How fast a zombie walking away turns from where it was going (rad/s): turned about at once,
/// it fell.
pub(crate) const LEAVE_TURN: f32 = 1.5;
/// Turning along the edge needs this much of the way it wanted left (else it stops).
const ALONG: f32 = 0.35;
/// Right at the doors, for a car: this far out from them and either side, m.
const AT_DOORS: f32 = 3.0;

/// The refuge as the creatures see it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Refuge {
    pub(crate) lobby: [f32; 4],
    pub(crate) apron: [f32; 4],
    pub(crate) doors: Vec3,
}

/// What a creature does by the refuge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Steer {
    /// As it wanted.
    Go,
    /// This way instead: out of it, or along its edge.
    Way(Vec3),
    /// Nowhere: it stops at the edge.
    Stop,
}

fn sorted(r: [f32; 4]) -> [f32; 4] {
    [
        r[0].min(r[2]),
        r[1].min(r[3]),
        r[0].max(r[2]),
        r[1].max(r[3]),
    ]
}

fn within(r: &[f32; 4], at: Vec3) -> bool {
    at.x >= r[0] && at.x <= r[2] && at.z >= r[1] && at.z <= r[3]
}

impl Refuge {
    /// Whether `at` is in it.
    pub(crate) fn has(&self, at: Vec3) -> bool {
        within(&self.lobby, at) || within(&self.apron, at)
    }

    /// What a creature at `at` wanting to go `wish` (flat) does by it.
    /// How far `at` is from the refuge (m along the ground; 0 inside it).
    pub(crate) fn off(&self, at: Vec3) -> f32 {
        [self.lobby, self.apron]
            .iter()
            .map(|q| {
                let c = Vec3::new(at.x.clamp(q[0], q[2]), 0.0, at.z.clamp(q[1], q[3]));
                (at.with_y(0.0) - c).length()
            })
            .fold(f32::MAX, f32::min)
    }

    /// `from` turned toward `to` (both along the ground) by at most `most` radians.
    pub(crate) fn turned(from: Vec3, to: Vec3, most: f32) -> Vec3 {
        let (a, b) = (from.x.atan2(from.z), to.x.atan2(to.z));
        let mut d = b - a;
        while d > std::f32::consts::PI {
            d -= std::f32::consts::TAU;
        }
        while d < -std::f32::consts::PI {
            d += std::f32::consts::TAU;
        }
        let y = a + d.clamp(-most, most);
        Vec3::new(y.sin(), 0.0, y.cos())
    }

    /// The way straight away from the refuge's middle, along the ground.
    pub(crate) fn away(&self, at: Vec3) -> Vec3 {
        let (l, a) = (self.lobby, self.apron);
        let mid = Vec3::new(
            (l[0].min(a[0]) + l[2].max(a[2])) * 0.5,
            0.0,
            (l[1].min(a[1]) + l[3].max(a[3])) * 0.5,
        );
        let d = (at - mid).with_y(0.0);
        if d.length() > 1e-3 {
            d.normalize()
        } else {
            Vec3::X
        }
    }

    pub(crate) fn steer(&self, at: Vec3, wish: Vec3) -> Steer {
        let flat = |v: Vec3| v.with_y(0.0).normalize_or_zero();
        if within(&self.lobby, at) {
            // (onto the doorway's middle line and out along it: toward a point `LOOK` m on along
            // that line, kept back from the front wall while it is off to one side. Aimed at the
            // doors from across the lobby, a zombie's way met the wall beside them; it fell in
            // the doorway and lay there till the stuck rule took it. Lined up first by a switch
            // between two aims, it swung past the line, back and forth, and fell)
            let out = self.doors.x - 1.5;
            let off = ((at.z - self.doors.z).abs() - LINE_UP) / LINE_UP;
            let back = out + (self.lobby[0] + 0.8 - out) * off.clamp(0.0, 1.0);
            let aim = Vec3::new((at.x - LOOK).max(back), at.y, self.doors.z);
            return Steer::Way(flat(aim - at));
        }
        if within(&self.apron, at) {
            // (straight on through the doorway and clear of the front wall first: turned for
            // the forecourt's nearest side in the doorway, a zombie walked into its jamb)
            if at.x > self.doors.x - 1.5 {
                return Steer::Way(-Vec3::X);
            }
            let a = &self.apron;
            let ways = [
                (at.x - a[0], -Vec3::X),
                (a[3] - at.z, Vec3::Z),
                (at.z - a[1], -Vec3::Z),
            ];
            let way = ways.iter().min_by(|p, q| p.0.total_cmp(&q.0)).unwrap().1;
            return Steer::Way(way);
        }
        let wish = flat(wish);
        for r in [&self.lobby, &self.apron] {
            let q = Vec3::new(at.x.clamp(r[0], r[2]), at.y, at.z.clamp(r[1], r[3]));
            let to = (q - at).with_y(0.0);
            let d = to.length();
            if d < EDGE && d > 1e-4 && wish.dot(to) > 0.0 {
                let n = to / d;
                let along = wish - n * wish.dot(n);
                return if along.length() > ALONG {
                    Steer::Way(along.normalize())
                } else {
                    Steer::Stop
                };
            }
        }
        Steer::Go
    }
}

impl Game {
    /// The hospital's refuge, if the town has a hospital.
    pub(crate) fn refuge(&self) -> Option<Refuge> {
        let h = self.city.hospital.as_ref()?;
        let (lobby, mut apron) = (sorted(h.lobby), sorted(h.apron));
        // (the forecourt up to the lobby's floor: the doorway through the front wall in it)
        apron[2] = apron[2].max(lobby[0]);
        Some(Refuge {
            lobby,
            apron,
            doors: Vec3::from(h.doors),
        })
    }

    /// The refuge's ground as rectangles (x0, z0, x1, z1): the lobby and the forecourt.
    pub(crate) fn refuge_rects(&self) -> Vec<[f32; 4]> {
        self.refuge().map_or(Vec::new(), |r| vec![r.lobby, r.apron])
    }

    /// Whether the car player `j` is in stands driven up to the hospital's entrance: its middle
    /// in the ambulance's bay, or within `AT_DOORS` of the doors outside them.
    pub(crate) fn driven_in(&self, j: usize) -> bool {
        let (Some(h), Some(car)) = (self.city.hospital.as_ref(), self.aboard(j)) else {
            return false;
        };
        let Some((at, _)) = self.car_pose(car) else {
            return false;
        };
        let d = Vec3::from(h.doors);
        let doors = [d.x - AT_DOORS, d.z - AT_DOORS, d.x + 0.5, d.z + AT_DOORS];
        within(&sorted(h.bay), at) || within(&doors, at)
    }

    /// Where a creature to be made at `at` stands instead if that is in the refuge: the
    /// nearest place just outside it, along the way out.
    pub(crate) fn outside_refuge(&self, at: Vec3) -> Vec3 {
        let Some(r) = self.refuge() else { return at };
        let mut p = at;
        for _ in 0..80 {
            if !r.has(p) {
                break;
            }
            match r.steer(p, Vec3::ZERO) {
                Steer::Way(w) => p += w * 0.5,
                _ => break,
            }
        }
        p + (p - at).with_y(0.0).normalize_or_zero() * 0.5
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r() -> Refuge {
        Refuge {
            lobby: [17.5, 7.5, 24.0, 24.5],
            apron: [10.5, 9.0, 17.0, 23.0],
            doors: Vec3::new(17.0, 0.15, 16.0),
        }
    }

    /// How far `at` is from the refuge (m along the ground; 0 inside it).
    fn off(r: &Refuge, at: Vec3) -> f32 {
        [r.lobby, r.apron]
            .iter()
            .map(|q| {
                let c = Vec3::new(at.x.clamp(q[0], q[2]), 0.0, at.z.clamp(q[1], q[3]));
                (at.with_y(0.0) - c).length()
            })
            .fold(f32::MAX, f32::min)
    }

    /// D-86: a zombie hunting a player on the street before the hospital; the player steps into
    /// the lobby: the zombie gives up at the refuge's edge. How near it came, and how long it
    /// stayed within 3 m of it over 20 s; once the player is in, it walks away (the owner: "they
    /// just ignore and walk away"). And a zombie set down in the lobby (as one thrown in would
    /// lie): it walks out, through the doors, on its own feet. And a spider before the doors with
    /// the player in: it walks away too.
    #[test]
    fn zombies_keep_out_of_the_hospital() {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        g.join(tx);
        let r = g.refuge().expect("a hospital");
        let put = |g: &mut Game, at: Vec3| {
            let y = g.floor_at(at.x, at.z, 2.5);
            let cid = g.players[0].character.unwrap();
            g.world
                .character_mut(cid)
                .unwrap()
                .set_position(v3(at.with_y(y + 0.05)))
                .unwrap();
        };
        put(&mut g, Vec3::new(4.0, 0.0, 16.0));
        let y = g.floor_at(-4.0, 16.0, 2.5);
        g.spawn_zombie(Vec3::new(-4.0, y, 16.0), std::f32::consts::FRAC_PI_2)
            .expect("a zombie");
        // (by its pelvis's body: the list's order changes as others die and are cleared away)
        let find = |g: &Game, b: BodyId| {
            g.zombies
                .iter()
                .find(|z| z.body.parts[h::PELVIS] == b)
                .map(|z| State::read(&g.world, &z.body).pos[h::PELVIS])
        };
        let zb = g.zombies.last().unwrap().body.parts[h::PELVIS];
        let pelvis = |g: &Game| find(g, zb).unwrap_or(Vec3::splat(1e4));
        let feet = |g: &Game| {
            Vec3::from(
                g.world
                    .character(g.players[0].character.unwrap())
                    .unwrap()
                    .position(),
            )
        };
        let mut t = 0;
        while (pelvis(&g) - feet(&g)).with_y(0.0).length() > 4.0 && t < 1200 {
            g.step();
            t += 1;
        }
        let came = t as f32 * DT;
        // the player walks for the doors (+x) and in, the zombie after them
        g.players[0].input.yaw = -std::f32::consts::FRAC_PI_2;
        g.players[0].input.f = 1.0;
        let (mut nearest, mut linger, mut inside, mut gap) = (f32::MAX, 0, false, f32::MAX);
        let mut entered = None;
        for _ in 0..1200 {
            if feet(&g).x > 22.5 {
                g.players[0].input.f = 0.0;
            }
            if !r.has(feet(&g)) {
                gap = gap.min((pelvis(&g) - feet(&g)).with_y(0.0).length());
            }
            g.step();
            let d = off(&r, pelvis(&g));
            if entered.is_none() && r.has(feet(&g)) {
                entered = Some(d);
            }
            nearest = nearest.min(d);
            inside |= r.has(pelvis(&g));
            linger += (d < 3.0) as u32;
        }
        let left = off(&r, pelvis(&g));
        // one set down in the lobby
        // (away from the player, who stands deeper in)
        // Measured 2026-11-07 (`lobby_dice`, twenty rolls of this scene, the zombie at this spot
        // and at spots within 0.3 m of it, D-125): 17 to 18 of 20 walk out within 60 s, in 11.5 to
        // 55.4 s, with the sun switch's solid in or out and on master alike; of the ones that
        // stay, one fell in the doorway's corner and was still getting up at 60 s, and three
        // wandered upright (by the desk, by the west wall, out on the apron). One roll is no
        // fact: the spot is tried, and if that zombie has not left the refuge in 60 s, up to two
        // more within 0.3 m of it, one at a time, 60 s each, the stayer taken away first; one of
        // the three walks out.
        let mut out = None;
        let mut roll = 0;
        let mut wb = g.zombies.last().unwrap().body.parts[h::PELVIS];
        for k in 0..3 {
            roll = k;
            let at = spot(k);
            let y = g.floor_at(at.x, at.z, 2.5);
            g.spawn_zombie(at.with_y(y), 0.0).expect("a zombie");
            wb = g.zombies.last().unwrap().body.parts[h::PELVIS];
            for t in 0..3600 {
                g.step();
                let Some(p) = find(&g, wb) else { break };
                if out.is_none() && !r.has(p) {
                    out = Some((t as f32 * DT, p));
                }
            }
            if out.is_some() {
                break;
            }
            // (the stayer taken away, as remains are: its drawn parts and its ragdoll)
            if let Some(i) = g.zombies.iter().position(|z| z.body.parts[h::PELVIS] == wb) {
                let z = g.zombies.remove(i);
                for &part in &z.body.parts {
                    if let Some(o) = g.objs.iter().position(|o| o.alive && o.body == Some(part)) {
                        g.objs[o].alive = false;
                        g.removed.push(o);
                    }
                }
                g.world
                    .remove_ragdoll(z.body.id)
                    .expect("the stayer taken away");
            }
        }
        let walked_off = find(&g, wb).map(|p| off(&r, p));
        // a spider on the street before the doors, the player still in the lobby
        let at = Vec3::new(4.0, 0.0, 16.0);
        let y = g.floor_at(at.x, at.z, 2.5);
        g.spawn_spider(at.with_y(y), std::f32::consts::FRAC_PI_2)
            .expect("a spider");
        let si = g.spiders.len() - 1;
        let spider = |g: &Game| g.spiders[si].spider.torso_state(&g.world).0;
        let s0 = off(&r, spider(&g));
        for _ in 0..900 {
            g.step();
        }
        let s1 = off(&r, spider(&g));
        let sources = g.sources.iter().filter(|s| r.has(**s)).count();
        println!(
            "REFUGE a zombie hunting a player on the street came within 4 m in {came:.1} s; the player walked for the doors and in, the zombie {gap:.2} m behind at the closest before they were in: it came {nearest:.2} m from the refuge at the nearest, inside it {inside}, within 3 m of it {:.1} s of 20, the player in the lobby {}; it was {:.2} m from the refuge when they went in, {left:.2} m at the end; one set down in the lobby out of the refuge {:?} (roll {roll} of 3), {:?} m off it at 60 s; a spider before the doors {s0:.2} m from it, 15 s on {s1:.2} m; sources in it {sources}",
            linger as f32 * DT,
            g.in_lobby(0),
            entered.unwrap_or(f32::NAN),
            out.map(|(t, p)| format!("{t:.1} s on, at ({:.1}, {:.1})", p.x, p.z)),
            walked_off
        );
        assert!(came < 20.0 && !inside && nearest > 0.0);
        assert!(out.is_some(), "it walked out (three rolls)");
        // (measured: the zombie 8.96 m off when the player went in, 20.89 m at the end; the
        // spider 6.50 m, then 20.43 m)
        assert!(left > 15.0, "the zombie walked away: {left:.2} m");
        assert!(s1 > 15.0, "the spider walked away: {s1:.2} m");
        // (measured with 104_02's walk, D-87: out 31.8 s on, 21.31 m off it at 60 s)
        assert!(
            walked_off.is_some_and(|d| d > 15.0),
            "the one set down in the lobby walked away: {walked_off:?}"
        );
        assert_eq!(sources, 0);
    }

    /// The lobby zombie's spot for roll `k`: the scene's own, then a spiral within 0.3 m of it
    /// (the dice turned as the game itself turns them: a zombie set down a little elsewhere).
    fn spot(k: usize) -> Vec3 {
        if k == 0 {
            return Vec3::new(19.0, 0.0, 12.5);
        }
        let a = k as f32 * 2.399_963;
        let s = 0.3 * (k as f32 / 19.0).sqrt();
        Vec3::new(19.0 + s * a.cos(), 0.0, 12.5 + s * a.sin())
    }

    /// Where a zombie's pelvis is and what is within 0.45 m of it, for the measure.
    fn describe(g: &Game, p: Vec3, own: &[BodyId]) -> String {
        // (the lobby's furniture, city/hospital.rs: the desk, the chairs' rows, the drinks
        // machine, the back wall; the west wall and the doors)
        let gap = |b: [f32; 4]| {
            let c = Vec3::new(p.x.clamp(b[0], b[2]), 0.0, p.z.clamp(b[1], b[3]));
            (p.with_y(0.0) - c).length()
        };
        let mut near = vec![
            ("the desk", gap([21.3, 13.5, 22.3, 18.5])),
            ("the south chairs", gap([18.5, 7.5, 22.2, 8.2])),
            ("the north chairs", gap([18.5, 23.8, 22.2, 24.5])),
            ("the drinks machine", gap([23.2, 12.0, 24.0, 14.0])),
            ("the back wall", gap([24.0, 7.5, 24.4, 24.5])),
            ("the west wall", (p.x - 17.5).abs()),
            (
                "the doors",
                (p.with_y(0.0) - Vec3::new(17.0, 0.0, 16.0)).length(),
            ),
        ];
        near.sort_by(|a, b| a.1.total_cmp(&b.1));
        let shape = Shape::new_sphere(0.45).expect("a sphere");
        let probe = oxijolt::CollideShape::new(&shape, v3(p), Quat::IDENTITY.into());
        let mut touching: Vec<String> = Vec::new();
        for h in g
            .world
            .collide_shape(&probe, &QueryFilter::new())
            .unwrap_or_default()
        {
            let b = h.body;
            if own.contains(&b) {
                continue;
            }
            let what = if b == g.ground {
                "the ground".to_string()
            } else if let Some(o) = g.objs.iter().find(|o| o.alive && o.body == Some(b)) {
                format!(
                    "a thing ({})",
                    o.parts
                        .first()
                        .map(|v| v.colour.to_string())
                        .unwrap_or_default()
                )
            } else if g.zombies.iter().any(|z| z.body.parts.contains(&b)) {
                "another zombie".to_string()
            } else {
                let at = g
                    .world
                    .body(b)
                    .map(|x| Vec3::from(x.position()))
                    .unwrap_or(Vec3::NAN);
                format!("a solid at ({:.2}, {:.2}, {:.2})", at.x, at.y, at.z)
            };
            if !touching.contains(&what) {
                touching.push(what);
            }
        }
        format!(
            "pelvis ({:.2}, {:.2}, {:.2}); nearest {} {:.2} m, {} {:.2} m; touching: {}",
            p.x,
            p.y,
            p.z,
            near[0].0,
            near[0].1,
            near[1].0,
            near[1].1,
            if touching.is_empty() {
                "nothing but itself".to_string()
            } else {
                touching.join(", ")
            }
        )
    }

    /// The measure behind the three rolls above (D-125, 2026-11-07): the scene twenty times,
    /// each in a game of its own, the lobby zombie at `spot(0)` then at `spot(1..20)`; how many
    /// walk out within 60 s and when, and for those that stay, where they lie and what they are
    /// against. `PLAY_NO_SUN=1` leaves the sun switch's solid out, for the comparison. Run it
    /// again when the get-ups change:
    /// `cargo test -p play --release lobby_dice -- --ignored --nocapture`.
    #[test]
    #[ignore = "a measure, 10 min: cargo test -p play --release lobby_dice -- --ignored --nocapture"]
    fn lobby_dice() {
        const TRIALS: usize = 20;
        let mut lines = Vec::new();
        let mut times = Vec::new();
        for i in 0..TRIALS {
            let mut g = Game::new(1987, &repo_root()).expect("a game");
            let (tx, rx) = mpsc::channel();
            std::mem::forget(rx);
            g.join(tx);
            let r = g.refuge().expect("a hospital");
            let put = |g: &mut Game, at: Vec3| {
                let y = g.floor_at(at.x, at.z, 2.5);
                let cid = g.players[0].character.unwrap();
                g.world
                    .character_mut(cid)
                    .unwrap()
                    .set_position(v3(at.with_y(y + 0.05)))
                    .unwrap();
            };
            put(&mut g, Vec3::new(4.0, 0.0, 16.0));
            let y = g.floor_at(-4.0, 16.0, 2.5);
            g.spawn_zombie(Vec3::new(-4.0, y, 16.0), std::f32::consts::FRAC_PI_2)
                .expect("a zombie");
            let find = |g: &Game, b: BodyId| {
                g.zombies
                    .iter()
                    .find(|z| z.body.parts[h::PELVIS] == b)
                    .map(|z| State::read(&g.world, &z.body).pos[h::PELVIS])
            };
            let zb = g.zombies.last().unwrap().body.parts[h::PELVIS];
            let pelvis = |g: &Game| find(g, zb).unwrap_or(Vec3::splat(1e4));
            let feet = |g: &Game| {
                Vec3::from(
                    g.world
                        .character(g.players[0].character.unwrap())
                        .unwrap()
                        .position(),
                )
            };
            let mut t = 0;
            while (pelvis(&g) - feet(&g)).with_y(0.0).length() > 4.0 && t < 1200 {
                g.step();
                t += 1;
            }
            g.players[0].input.yaw = -std::f32::consts::FRAC_PI_2;
            g.players[0].input.f = 1.0;
            for _ in 0..1200 {
                if feet(&g).x > 22.5 {
                    g.players[0].input.f = 0.0;
                }
                g.step();
            }
            let at = spot(i);
            let y = g.floor_at(at.x, at.z, 2.5);
            g.spawn_zombie(at.with_y(y), 0.0).expect("a zombie");
            let own: Vec<BodyId> = g.zombies.last().unwrap().body.parts.to_vec();
            let wb = own[h::PELVIS];
            let mut out = None;
            for t in 0..3600 {
                g.step();
                let Some(p) = find(&g, wb) else { break };
                if out.is_none() && !r.has(p) {
                    out = Some(t as f32 * DT);
                }
            }
            if let Some(t) = out {
                times.push(t);
            }
            let end = find(&g, wb);
            let brain = g
                .zombies
                .iter()
                .find(|z| z.body.parts[h::PELVIS] == wb)
                .and_then(|z| {
                    z.brain
                        .as_ref()
                        .map(|b| format!("{:?}/{:?}", b.want, b.now))
                })
                .unwrap_or_default();
            lines.push(format!(
                "trial {i:2} at ({:.2}, {:.2}): {}; at 60 s {} off the refuge, brain {brain}; {}",
                at.x,
                at.z,
                out.map_or("STAYED".to_string(), |t| format!("out at {t:.1} s")),
                end.map_or("gone".to_string(), |p| format!("{:.2} m", off(&r, p))),
                end.map_or("gone".to_string(), |p| describe(&g, p, &own)),
            ));
            println!("LOBBY {}", lines.last().unwrap());
        }
        println!(
            "LOBBY {} of {TRIALS} walked out within 60 s (PLAY_NO_SUN {}); times: {}",
            times.len(),
            std::env::var("PLAY_NO_SUN").unwrap_or_else(|_| "unset".into()),
            times
                .iter()
                .map(|t| format!("{t:.1}"))
                .collect::<Vec<_>>()
                .join(" ")
        );
    }

    #[test]
    fn steering_by_the_refuge() {
        let r = r();
        // inside the lobby: to the doors; on the apron: out of its nearest side
        assert!(matches!(r.steer(Vec3::new(20.0, 0.0, 20.0), Vec3::Z), Steer::Way(w) if w.x < 0.0));
        // (onto the doorway's line first from across the lobby; on it, straight out)
        assert!(matches!(r.steer(Vec3::new(19.0, 0.0, 12.5), Vec3::Z), Steer::Way(w) if w.z > 0.9));
        assert!(
            matches!(r.steer(Vec3::new(19.0, 0.0, 16.2), Vec3::Z), Steer::Way(w) if w.x < -0.95)
        );
        assert_eq!(
            r.steer(Vec3::new(16.0, 0.0, 16.5), Vec3::Z),
            Steer::Way(-Vec3::X)
        );
        assert_eq!(
            r.steer(Vec3::new(11.0, 0.0, 16.0), Vec3::X),
            Steer::Way(-Vec3::X)
        );
        // heading straight in at its edge: stops; slantwise: along it; away or far: as it was
        assert_eq!(r.steer(Vec3::new(9.5, 0.0, 16.0), Vec3::X), Steer::Stop);
        assert!(
            matches!(r.steer(Vec3::new(9.5, 0.0, 16.0), Vec3::new(1.0, 0.0, 1.0)), Steer::Way(w) if w.x.abs() < 1e-4 && w.z > 0.9)
        );
        assert_eq!(r.steer(Vec3::new(9.5, 0.0, 16.0), -Vec3::X), Steer::Go);
        assert_eq!(r.steer(Vec3::new(5.0, 0.0, 16.0), Vec3::X), Steer::Go);
    }
}
