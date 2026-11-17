//! The hospital in the game (D-80; `city/hospital.rs` builds it): the dead start again in its
//! lobby, facing its glass doors, nearest the doors first, never in another player or in what
//! has come to lie or stand there; the page turns them to the doors and the doors chime.
//!
//! The owner, 2026-11-03: "respawning dead players should exit a small hospital in downtown".

use super::*;

/// Another player standing nearer than this (m, along the ground) takes a place from a fresh
/// body: two bodies' radii and a hand's width.
const ROOM: f32 = 2.0 * RADIUS + 0.1;
/// Its solids a static body: three bodies for its hundred. Before D-80's merge two play tests
/// turned on how many bodies are made after the town: the spider corpse's fixed 0.4 m (now
/// lower than a standing spider, as it means) and a barrel's blast on the old plow's street run
/// (now eleven speeds, D-69).
const SOLIDS_A_BODY: usize = 34;

impl Game {
    /// The hospital's solid parts, static, as the city's are, made after everything else (as
    /// the range's are, D-66) so the town's bodies are made as they were before it. How many.
    pub(crate) fn make_hospital(&mut self) -> Result<usize, Box<dyn std::error::Error>> {
        let n = self.city.hospital_parts;
        if n == 0 {
            return Ok(0);
        }
        // (its parts lie before the charging posts', the range's and the alleys' walls, D-74, D-66,
        // D-100)
        let end = self.city.parts.len()
            - self.city.track_parts
            - self.city.last_parts
            - self.city.raised_parts
            - self.city.alley_parts
            - self.city.range_parts
            - self.city.charger_parts;
        let mut solids = Vec::new();
        for p in &self.city.parts[end - n..end] {
            match p {
                city::Part::Box { b, .. } => {
                    let half = Vec3::new(b[3] - b[0], b[4] - b[1], b[5] - b[2]) / 2.0;
                    let c = Vec3::new(b[0] + b[3], b[1] + b[4], b[2] + b[5]) / 2.0;
                    solids.push((
                        Shape::new_box(half.max(Vec3::splat(0.02)).into())?,
                        c,
                        Quat::IDENTITY,
                    ));
                }
                city::Part::Rbox { c, h, q, .. } => solids.push((
                    Shape::new_box(Vec3::from(*h).max(Vec3::splat(0.02)).into())?,
                    Vec3::from(*c),
                    Quat::from_xyzw(q[0], q[1], q[2], q[3]).normalize(),
                )),
                city::Part::Cyl { x, y, z, r, h, .. } => solids.push((
                    Shape::new_cylinder(h / 2.0, *r)?,
                    Vec3::new(*x, y + h / 2.0, *z),
                    Quat::IDENTITY,
                )),
                _ => {}
            }
        }
        // (a few static compounds, `SOLIDS_A_BODY` a body)
        for chunk in solids.chunks(SOLIDS_A_BODY) {
            let centre = chunk.iter().fold(Vec3::ZERO, |a, s| a + s.1) / chunk.len() as f32;
            let children: Vec<oxijolt::CompoundChild> = chunk
                .iter()
                .map(|(shape, c, q)| oxijolt::CompoundChild {
                    shape,
                    position: (*c - centre).into(),
                    rotation: (*q).into(),
                    user_data: 0,
                })
                .collect();
            self.world.create_body(
                &Shape::new_compound(&children)?,
                &BodySettings::new_static()
                    .position(v3(centre))
                    .friction(0.8),
            )?;
        }
        println!(
            "play: the hospital, {} solid parts in {} static bodies",
            solids.len(),
            solids.len().div_ceil(SOLIDS_A_BODY)
        );
        Ok(solids.len())
    }

    /// The place in the hospital's lobby nearest its doors where a fresh body fits: nobody
    /// standing within `ROOM` of it, and nothing where the body would stand (a car driven in,
    /// a body lying there, a crate, a zombie). None if it has no hospital or no such place.
    pub(crate) fn lobby_spot(&self) -> Option<Vec3> {
        let h = self.city.hospital.as_ref()?;
        let capsule = Shape::new_capsule(HEIGHT / 2.0 - RADIUS, RADIUS).ok()?;
        let standing: Vec<Vec3> = self
            .players
            .iter()
            .filter_map(|p| p.character)
            .filter_map(|c| self.world.character(c).ok())
            .map(|c| Vec3::from(c.position()))
            .collect();
        h.spawns.iter().map(|s| Vec3::from(*s)).find(|&at| {
            let crowded = standing
                .iter()
                .any(|o| (*o - at).with_y(0.0).length() < ROOM && (o.y - at.y).abs() < HEIGHT);
            // (the body as `make_character` makes it, 5 cm up)
            let q = oxijolt::CollideShape::new(
                &capsule,
                v3(at + Vec3::Y * (HEIGHT / 2.0 + 0.05)),
                Quat::IDENTITY.into(),
            );
            // (and no fire's heat on it, fire3)
            !crowded
                && self.fire_cool_at(at)
                && self
                    .world
                    .collide_shape(&q, &QueryFilter::new())
                    .is_ok_and(|hits| hits.is_empty())
        })
    }

    /// Player `k`, started again in the lobby, turned to the doors (the page turns its view on
    /// the event) and the doors' chime, heard at them.
    pub(crate) fn out_the_doors(&mut self, k: usize) {
        let Some(h) = self.city.hospital.as_ref() else {
            return;
        };
        let (doors, facing) = (Vec3::from(h.doors), h.facing);
        let p = &mut self.players[k];
        p.input.yaw = facing;
        p.input.pitch = 0.0;
        let id = p.id;
        self.event(
            "reborn",
            doors + Vec3::Y * 2.4,
            json!({"by": id, "yaw": facing}),
        );
    }

    /// The start furthest from any zombie: where the dead started again before the hospital,
    /// and still where its lobby has no room.
    pub(crate) fn far_start(&self) -> Vec3 {
        let s = &self.city.streets;
        let st = 22.0;
        let spots = [
            Vec3::from(self.city.spawn),
            Vec3::new(s[2] - 2.0, 0.0, s[1] + st / 2.0 + 4.0),
            Vec3::new(s[1] + 2.0, 0.0, s[2] - st / 2.0 - 4.0),
            Vec3::new(s[2] - 2.0, 0.0, s[2] - st / 2.0 - 4.0),
        ];
        let zombies: Vec<Vec3> = self
            .zombies
            .iter()
            .filter(|z| z.brain.is_some())
            .map(|z| State::read(&self.world, &z.body).pos[h::PELVIS])
            .collect();
        let far = |p: &Vec3| {
            zombies
                .iter()
                .map(|z| (*z - *p).with_y(0.0).length())
                .fold(f32::MAX, f32::min)
        };
        // (out of any fire's heat first, fire3; if every start is in one, the furthest from the
        // zombies all the same)
        let cool: Vec<Vec3> = spots
            .iter()
            .copied()
            .filter(|&p| self.fire_cool_at(p.with_y(self.floor_at(p.x, p.z, 2.0))))
            .collect();
        let from = if cool.is_empty() {
            &spots[..]
        } else {
            &cool[..]
        };
        from.iter()
            .copied()
            .max_by(|a, b| far(a).total_cmp(&far(b)))
            .unwrap_or(spots[0])
    }
}
