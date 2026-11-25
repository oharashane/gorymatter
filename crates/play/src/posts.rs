//! Lamps' posts stand again (D-177's third addition; the owner, 2026-11-25: "lamp posts can come
//! back, not sure when"). A post knocked down (its mount gave, D-29) lies where it fell; a post a
//! spell took away (despawn, D-177's second addition) is gone. Either stands again at its foot, its
//! lamps lit, once:
//!
//! - **its while is over**: the world's `post_back` (`POST_BACK`, 600 s unless set) since it went
//!   down or was taken; and
//! - **nobody sees it come**: no player within `UNSEEN_NEAR` of its foot, and none with nothing of
//!   the town's structure between their eyes and its lamp within `UNSEEN_FAR`; and
//! - **its place is clear**: nothing that moves (but the fallen post itself) and no player where it
//!   stands.
//!
//! At the city's turn (D-176's day, the spells' `spells_daily` beside it) every post down or taken
//! stands again whatever its while, still unseen and its place clear. A fallen post is lifted back
//! onto its foot as it stood (its own body, still, welded again: as a board is mended, D-157's
//! addition); a taken one is made again from what it was (its shapes, mass, friction, look). Every
//! page hears `mended` with its lights, which it lights again. Looked at every `EVERY` ticks.

use super::*;

/// How long a post lies down or stays taken before it stands again (s): the world's `post_back`.
pub(crate) const POST_BACK: f32 = 600.0;
/// Nobody within this of its foot (m), and nobody seeing its lamp from within `UNSEEN_FAR` (m).
pub(crate) const UNSEEN_NEAR: f32 = 40.0;
pub(crate) const UNSEEN_FAR: f32 = 150.0;
/// Looked at every so many ticks (1 s).
const EVERY: u64 = 60;
/// Its place: its box's half sizes about its foot, how far up (a post's pole, m).
const PLACE_HALF: Vec3 = Vec3::new(0.6, 2.5, 0.6);

/// A post a spell took away: what makes it again, and since when.
#[derive(Clone)]
pub(crate) struct Gone {
    pub(crate) home: Vec3,
    pub(crate) parts: Vec<Vis>,
    pub(crate) mat: &'static str,
    pub(crate) mass: f32,
    pub(crate) friction: f32,
    pub(crate) hold: (f32, f32),
    pub(crate) reach: Vec3,
    pub(crate) lit: Vec<usize>,
    pub(crate) since: u64,
}

impl Game {
    /// Every `EVERY` ticks: the posts down or taken whose while is over stand again, unseen.
    pub(crate) fn posts_tick(&mut self) {
        if self.tick % EVERY != 0 {
            return;
        }
        self.posts_back(false);
    }

    /// The city's turn (D-176): every post down or taken stands again, unseen, whatever its while.
    pub(crate) fn posts_daily(&mut self) {
        self.posts_back(true);
    }

    /// The posts down or taken stood again: those whose while is over (or all, `all`), unseen, their
    /// place clear. How many stood.
    pub(crate) fn posts_back(&mut self, all: bool) -> usize {
        let tick = self.tick;
        let wait = self.settings.ticks(settings::K::PostBack);
        let due = |since: u64| all || tick >= since + wait;
        let mut stood = 0;
        for i in 0..self.posts.len() {
            let p = &self.posts[i];
            let Some(since) = p.down.filter(|_| p.weld.is_none()) else {
                continue;
            };
            let home = p.home;
            if due(since) && self.post_unseen(home) && self.post_place_clear(home, Some(p.body)) {
                match self.post_stand(i) {
                    Ok(()) => stood += 1,
                    Err(e) => eprintln!("play: a lamp's post not stood again: {e}"),
                }
            }
        }
        let mut k = 0;
        while k < self.posts_gone.len() {
            let g = &self.posts_gone[k];
            let home = g.home;
            if due(g.since) && self.post_unseen(home) && self.post_place_clear(home, None) {
                let g = self.posts_gone.remove(k);
                match self.post_make(g) {
                    Ok(()) => stood += 1,
                    Err(e) => eprintln!("play: a lamp's post not made again: {e}"),
                }
                continue;
            }
            k += 1;
        }
        stood
    }

    /// Whether nobody would see a post stand again at `home`: no player within `UNSEEN_NEAR`, none
    /// seeing its lamp (5 m up) from within `UNSEEN_FAR`.
    pub(crate) fn post_unseen(&self, home: Vec3) -> bool {
        let lamp = home + Vec3::Y * 5.0;
        (0..self.players.len()).all(|k| {
            let Some(at) = self.player_at(k) else {
                return true;
            };
            let d = (at - home).with_y(0.0).length();
            d > UNSEEN_NEAR && (d > UNSEEN_FAR || !self.clear_sight(at + Vec3::Y * 1.6, lamp))
        })
    }

