//! The guns (D-22, D-35; the aim, D-65).
//!
//! Test hooks, for a server started by hand to measure the guns from the page:
//! `PLAY_START=x,z` starts each player who joins there (else at the start), and
//! `PLAY_GUNS=pistol` puts a pistol in their hand.

use super::*;

impl Game {
    /// Where `PLAY_START` starts a player who joins, if it is set.
    pub(crate) fn test_start(&self) -> Option<Vec3> {
        let v = std::env::var("PLAY_START").ok()?;
        let mut it = v.split(',').map(|s| s.trim().parse::<f32>());
        let (Some(Ok(x)), Some(Ok(z))) = (it.next(), it.next()) else {
            eprintln!("play: PLAY_START is x,z, not {v:?}");
            return None;
        };
        Some(Vec3::new(x, self.floor_at(x, z, 40.0) + 0.05, z))
    }

    /// `PLAY_GUNS`: the guns a player who joins has in hand.
    pub(crate) fn test_guns(&mut self, k: usize) {
        let Ok(v) = std::env::var("PLAY_GUNS") else {
            return;
        };
        if v.split(',').any(|s| s.trim() == "pistol") {
            let gun = Gun {
                mag: MAG,
                spare: SPARE,
            };
            self.players[k].gun = Some(gun);
            self.players[k].slot = 1;
            let id = self.players[k].id;
            let at = Vec3::from(self.city.spawn);
            self.event(
                "gun",
                at,
                json!({"by": id, "mag": gun.mag, "spare": gun.spare}),
            );
        }
    }
}

/// Where the gun pointed at the click that fired, as the page saw it (D-65): it sends the
/// look with the kick of that click's own round already thrown into it, and the round went
/// there (42 cm over the front sight at 10 m, 135 cm at 25 m). `None` when the page did not
/// say (it fires along the look sent).
pub(crate) fn at_the_click(input: &Input) -> Option<Vec3> {
    let [yaw, pitch] = input.aimed?;
    if !(yaw.is_finite() && pitch.is_finite()) {
        return None;
    }
    let pitch = pitch.clamp(-1.5, 1.5);
    Some(Vec3::new(
        -yaw.sin() * pitch.cos(),
        pitch.sin(),
        -yaw.cos() * pitch.cos(),
    ))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A game with one player holding `gun` (in hand, slot 1) and a zombie set down `ahead` m in
    /// front of them (-z), a second on.
    pub(crate) fn armed(gun: Gun, ahead: f32) -> Game {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        g.join(tx);
        g.players[0].gun = Some(gun);
        g.players[0].slot = 1;
        let feet = feet(&g);
        g.spawn_zombie(feet - Vec3::Z * ahead, 0.0)
            .expect("a zombie");
        g.players[0].input.yaw = 0.0;
        g.players[0].input.pitch = 0.0;
        for _ in 0..60 {
            g.step();
        }
        g
    }

    pub(crate) fn feet(g: &Game) -> Vec3 {
        g.players[0]
            .character
            .and_then(|c| g.world.character(c).ok())
            .map(|c| Vec3::from(c.position()))
            .expect("the player stands")
    }

    /// The yaw and pitch from player 0's eye to `at`.
    pub(crate) fn look_at(g: &Game, at: Vec3) -> [f32; 2] {
        let d = at - (feet(g) + Vec3::Y * (HEIGHT - 0.18));
        [(-d.x).atan2(-d.z), d.y.atan2(d.with_y(0.0).length())]
    }

    fn heads(g: &Game) -> usize {
        g.events
            .iter()
            .filter(|e| e["k"] == "cut" && e["part"] == "head")
            .count()
    }

    /// D-65: the page sends the look with the click's own kick already in it (0.05 rad up, the
    /// pistol's); the round goes where the sights were at the click, which it sends beside it.
    #[test]
    fn the_round_goes_where_the_sights_were_at_the_click() {
        let pistol = Gun {
            mag: MAG,
            spare: SPARE,
        };
        let shoot = |aimed: bool| {
            let mut g = armed(pistol, 6.0);
            let z = g.zombies.len() - 1;
            let head = State::read(&g.world, &g.zombies[z].body).pos[h::HEAD];
            let [yaw, pitch] = look_at(&g, head);
            let input = &mut g.players[0].input;
            input.aim = true;
            input.yaw = yaw;
            input.pitch = pitch + 0.05;
            input.aimed = aimed.then_some([yaw, pitch]);
            input.clicks += 1;
            g.events.clear();
            g.step();
            heads(&g)
        };
        let (with, without) = (shoot(true), shoot(false));
        assert!(
            with == 1 && without == 0,
            "the sights on its head at the click: {with} heads with the click's aim sent, {without} without"
        );
    }
}