    /// Whether a post's place at `home` is clear: nothing that moves but `own` in it, no player.
    fn post_place_clear(&self, home: Vec3, own: Option<BodyId>) -> bool {
        let centre = home + Vec3::Y * (PLACE_HALF.y + 0.1);
        let Ok(shape) = Shape::new_box(PLACE_HALF.into()) else {
            return false;
        };
        let probe = oxijolt::CollideShape::new(&shape, v3(centre), Quat::IDENTITY.into());
        let moving = self
            .world
            .collide_shape(&probe, &QueryFilter::new())
            .unwrap_or_default()
            .iter()
            .any(|h| {
                Some(h.body) != own
                    && self
                        .world
                        .body(h.body)
                        .is_ok_and(|b| b.motion_type() != MotionType::Static)
            });
        let player = (0..self.players.len()).any(|k| {
            self.player_at(k)
                .is_some_and(|a| (a - home).with_y(0.0).length() < PLACE_HALF.x + RADIUS)
        });
        !moving && !player
    }

    /// Post `i`, down, lifted back onto its foot as it stood: still, welded again, its lamps lit,
    /// every page told.
    fn post_stand(&mut self, i: usize) -> Result<(), Box<dyn std::error::Error>> {
        let (body, home) = (self.posts[i].body, self.posts[i].home);
        self.let_go_of(body);
        {
            let mut b = self.world.body_mut(body)?;
            b.set_position_and_rotation(
                v3(home),
                Quat::IDENTITY.into(),
                oxijolt::Activation::Activate,
            )?;
            b.set_linear_velocity(oxijolt::Vec3::new(0.0, 0.0, 0.0))?;
            b.set_angular_velocity(oxijolt::Vec3::new(0.0, 0.0, 0.0))?;
        }
        let weld = self.world.create_constraint(
            self.ground,
            body,
            &FixedConstraintSettings::new(
                v3(home),
                oxijolt::Vec3::new(1.0, 0.0, 0.0),
                oxijolt::Vec3::new(0.0, 1.0, 0.0),
            ),
        )?;
        let lit = self.posts[i].lit.clone();
        let p = &mut self.posts[i];
        p.weld = Some(weld);
        p.down = None;
        p.recent.clear();
        p.lights = lit.clone();
        self.lit_again(home, &lit);
        Ok(())
    }

    /// A post a spell took away made again where it stood, welded, its lamps lit, every page told.
    fn post_make(&mut self, g: Gone) -> Result<(), Box<dyn std::error::Error>> {
        let shapes: Vec<Shape> = g
            .parts
            .iter()
            .map(|v| Shape::new_box(Vec3::from(v.dims).max(Vec3::splat(0.02)).into()))
            .collect::<Result<_, _>>()?;
        let children: Vec<oxijolt::CompoundChild> = shapes
            .iter()
            .zip(&g.parts)
            .map(|(s, v)| oxijolt::CompoundChild {
                shape: s,
                position: v.at.into(),
                rotation: v.rot.into(),
                user_data: 0,
            })
            .collect();
        let body = self.world.create_body(
            &Shape::new_compound(&children)?,
            &BodySettings::new_dynamic()
                .position(v3(g.home))
                .mass(g.mass)
                .friction(g.friction),
        )?;
        let weld = self.world.create_constraint(
            self.ground,
            body,
            &FixedConstraintSettings::new(
                v3(g.home),
                oxijolt::Vec3::new(1.0, 0.0, 0.0),
                oxijolt::Vec3::new(0.0, 1.0, 0.0),
            ),
        )?;
        let obj = self.add_obj(Some(body), None, g.parts.clone());
        self.objs[obj].mat = g.mat;
        self.posts.push(PostState {
            obj,
            body,
            hold: g.hold,
            reach: g.reach,
            weld: Some(weld),
            recent: VecDeque::new(),
            lights: g.lit.clone(),
            home: g.home,
            lit: g.lit.clone(),
            down: None,
        });
        self.lit_again(g.home, &g.lit);
        Ok(())
    }

    /// Lights `lit` of a post standing again at `home` lit: out of the dead ones, every page told.
    fn lit_again(&mut self, home: Vec3, lit: &[usize]) {
        self.dead_lights.retain(|l| !lit.contains(l));
        self.event_unheard(
            "mended",
            home + Vec3::Y * 2.0,
            json!({"lights": lit, "what": "post"}),
        );
        println!(
            "play: a lamp's post stood again at ({:.1}, {:.1})",
            home.x, home.z
        );
    }

    /// Post `i` taken away by a spell (D-177's second addition): kept to be made again.
    pub(crate) fn post_gone(&mut self, i: usize) -> Gone {
        let p = &self.posts[i];
        let (mass, friction) = self
            .world
            .body(p.body)
            .map_or((1.0, 0.7), |b| (b.mass().unwrap_or(1.0), b.friction()));
        Gone {
            home: p.home,
            parts: self.objs[p.obj].parts.clone(),
            mat: self.objs[p.obj].mat,
            mass,
            friction,
            hold: p.hold,
            reach: p.reach,
            lit: p.lit.clone(),
            since: self.tick,
        }
    }
}
