//! Races on the race track (D-136; the owner, 2026-11-08: "the control tower needs a switch on the
//! outside that clears the track from any debris, keeping only cars in the starting positions /
//! and another switch, reachable from beside the car in the first starting position, to start a
//! countdown of lights to start a race, after a 5 second delay. / crossing a finish line should
//! trigger a screenshot or some other top down and or from the side picture to determine who
//! finished first, viewable on screens in the control tower").
//!
//! - **Clearing the track** (a switch with the start switch and its lap buttons on the grass by the
//!   pole box since D-140's third addition, behind them; on race control's east wall before; E on
//!   it as on the sun switch, D-125): everything inside the track's fences round the whole ring
//!   (its grass from the highway's sound wall, the track, its run-off to the closing wall, and the
//!   stand's bay; the pits' boxes under the bridge's deck left alone) that is debris goes, wherever
//!   it came from: every vehicle
//!   nobody is in or on, wrecked or whole, but those standing in the grid's boxes, just goes, as a
//!   wreck the tidy rules clear goes (D-130: quietly, its pieces with it; one with a home comes
//!   back there by its home's rule); the dead (remains, severed parts, players' bodies) fade into
//!   the ground as D-130's do; loose things (crates, a car's shed panels, props knocked loose, what
//!   was thrown) are taken out of the world as the eraser takes them (D-95). Never a player, a
//!   vehicle someone is in or on, a living creature, a held thing, the lamps' posts or a barrel.
//! - **Starting a race** (a switch on the grass beside the pole box, reached on foot, or from the
//!   pole car's driver's seat by looking to it and E): 5 s, then the gantry's five reds light one a
//!   second, then all go out: the go. Whoever stands on the track behind the line within
//!   `START_ZONE` m at the go is entered, their lap begun at the go (`laps::Run::grid`: their
//!   crossing of the line just after is their start, not a lap). One who crossed the line forward
//!   before the go has a jump start: entered all the same, timed from the go, and shown as such on
//!   the timing tower and the photo board.
//! - **The finish**: the race's laps (the world's `race_laps`, one unless changed, D-136's addition;
//!   the two buttons beside the start switch set the next race's, one less or one more). Each entrant's finish is the moment their middle crosses the
//!   line on their last lap, to a share of a tick (where on that tick's move it crossed), so the
//!   order and the gaps (ticks, to a tenth) are exact. As the winner crosses, where every entrant
//!   is at that very moment is kept: the photo. The race ends when every entrant has finished or
//!   left, or `AFTER` ticks after the winner.
//! - **The photo finish** is drawn on the photo board's two screens from that data, never from
//!   pixels: from above, the track across the screen's height and 0.5 m a column along it, each
//!   car's footprint (its own length and width) in its finishing place's digit, the line a column
//!   of bars; from the side, a row a car at the same scale; and the order with the gaps. The
//!   server knows when and where each car crossed exactly; a picture rendered by a page would show
//!   that page's view of a snapshot, a frame or two from the moment.

use super::*;
use city::Track;
use laps::{label, lap_time};
use screen::{COLS, LINES, Row, fit, ink};

/// From E on the start switch to the first red (ticks: 5 s), a red to the next, how many.
pub(crate) const WAIT: u64 = 300;
pub(crate) const LAMP: u64 = 60;
pub(crate) const LAMPS: u64 = 5;
/// The most laps a race may run (the world's `race_laps` setting's top).
pub(crate) const MOST_LAPS: u32 = 20;
/// After the winner, the race ends this long after (ticks: 60 s) for those still racing.
const AFTER: u64 = 3600;
/// Entered at the go: on the track this far behind the line at most (m), the grid's last box 29 m.
const START_ZONE: f32 = 45.0;
/// The lap buttons stand this far either side of the start switch along the track (m).
const BUTTONS_APART: f32 = 1.4;
/// The clear switch stands this far behind the start switch along the track, past the lap button
/// behind it (m, D-140's third addition).
const CLEAR_BEHIND: f32 = 3.4;
/// The photo's scale: metres a column, and the line's column (the race runs to the left).
const PER_COL: f32 = 0.5;
const LINE_COL: usize = 10;
/// The start switch is used from the pole car's seat looking this far to its right (radians, as a
/// door is looked at, `ignition::DOOR_FROM`).
const POLE_REACH: f32 = 6.0;

/// Where a race is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    Idle,
    /// E on the start switch at this tick: the reds begin `WAIT` after.
    Waiting(u64),
    /// The first red at this tick.
    Lights(u64),
    /// The go at this tick.
    Racing(u64),
    /// Ended at this tick (its results kept for the screens).
    Done(u64),
}

/// One in a race: who, in what, their laps done, their finish (ticks since the go, to a share of a
/// tick), and whether they jumped the start.
#[derive(Clone, Debug)]
pub(crate) struct Entrant {
    pub id: u32,
    pub name: String,
    pub model: &'static str,
    pub laps: u32,
    pub finish: Option<f64>,
    pub jump: bool,
    /// Out of it before the finish (D-173: the robot crashed, a player off the track in a race
    /// with the robot).
    pub out: bool,
}

/// An entrant where they were the moment the winner's middle crossed the line: along the track
/// past the line (m, the race's way), across it (m out from its inner edge), their length and
/// width.
#[derive(Clone, Debug)]
pub(crate) struct Shot {
    pub id: u32,
    pub along: f32,
    pub across: f32,
    pub len: f32,
    pub wide: f32,
}

/// The race and its switches.
#[derive(Default)]
pub(crate) struct Race {
    pub phase: Option<Phase>,
    pub entrants: Vec<Entrant>,
    /// Who crossed the line forward before the go, by id.
    pub jumps: Vec<u32>,
    pub photo: Vec<Shot>,
    /// How many races have been started here.
    pub count: u32,
    /// The clear switch, the start switch; the tick the clear switch was last used.
    pub clear: Option<sun::Switch>,
    pub start: Option<sun::Switch>,
    pub cleared_at: Option<u64>,
    /// The two lap buttons beside the start switch, one less and one more (D-136's addition), the
    /// one last pressed and when; the next race's laps if set there, and the race under way's.
    pub less: Option<sun::Switch>,
    pub more: Option<sun::Switch>,
    pub pressed: Option<(bool, u64)>,
    pub next_laps: Option<u32>,
    pub laps: u32,
    /// For pictures (`PLAY_RACE_DEMO`): the tick a player was first seen, and whether it has run.
    pub demo: (Option<u64>, bool),
    /// The race begun at the robot's board, with the robot in it (D-173).
    pub robot: bool,
    /// The tick the winner crossed the line, and the tick the reds last went out, a race or not
    /// (D-178: the boards' finish and their go).
    pub won_at: Option<u64>,
    pub went_at: Option<u64>,
}

impl Race {
    pub(crate) fn phase(&self) -> Phase {
        self.phase.unwrap_or(Phase::Idle)
    }
}

/// How many reds are lit at `tick` with the first at `l0`.
fn reds(l0: u64, tick: u64) -> u64 {
    if tick < l0 {
        0
    } else {
        ((tick - l0) / LAMP + 1).min(LAMPS)
    }
}

impl Game {
    /// Where the two switches stand (D-136), chosen as the game is made (their boards are in the
    /// town the pages are sent): the clear switch on race control's east wall, facing east; the
    /// start switch on the grass by the track's inner edge beside the pole box, facing the box.
    pub(crate) fn place_race_switches(&mut self) {
        let (Some(pits), Some(track)) = (self.city.pits.clone(), self.city.track.clone()) else {
            return;
        };
        let h0 = self.city.half + city::HW_VERGE;
        let _ = pits;
        let (pole, _) = track.grid[0];
        let start_at = Vec3::new(pole.x, 0.0, h0 + city::TRACK_IN - 0.7);
        // (the clear switch with them since D-140's third addition, behind the lap buttons; the
        // owner: "clear track button should be somewhat close to the start race switches"; it
        // stood on race control's east wall)
        let clear_at = start_at - track.forward * CLEAR_BEHIND;
        let make = |at: Vec3, face: Vec3, text, sub, color| sun::Switch {
            at,
            face,
            body: None,
            lever: None,
            obj: None,
            on_at: None,
            text,
            sub,
            color,
        };
        let clear = make(
            clear_at,
            Vec3::Z,
            "CLEAR THE TRACK",
            "E · ALL BUT THE GRID",
            "#ffb020",
        );
        let start = make(
            start_at,
            Vec3::Z,
            "START A RACE",
            "E · LIGHTS IN 5 S",
            "#ff3a2a",
        );
        // the lap buttons either side of it along the grass, one less (behind it) and one more
        // (ahead of it, the race's way)
        let less = make(
            start_at - track.forward * BUTTONS_APART,
            Vec3::Z,
            "LAPS -1",
            "E · ONE LAP LESS",
            "#4fc8ff",
        );
        let more = make(
            start_at + track.forward * BUTTONS_APART,
            Vec3::Z,
            "LAPS +1",
            "E · ONE LAP MORE",
            "#4fc8ff",
        );
        for sw in [&clear, &start, &less, &more] {
            self.city.signs.push(sw.sign());
        }
        self.race.clear = Some(clear);
        self.race.start = Some(start);
        self.race.less = Some(less);
        self.race.more = Some(more);
    }

    /// The next race's laps: as the buttons set them, else the world's `race_laps`.
    pub(crate) fn next_laps(&self) -> u32 {
        self.race
            .next_laps
            .unwrap_or_else(|| self.settings.get(settings::K::RaceLaps).round() as u32)
            .clamp(1, MOST_LAPS)
    }

    /// E on a lap button by player `k`: the next race one lap less or more (1 to `MOST_LAPS`).
    pub(crate) fn race_laps_button(&mut self, k: usize, more: bool) {
        let n = self.next_laps();
        let n = if more { n + 1 } else { n.saturating_sub(1) }.clamp(1, MOST_LAPS);
        self.race.next_laps = Some(n);
        self.race.pressed = Some((more, self.tick));
        self.pose_race_levers();
        let id = self.players[k].id;
        let sw = if more {
            &self.race.more
        } else {
            &self.race.less
        };
        let at = sw.as_ref().map_or(Vec3::ZERO, |s| s.pivot());
        println!("play: player {id} set the next race to {n} laps");
        self.event("race", at, json!({"by": id, "laps": n}));
    }

    /// The two switches' solids and levers, made at the first step after everything else.
    pub(crate) fn make_race_switches(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        for which in 0..4 {
            let sw = match which {
                0 => self.race.clear.as_ref(),
                1 => self.race.start.as_ref(),
                2 => self.race.less.as_ref(),
                _ => self.race.more.as_ref(),
            };
            let Some(sw) = sw else {
                continue;
            };
            let (at, pieces) = (sw.at, sw.pieces());
            let (body, obj, lever) = self.build_switch(at, pieces)?;
            let sw = match which {
                0 => self.race.clear.as_mut(),
                1 => self.race.start.as_mut(),
                2 => self.race.less.as_mut(),
                _ => self.race.more.as_mut(),
            };
            if let Some(sw) = sw {
                sw.body = Some(body);
                sw.obj = Some(obj);
                sw.lever = Some(lever);
            }
        }
        self.pose_race_levers();
        Ok(())
    }

    /// The levers up while they are at work: the clear switch's a second after E, the start
    /// switch's from E to the race's end.
    fn pose_race_levers(&mut self) {
        let clearing = self.race.cleared_at.is_some_and(|t| self.tick < t + 60);
        let racing = matches!(
            self.race.phase(),
            Phase::Waiting(_) | Phase::Lights(_) | Phase::Racing(_)
        );
        let pressed = |more: bool| {
            self.race
                .pressed
                .is_some_and(|(m, t)| m == more && self.tick < t + 30)
        };
        for (sw, on) in [
            (&self.race.clear, clearing),
            (&self.race.start, racing),
            (&self.race.less, pressed(false)),
            (&self.race.more, pressed(true)),
        ] {
            if let Some(sw) = sw {
                if let Some(l) = sw.lever {
                    let pose = sw.lever_pose(on);
                    self.objs[l].fixed = Some(pose);
                }
            }
        }
    }

    /// Whether player `k`, driving, sits in the pole box's car looking to their right, toward the
    /// start switch (D-136): E there starts a race.
    pub(crate) fn pole_seat_sees_start(&self, k: usize) -> bool {
        let (Some(sw), Some(track)) = (self.race.start.as_ref(), self.city.track.as_ref()) else {
            return false;
        };
        let p = &self.players[k];
        let at = match p.mode {
            Mode::Drive { veh } => pose(&self.world, self.vehs[veh].built.chassis).map(|q| q.0),
            Mode::Beam { car } => Some(self.beams[car].body.frame().0),
            _ => None,
        };
        let Some(at) = at else {
            return false;
        };
        let (pole, _) = track.grid[0];
        at.with_y(0.0).distance(pole.with_y(0.0)) < 2.5
            && at.with_y(0.0).distance(sw.at.with_y(0.0)) < POLE_REACH
            && p.input.look[0] < -ignition::DOOR_FROM
    }

    // ------------------------------------------------------------ clearing the track
    /// E on the clear switch by player `k` (see the module's note): the track cleared of debris but
    /// the grid's cars. An event (`cleared`, with how many of each).
    pub(crate) fn race_clear(&mut self, k: usize) {
        let Some(track) = self.city.track.clone() else {
            return;
        };
        let h0 = self.city.half + city::HW_VERGE;
        // (people: those on the track and its run-off, D-136; the pits inside the track's edge left
        // alone, D-140)
        let on_track = |p: Vec3| {
            let d = city::out_of(p, h0);
            (city::TRACK_IN - 0.5..=city::EDGE_IN).contains(&d)
        };
        // (what is left there: anywhere inside the track's fences since D-140's third addition, its
        // grass inside from the highway's sound wall, the track, its run-off out to the closing
        // wall and the stand's bay; the owner: "i think the "clear track" button could be more
        // aggressive, i think it doesn't clean cars that are driven from outside into the track and
        // then abandoned in the sand or grass"; the pit boxes are under the bridge's deck, inside
        // the sound wall's line, and their cars stay)
        let in_fences = |p: Vec3| {
            let d = city::out_of(p, h0);
            (city::WALL_OUT..=city::EDGE_IN).contains(&d)
                || (city::in_stand_bay(p, 0.0)
                    && (city::TRACK_OUT..=city::EDGE_IN + city::STAND_BAY_DEEP).contains(&d))
        };
        let in_grid = |p: Vec3| {
            track.grid.iter().any(|(m, way)| {
                let d = (p - *m).with_y(0.0);
                d.dot(*way).abs() < 2.6 && d.cross(*way).y.abs() < 1.8
            })
        };
        // everyone on the track off the grid, on foot or in a vehicle there off the grid, goes to
        // the pits' bay first (D-136's addition; the owner: "clearing the track of cars with people
        // in them, or people on the track, should move the people to the audience/garage area"):
        // out of what they are in, and set down on a free spot of their own in the garage or behind
        // the stand
        let mut moved = Vec::new();
        for j in 0..self.players.len() {
            let at = match self.players[j].mode {
                Mode::Walk => self.players[j]
                    .character
                    .and_then(|c| self.world.character(c).ok())
                    .map(|c| Vec3::from(c.position())),
                Mode::Drive { veh } => pose(&self.world, self.vehs[veh].built.chassis).map(|q| q.0),
                Mode::Beam { car } => Some(self.beams[car].body.frame().0),
                Mode::Ride { car } => self.car_pose(car).map(|q| q.0),
                _ => None,
            };
            if at.is_some_and(|p| on_track(p) && !in_grid(p)) {
                moved.push(j);
            }
        }
        let spots = self.pit_spots(moved.len());
        for (n, &j) in moved.iter().enumerate() {
            let Some(&spot) = spots.get(n) else {
                self.get_out(j);
                continue;
            };
            self.zap_down(j, spot);
            println!(
                "play: player {} moved off the track to the pits ({:.1}, {:.1})",
                self.players[j].id, spot.x, spot.z
            );
        }
        // every vehicle on the track off the grid: it goes (one the clearing emptied too)
        let mut vehicles = 0;
        for s in 0..self.vehs.len() {
            let Some((at, _)) = pose(&self.world, self.vehs[s].built.chassis) else {
                continue;
            };
            // (one standing at its own home, there by its home's rule, stays: the monster truck's
            // is on the grass inside the north straight)
            let home = self
                .home_cars
                .iter()
                .position(|h| *h == Some(s))
                .and_then(|i| self.city.homes.get(i));
            let at_home = home.is_some_and(|h| (Vec3::from(h.at) - at).with_y(0.0).length() < 4.0);
            if !in_fences(at) || in_grid(at) || self.occupied(s) || at_home {
                continue;
            }
            // (a tractor's trailer goes with it; a trailer behind one in a grid box stays)
            let hitch = self
                .hitches
                .iter()
                .find(|h| h.tractor == s || h.trailer == s)
                .map(|h| (h.tractor, h.trailer));
            if let Some((t, r)) = hitch {
                if self.occupied(t) || self.occupied(r) {
                    continue;
                }
                self.unhitch(t);
            }
            println!(
                "play: the track cleared of a {} at ({:.0}, {:.0}) (slot {s})",
                self.vehs[s].model, at.x, at.z
            );
            self.despawn_vehicle(s);
            self.vehs[s].ign = ignition::Ignition::parked();
            self.repairing.remove(&s);
            vehicles += 1;
        }
        for c in 0..self.beams.len() {
            let b = &self.beams[c];
            let at = b.body.frame().0;
            let used =
                b.driver.is_some() || self.riders.iter().any(|q| q.car == seats::Car::Beam(c));
            // (anyone in it off the grid was moved to the pits above)
            if b.gone || used || !in_fences(at) || in_grid(at) {
                continue;
            }
            self.clear_beam(c);
            vehicles += 1;
        }
        // the dead: they fade, as D-130's do
        let mid_on = |g: &Game, parts: &[BodyId]| {
            let pts: Vec<Vec3> = parts
                .iter()
                .filter_map(|&b| pose(&g.world, b).map(|q| q.0))
                .collect();
            !pts.is_empty() && in_fences(pts.iter().sum::<Vec3>() / pts.len() as f32)
        };
        let mut dead = 0;
        let held: Vec<BodyId> = self.players.iter().filter_map(|p| p.held).collect();
        for i in (0..self.pieces.len()).rev() {
            if mid_on(self, &self.pieces[i].parts)
                && !self.pieces[i].parts.iter().any(|b| held.contains(b))
            {
                let body = self.pieces.remove(i);
                self.fade_body(body);
                dead += 1;
            }
        }
        let watched: Vec<usize> = self
            .players
            .iter()
            .filter_map(|p| match p.mode {
                Mode::Dead { obj, .. } => Some(obj),
                _ => None,
            })
            .collect();
        for i in (0..self.corpses.len()).rev() {
            let parts = self.corpses[i].parts.clone();
            let seen = watched.iter().any(|&o| {
                self.objs
                    .get(o)
                    .and_then(|o| o.body)
                    .is_some_and(|b| parts.contains(&b))
            });
            if !seen && mid_on(self, &parts) {
                let body = self.corpses.remove(i);
                self.fade_body(body);
                dead += 1;
            }
        }
        // loose things: what the eraser would take, there
        let skip: std::collections::HashSet<BodyId> = self.clear_skip().into_iter().collect();
        let mut loose = 0;
        for o in 0..self.objs.len() {
            let obj = &self.objs[o];
            let Some(b) = obj.body else {
                continue;
            };
            if !obj.alive || obj.puppet.is_some() || obj.fixed.is_some() || skip.contains(&b) {
                continue;
            }
            let dynamic = self
                .world
                .body(b)
                .is_ok_and(|x| x.motion_type() == MotionType::Dynamic);
            let Some((at, _)) = pose(&self.world, b) else {
                continue;
            };
            if !dynamic || !in_fences(at) {
                continue;
            }
            self.remove_obj(o);
            loose += 1;
        }
        self.race.cleared_at = Some(self.tick);
        self.pose_race_levers();
        let id = self.players[k].id;
        let at = self.race.clear.as_ref().map_or(Vec3::ZERO, |s| s.pivot());
        let people = moved.len();
        println!(
            "play: player {id} cleared the race track: {people} players to the pits, {vehicles} vehicles, {dead} of the dead, {loose} loose things"
        );
        self.event(
            "cleared",
            at,
            json!({"by": id, "people": people, "vehicles": vehicles, "dead": dead, "loose": loose}),
        );
    }

    /// `n` free spots on the pits' floor (feet), spread out: in the garage's bays first, then
    /// behind the stand; each with room for a body to itself (nothing but the ground within its
    /// box) and 1.5 m from every other spot and every player.
    /// Player `j` out of whatever they are in: a driver as getting out does, a rider as leaving
    /// the seat does.
    fn get_out(&mut self, j: usize) {
        match self.players[j].mode {
            Mode::Drive { .. } | Mode::Beam { .. } => self.quit_vehicle(j),
            Mode::Ride { .. } => self.leave_shotgun(j),
            _ => {}
        }
    }

    /// Player `j` out of whatever they are in and set on their feet at `spot`, still.
    pub(crate) fn set_down(&mut self, j: usize, spot: Vec3) {
        self.get_out(j);
        if let Some(cid) = self.players[j].character {
            // (not inside someone: the hospital's lift sets everyone down on one spot, D-170)
            let spot = self.clear_feet(spot, Some(cid));
            if let Ok(mut c) = self.world.character_mut(cid) {
                let _ = c.set_position(v3(spot));
            }
        }
        self.players[j].vel = Vec3::ZERO;
        self.players[j].ride_vel = Vec3::ZERO;
        self.players[j].aboard = None;
        self.players[j].floor = None;
    }

    /// Player `j` out of whatever they are in and sent to `spot` by the robots' zap (the owner's q197,
    /// D-193: `Game::zap_player`), not put there at once.
    pub(crate) fn zap_down(&mut self, j: usize, spot: Vec3) {
        self.get_out(j);
        if self.players[j].character.is_some() {
            let spot = self.clear_feet(spot, self.players[j].character);
            self.zap_player(j, spot);
        }
    }

    /// Player `j` to a free spot of their own in the pits, as the clear switch moves people (a
    /// help point by the track's wall, the hospital's button, D-136's addition); whether there was
    /// one.
    pub(crate) fn send_to_pits(&mut self, j: usize) -> bool {
        let Some(&spot) = self.pit_spots(1).first() else {
            return false;
        };
        self.zap_down(j, spot);
        println!(
            "play: player {} sent to the pits ({:.1}, {:.1})",
            self.players[j].id, spot.x, spot.z
        );
        true
    }

    /// The hospital's lift (D-136's addition): from its corridor's door (`i` 0) to the roof before
    /// its house's door, or back (`i` 1), out of anything first.
    pub(crate) fn ride_lift(&mut self, k: usize, i: usize) {
        let Some(to) = self.city.hospital.as_ref().map(|h| h.lift_to[i.min(1)]) else {
            return;
        };
        let spot = to.with_y(self.floor_at(to.x, to.z, to.y + 1.5) + 0.05);
        self.zap_down(k, spot);
        println!(
            "play: player {} took the hospital's lift {} ({:.1}, {:.1}, {:.1})",
            self.players[k].id,
            if i == 0 { "up" } else { "down" },
            spot.x,
            spot.y,
            spot.z
        );
    }

    /// Up to `n` free places to set people down in the pits: along the line behind the stand and
    /// race control under the deck first (on the pits' side of the fence and its gates since the
    /// garage moved by the factory, D-140's addition), then the garage's bays.
    fn pit_spots(&self, n: usize) -> Vec<Vec3> {
        let mut out: Vec<Vec3> = Vec::new();
        let Some(p) = self.city.pits.as_ref() else {
            return out;
        };
        let others: Vec<Vec3> = self
            .players
            .iter()
            .filter_map(|q| q.character)
            .filter_map(|c| self.world.character(c).ok())
            .map(|c| Vec3::from(c.position()))
            .collect();
        let back = p.behind;
        let mut tries = Vec::new();
        let mut x = -70.0;
        while x < 60.0 {
            tries.push(Vec3::new(x, 0.0, back));
            x += 2.0;
        }
        for b in &p.garage {
            let mut z = b[1] + 2.0;
            while z < b[3] - 2.0 {
                let mut x = b[0] + 1.5;
                while x < b[2] - 1.5 {
                    tries.push(Vec3::new(x, 0.0, z));
                    x += 2.0;
                }
                z += 2.0;
            }
        }
        for t in tries {
            if out.len() >= n {
                break;
            }
            let near = out
                .iter()
                .chain(others.iter())
                .any(|o| o.with_y(0.0).distance(t) < 1.5);
            if near {
                continue;
            }
            let Ok(shape) = Shape::new_box(oxijolt::Vec3::new(0.35, 0.85, 0.35)) else {
                continue;
            };
            let probe =
                oxijolt::CollideShape::new(&shape, v3(t + Vec3::Y * 1.05), Quat::IDENTITY.into());
            let hits = self
                .world
                .collide_shape(&probe, &QueryFilter::new())
                .unwrap_or_default();
            if hits.is_empty() {
                out.push(t + Vec3::Y * (self.floor_at(t.x, t.z, 2.0) + 0.05));
            }
        }
        out
    }

    /// What clearing the track never takes though it moves: every body of a vehicle, a creature, a
    /// player's or a held thing, the lamps' posts, the barrels, guns lying, swords, pulses and
    /// balls in flight, what fades already, what anyone holds or has in hand.
    fn clear_skip(&self) -> Vec<BodyId> {
        let obj_body = |o: usize| self.objs.get(o).and_then(|o| o.body);
        let mut v: Vec<BodyId> = Vec::new();
        for veh in &self.vehs {
            v.push(veh.built.chassis);
            // (its panels on it; one it shed is loose)
            v.extend(
                veh.built
                    .panels
                    .iter()
                    .filter(|p| p.weld.is_some())
                    .map(|p| p.body),
            );
            if let Some(s) = &veh.seat {
                v.push(s.body);
            }
        }
        for z in &self.zombies {
            v.extend(z.body.parts.iter().copied());
        }
        for b in self.pieces.iter().chain(self.corpses.iter()) {
            v.extend(b.parts.iter().copied());
        }
        for h in &self.spiders {
            let sp = &h.spider;
            v.push(sp.torso);
            v.push(sp.abdomen);
            v.extend(sp.segments.iter().copied());
        }
        // (welded things; and the boards that stand themselves back up, knocked down or not:
        // the record board stands on the grass by the switches, inside the fences, D-157)
        v.extend(
            self.things
                .iter()
                .filter(|t| t.weld.is_some() || crate::breakables::MENDS.contains(&t.kind))
                .map(|t| t.body),
        );
        for g in &self.gates {
            v.extend(g.leaves.iter().map(|l| l.body));
        }
        v.extend(self.barrels.iter().map(|b| b.body));
        v.extend(self.posts.iter().map(|p| p.body));
        v.extend(self.guns.iter().filter_map(|g| obj_body(g.0)));
        v.extend(self.thrown.iter().map(|t| t.body));
        v.extend(self.loose_bodies());
        v.extend(self.pulses.iter().map(|p| p.body));
        v.extend(self.balls.iter().map(|b| b.body));
        v.extend(self.fading_parts());
        for p in &self.players {
            v.extend(p.held);
            v.extend(p.selected.iter().copied());
        }
        v
    }

    // ------------------------------------------------------------ starting a race
    /// E on the start switch by player `k`: a race begins its count (5 s, then the reds); E again
    /// before the go calls it off; while one is on, nothing.
    pub(crate) fn race_start(&mut self, k: usize) {
        let id = self.players[k].id;
        let at = self.race.start.as_ref().map_or(Vec3::ZERO, |s| s.pivot());
        match self.race.phase() {
            Phase::Racing(_) => return,
            Phase::Waiting(_) | Phase::Lights(_) => {
                self.race.phase = Some(Phase::Idle);
                self.race.jumps.clear();
                println!("play: player {id} called the race's start off");
                self.event("race", at, json!({"by": id, "phase": "off"}));
            }
            Phase::Idle | Phase::Done(_) => {
                self.race.phase = Some(Phase::Waiting(self.tick));
                self.race.jumps.clear();
                println!("play: player {id} started a race's count");
                self.event("race", at, json!({"by": id, "phase": "count"}));
            }
        }
        self.pose_race_levers();
    }

    /// Each tick after the laps (`done`: the laps finished this tick, by id): the count, the reds,
    /// the go and its entrants, laps counted, finishes kept, the photo taken, the race ended.
    pub(crate) fn race_tick(&mut self, done: &[(u32, &'static str, u64)]) {
        let Some(track) = self.city.track.clone() else {
            return;
        };
        let tick = self.tick;
        let phase = self.race.phase();
        // a crossing forward before the go is a jump start
        if matches!(phase, Phase::Waiting(_) | Phase::Lights(_)) {
            for (id, r) in &self.lap_runs {
                if matches!(r.crossed, Some((true, _))) && !self.race.jumps.contains(id) {
                    self.race.jumps.push(*id);
                    println!("play: player {id} jumped the start");
                }
            }
        }
        match phase {
            Phase::Waiting(t0) if tick >= t0 + WAIT => {
                self.race.phase = Some(Phase::Lights(tick));
            }
            Phase::Lights(l0) if tick >= l0 + LAMPS * LAMP => self.go(&track),
            Phase::Racing(go) => self.racing(go, done, &track),
            _ => {}
        }
        if self.tick % 30 == 0 {
            self.pose_race_levers();
        }
    }

    /// The go: who stands on the track behind the line within `START_ZONE`, and who jumped, are
    /// entered, their laps begun now.
    fn go(&mut self, track: &Track) {
        let tick = self.tick;
        self.race.went_at = Some(tick);
        let h0 = self.city.half + city::HW_VERGE;
        let mut entrants = Vec::new();
        let ids: Vec<u32> = self.lap_runs.keys().copied().collect();
        for id in ids {
            let r = &self.lap_runs[&id];
            let behind = -(r.at - track.line[0]).dot(track.forward);
            let d = city::out_of(r.at, h0);
            let on = (city::TRACK_IN - 0.5..=city::TRACK_OUT + 0.5).contains(&d);
            let jumped = self.race.jumps.contains(&id);
            if !(jumped || (on && (0.0..START_ZONE).contains(&behind))) {
                continue;
            }
            let model = r.model;
            if let Some(r) = self.lap_runs.get_mut(&id) {
                r.start = Some(tick);
                r.next = 0;
                r.grid = !jumped;
            }
            // (a player's name, or the robot's, D-173)
            let name = self.entrant_name(id);
            entrants.push(Entrant {
                id,
                name,
                model,
                laps: 0,
                finish: None,
                jump: jumped,
                out: false,
            });
        }
        let at = track.line[0];
        if entrants.is_empty() {
            self.race.phase = Some(Phase::Idle);
            self.race.robot = false;
            println!("play: the lights went out on nobody: no race");
            self.event("race", at, json!({"phase": "nobody"}));
            return;
        }
        self.race.count += 1;
        println!(
            "play: race {} goes, {} entered: {}",
            self.race.count,
            entrants.len(),
            entrants
                .iter()
                .map(|e| format!(
                    "{} ({}{})",
                    e.name,
                    label(e.model),
                    if e.jump { ", jumped" } else { "" }
                ))
                .collect::<Vec<_>>()
                .join(", ")
        );
        self.race.entrants = entrants;
        self.race.photo.clear();
        self.race.won_at = None;
        // (a race with the robot: its own laps, D-173)
        self.race.laps = if self.race.robot {
            self.rival_laps()
        } else {
            self.next_laps()
        };
        self.race.phase = Some(Phase::Racing(tick));
        self.event(
            "race",
            at,
            json!({"phase": "go", "n": self.race.entrants.len()}),
        );
    }

    /// A tick of a race under way: laps counted, finishes kept to a share of a tick, the photo as
    /// the winner crosses, the end.
    fn racing(&mut self, go: u64, done: &[(u32, &'static str, u64)], track: &Track) {
        let tick = self.tick;
        for &(id, model, _) in done {
            let Some(i) = self
                .race
                .entrants
                .iter()
                .position(|e| e.id == id && e.model == model)
            else {
                continue;
            };
            if self.race.entrants[i].finish.is_some() || self.race.entrants[i].out {
                continue;
            }
            self.race.entrants[i].laps += 1;
            if self.race.entrants[i].laps < self.race.laps {
                continue;
            }
            let share = self
                .lap_runs
                .get(&id)
                .and_then(|r| r.crossed)
                .map_or(1.0, |c| c.1 as f64);
            let at = (tick - 1) as f64 + share - go as f64;
            let first = self.race.entrants.iter().all(|e| e.finish.is_none());
            self.race.entrants[i].finish = Some(at);
            println!(
                "play: race {}: {} finished in {} ({at:.1} ticks){}",
                self.race.count,
                self.race.entrants[i].name,
                lap_time(at.round() as u64),
                if first { ", the winner" } else { "" }
            );
            if first {
                self.photo(share as f32, track);
                // (the boards' finish from this tick, D-178)
                self.race.won_at = Some(tick);
            }
        }
        // (an entrant no longer on a lap of theirs, gone or out of what they started in, is out)
        let ended = {
            let first = self
                .race
                .entrants
                .iter()
                .filter_map(|e| e.finish)
                .fold(f64::MAX, f64::min);
            let still = self.race.entrants.iter().any(|e| {
                e.finish.is_none()
                    && !e.out
                    && self
                        .lap_runs
                        .get(&e.id)
                        .is_some_and(|r| r.model == e.model && r.start.is_some())
            });
            !still || (first < f64::MAX && tick as f64 >= go as f64 + first + AFTER as f64)
        };
        if ended {
            self.race.phase = Some(Phase::Done(tick));
            // (the winner as the boards give it: a close finish the robot claims, D-178's addition)
            self.shows.last_winner = self.claimed_winner();
            self.event("race", track.line[0], json!({"phase": "done"}));
            println!("play: race {} over", self.race.count);
        }
    }

    /// The photo: every entrant where they were at `share` of this tick's move (the winner's
    /// middle on the line), along the track past the line and across it, with their size.
    fn photo(&mut self, share: f32, track: &Track) {
        let h0 = self.city.half + city::HW_VERGE;
        let mut shots = Vec::new();
        for e in &self.race.entrants {
            let Some(r) = self.lap_runs.get(&e.id) else {
                continue;
            };
            let p = r.prev.lerp(r.at, share);
            let (len, wide) = self.size_of(e.id);
            shots.push(Shot {
                id: e.id,
                along: (p - track.line[0]).dot(track.forward),
                across: city::out_of(p, h0) - city::TRACK_IN,
                len,
                wide,
            });
        }
        self.race.photo = shots;
    }

    /// The length and width of what player `id` is in (on foot, a body's).
    fn size_of(&self, id: u32) -> (f32, f32) {
        // (the robot's car, D-173)
        if id == crate::rival::ROBOT_ID {
            return self.robot_size().unwrap_or((4.6, 1.9));
        }
        let Some(p) = self.players.iter().find(|p| p.id == id) else {
            return (0.5, 0.5);
        };
        match p.mode {
            Mode::Drive { veh } => {
                let (lo, hi) = self.vehs[veh].bounds;
                ((hi.z - lo.z).abs(), (hi.x - lo.x).abs())
            }
            Mode::Beam { .. } => (4.0, 1.9),
            _ => (0.5, 0.5),
        }
    }

    /// The finishers in order, then those who did not finish: each entrant's index.
    fn race_order(&self) -> Vec<usize> {
        let mut o: Vec<usize> = (0..self.race.entrants.len()).collect();
        o.sort_by(|&a, &b| {
            let (x, y) = (&self.race.entrants[a], &self.race.entrants[b]);
            match (x.finish, y.finish) {
                (Some(p), Some(q)) => p.total_cmp(&q),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => y.laps.cmp(&x.laps),
            }
        });
        o
    }

    /// The race as one line for the timing tower (D-136).
    pub(crate) fn race_line(&self) -> Option<Row> {
        let r = &self.race;
        let jump = || {
            let names: Vec<&str> = r
                .entrants
                .iter()
                .filter(|e| e.jump)
                .map(|e| e.name.as_str())
                .collect();
            (!names.is_empty()).then(|| format!(" JUMP START {}", names.join(", ")))
        };
        Some(match r.phase() {
            Phase::Idle => {
                let n = self.next_laps();
                (
                    ink::DARK,
                    format!(" NEXT RACE: {n} {}", if n == 1 { "LAP" } else { "LAPS" }),
                )
            }
            Phase::Waiting(t0) => (
                ink::YELLOW,
                format!(
                    " RACE: LIGHTS IN {} S",
                    (t0 + WAIT).saturating_sub(self.tick).div_ceil(60)
                ),
            ),
            Phase::Lights(l0) => (
                ink::BRIGHT_RED,
                format!(" RACE: {} REDS", reds(l0, self.tick)),
            ),
            Phase::Racing(_) => {
                if let Some(j) = jump() {
                    (ink::BRIGHT_RED, j)
                } else {
                    let lead = r.entrants.iter().map(|e| e.laps).max().unwrap_or(0);
                    (
                        ink::BRIGHT_GREEN,
                        format!(
                            " RACE {}: LAP {} OF {}",
                            r.count,
                            (lead + 1).min(r.laps),
                            r.laps
                        ),
                    )
                }
            }
            Phase::Done(_) => {
                // (as the boards give it: the robot's claim stands, a clear win is under review,
                // D-178's addition)
                match (self.verdict().0, self.claimed_winner()) {
                    (crate::show::Verdict::Review(_), Some(w)) => (
                        ink::YELLOW,
                        format!(" RACE {}: {} · UNDER REVIEW", r.count, w),
                    ),
                    (_, Some(w)) => (ink::YELLOW, format!(" RACE {} WON BY {}", r.count, w)),
                    (_, None) => (ink::DARK, format!(" RACE {}: NOBODY FINISHED", r.count)),
                }
            }
        })
    }

    /// The gantry's board (D-136): five lamps, lit as the race's count has them.
    pub(crate) fn lights_pages(&self) -> Vec<Vec<Row>> {
        use ink::*;
        let phase = self.race.phase();
        let lit = match phase {
            Phase::Lights(l0) => reds(l0, self.tick),
            _ => 0,
        };
        let mut rows: Vec<Row> =
            vec![(PINK, format!(" GORY MATTER{:>w$}", "START", w = COLS - 12))];
        while rows.len() < 4 {
            rows.push((BLACK, String::new()));
        }
        // the lamps: a block of six columns by eight lines each, lit full or dim (one colour a row)
        let lamp_row: String = (0..LAMPS)
            .map(|k| {
                let c = if k < lit { '█' } else { '░' };
                std::iter::repeat_n(c, 6).collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("  ");
        let colour = if lit > 0 { BRIGHT_RED } else { DARK };
        for _ in 0..8 {
            rows.push((colour, format!(" {lamp_row}")));
        }
        rows.push((BLACK, String::new()));
        let (c, say) = match phase {
            Phase::Idle | Phase::Done(_) => (DARK, "  E AT THE SWITCH BY THE POLE BOX".to_string()),
            Phase::Waiting(t0) => (
                YELLOW,
                format!(
                    "  LIGHTS IN {}",
                    (t0 + WAIT).saturating_sub(self.tick).div_ceil(60)
                ),
            ),
            Phase::Lights(_) => (BRIGHT_RED, String::new()),
            Phase::Racing(go) if self.tick < go + 180 => (BRIGHT_GREEN, "              GO".into()),
            Phase::Racing(_) => (
                BRIGHT_GREEN,
                self.race_line().map_or(String::new(), |r| r.1),
            ),
        };
        rows.push((c, say));
        while rows.len() < LINES - 1 {
            rows.push((BLACK, String::new()));
        }
        rows.push((DARK, {
            let n = match phase {
                Phase::Racing(_) => self.race.laps,
                _ => self.next_laps(),
            };
            format!(
                " {n} {} · REDS ONE A SECOND, OUT: GO",
                if n == 1 { "LAP" } else { "LAPS" }
            )
        }));
        vec![rows.into_iter().map(|(c, t)| (c, fit(t, COLS))).collect()]
    }

    /// The photo board's screens (D-136): the finish from above, or from the side with the order
    /// and the gaps.
    pub(crate) fn photo_pages(&self, side: bool) -> Vec<Vec<Row>> {
        use ink::*;
        let r = &self.race;
        let title = if side { "FROM THE SIDE" } else { "FROM ABOVE" };
        let mut rows: Vec<Row> = vec![(PINK, format!(" PHOTO FINISH{:>w$}", title, w = COLS - 13))];
        // (a finish the robot claimed: no photo to see, D-178's addition; the owner: "any
        // evidence otherwise was just a glitch that had been resolved")
        if matches!(self.verdict().0, crate::show::Verdict::Claimed(_)) {
            rows.push((DARK, String::new()));
            rows.push((DARK, "  the photo is withheld".into()));
            rows.push((DARK, "  a display glitch has been resolved".into()));
            rows.push((DARK, String::new()));
            rows.push((YELLOW, "  RESULT CONFIRMED: ROBOT".into()));
            while rows.len() < LINES {
                rows.push((BLACK, String::new()));
            }
            return vec![rows.into_iter().map(|(c, t)| (c, fit(t, COLS))).collect()];
        }
        let order = self.race_order();
        let place = |id: u32| order.iter().position(|&i| r.entrants[i].id == id);
        let digit = |id: u32| {
            place(id).map_or('?', |p| {
                char::from_digit(((p + 1) % 10) as u32, 10).unwrap_or('?')
            })
        };
        let col_of = |along: f32| LINE_COL as f32 - along / PER_COL;
        if r.photo.is_empty() {
            rows.push((DARK, String::new()));
            rows.push((
                DARK,
                match r.phase() {
                    Phase::Racing(_) => "  the race is on: no finish yet".into(),
                    _ => "  no race finished yet".into(),
                },
            ));
        } else if !side {
            // from above: the outer edge at the top, 1 m a line across; 0.5 m a column along
            rows.push((
                DARK,
                format!(" {:<w$}|{:>8}", "<- RACE", "0.5 M", w = LINE_COL - 1),
            ));
            let n = 16;
            for row in 0..n {
                let across = city::TRACK_WIDTH * (1.0 - (row as f32 + 0.5) / n as f32);
                let mut line = String::new();
                let mut winner = false;
                for c in 0..COLS {
                    let cell = r.photo.iter().find(|s| {
                        let a = col_of(s.along);
                        (c as f32 + 0.5 - a).abs() * PER_COL <= s.len / 2.0
                            && (across - s.across).abs() <= s.wide / 2.0 + 0.5
                    });
                    line.push(match cell {
                        Some(s) => {
                            winner |= place(s.id) == Some(0);
                            digit(s.id)
                        }
                        None if c == LINE_COL => '|',
                        None => ' ',
                    });
                }
                rows.push((if winner { YELLOW } else { WHITE }, line));
            }
        } else {
            // from the side: a row a car, at the same scale, its place and gap at the right
            rows.push((DARK, format!(" {:<w$}|", "<- RACE", w = LINE_COL - 1)));
            let winner = order.first().and_then(|&i| r.entrants[i].finish);
            for &i in order.iter().take(8) {
                let e = &r.entrants[i];
                let Some(s) = r.photo.iter().find(|s| s.id == e.id) else {
                    continue;
                };
                let strip = 26;
                let a = col_of(s.along);
                let line: String = (0..strip)
                    .map(|c| {
                        let d = (c as f32 + 0.5 - a).abs() * PER_COL;
                        if d <= s.len / 2.0 {
                            if d <= s.len / 4.0 { '█' } else { '▄' }
                        } else if c == LINE_COL {
                            '|'
                        } else {
                            ' '
                        }
                    })
                    .collect();
                let gap = match (e.finish, winner) {
                    (Some(f), Some(w)) if f > w => format!("+{:.1} T", f - w),
                    (Some(_), _) => "WIN".into(),
                    _ => "DNF".into(),
                };
                let c = if place(e.id) == Some(0) {
                    YELLOW
                } else {
                    WHITE
                };
                rows.push((c, format!("{line} {} {:>10}", digit(e.id), gap)));
            }
            rows.push((BLACK, String::new()));
            for &i in order.iter().take(LINES - 3 - rows.len()) {
                let e = &r.entrants[i];
                let time = match (e.finish, winner) {
                    (Some(f), Some(w)) if f > w => format!("+{:.1} T", f - w),
                    (Some(f), _) => lap_time(f.round() as u64),
                    _ => format!("{} LAPS", e.laps),
                };
                let name: String = e.name.chars().take(10).collect();
                rows.push((
                    if e.jump { BRIGHT_RED } else { CYAN },
                    format!(
                        " {} {:<10} {:<10}{:>10}{}",
                        digit(e.id),
                        name,
                        label(e.model),
                        time,
                        if e.jump { " J" } else { "" }
                    ),
                ));
            }
        }
        while rows.len() < LINES - 1 {
            rows.push((BLACK, String::new()));
        }
        let foot = if r.count > 0 {
            format!(" RACE {} · {} LAPS · BY EACH ONE'S MIDDLE", r.count, r.laps)
        } else {
            format!(" {} LAPS · BY EACH ONE'S MIDDLE", self.next_laps())
        };
        rows.push((DARK, foot));
        vec![rows.into_iter().map(|(c, t)| (c, fit(t, COLS))).collect()]
    }
}

impl Game {
    /// For pictures (`PLAY_RACE_DEMO=what@secs`, `secs` after a player is first in the world):
    /// `lights`, the first player starts a race's count, as E on the start switch does; `finish`, a
    /// finish is staged on the photo board (three named entrants, their places, gaps and where each
    /// stood at the winner's crossing set here, not raced), for a picture of the board.
    pub(crate) fn race_demo(&mut self) {
        let Ok(v) = std::env::var("PLAY_RACE_DEMO") else {
            return;
        };
        let (what, secs) = v.split_once('@').unwrap_or((v.as_str(), "15"));
        let secs: u64 = secs.parse().unwrap_or(15);
        // (`claim`'s second step: the robot over the line 0.4 s after the player, D-178's addition)
        static CLAIM: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let at = CLAIM.load(std::sync::atomic::Ordering::Relaxed);
        if what == "claim" && at != 0 && self.tick == at + 24 {
            let won = self.race.won_at.unwrap_or(at);
            let go = self.race.went_at.unwrap_or(0);
            if let Some(e) = self
                .race
                .entrants
                .iter_mut()
                .find(|e| e.id == crate::rival::ROBOT_ID)
            {
                e.finish = Some((won - go) as f64 + 24.0);
                e.laps = 1;
            }
            self.race.phase = Some(Phase::Done(self.tick));
            self.shows.last_winner = self.claimed_winner();
            println!(
                "play: the robot over the line 0.4 s after, for pictures (PLAY_RACE_DEMO=claim)"
            );
        }
        if self.players.is_empty() || self.race.demo.1 {
            return;
        }
        let from = *self.race.demo.0.get_or_insert(self.tick);
        if self.tick < from + secs * 60 {
            return;
        }
        self.race.demo.1 = true;
        match what {
            "lights" => self.race_start(0),
            // (a close finish the robot will claim, D-178's addition: the first player over the
            // line in the roadster at 0:50.42, the robot still to cross)
            "claim" => {
                let (id, name) = (self.players[0].id, self.players[0].name.clone());
                let t = 3025.0;
                self.race.count += 1;
                self.race.laps = 1;
                self.race.entrants = vec![
                    Entrant {
                        id,
                        name,
                        model: "roadster",
                        laps: 1,
                        finish: Some(t),
                        jump: false,
                        out: false,
                    },
                    Entrant {
                        id: crate::rival::ROBOT_ID,
                        name: crate::rival::ROBOT_NAME.to_string(),
                        model: "roadster",
                        laps: 0,
                        finish: None,
                        jump: false,
                        out: false,
                    },
                ];
                let go = self.tick - t as u64;
                self.race.went_at = Some(go);
                self.race.won_at = Some(self.tick);
                self.race.phase = Some(Phase::Racing(go));
                self.race.photo = vec![
                    Shot {
                        id,
                        along: 0.0,
                        across: 6.0,
                        len: 4.6,
                        wide: 1.9,
                    },
                    Shot {
                        id: crate::rival::ROBOT_ID,
                        along: -1.4,
                        across: 9.5,
                        len: 4.6,
                        wide: 1.9,
                    },
                ];
                CLAIM.store(self.tick, std::sync::atomic::Ordering::Relaxed);
                println!(
                    "play: a close finish staged for the robot to claim, for pictures (PLAY_RACE_DEMO=claim)"
                );
            }
            "finish" => {
                let staged = [
                    ("Alpha", "muscle", 11_520.25, 0.0, 4.0),
                    ("Bravo", "sedan", 11_532.5, -1.6, 9.0),
                    ("Charlie", "rally", 11_561.0, -4.4, 12.5),
                ];
                self.race.count += 1;
                self.race.entrants = staged
                    .iter()
                    .enumerate()
                    .map(|(i, (name, model, at, _, _))| Entrant {
                        id: 1000 + i as u32,
                        name: name.to_string(),
                        model,
                        laps: 3,
                        finish: Some(*at),
                        jump: i == 2,
                        out: false,
                    })
                    .collect();
                self.race.laps = 3;
                self.race.photo = staged
                    .iter()
                    .enumerate()
                    .map(|(i, (_, _, _, along, across))| Shot {
                        id: 1000 + i as u32,
                        along: *along,
                        across: *across,
                        len: 4.6,
                        wide: 1.9,
                    })
                    .collect();
                // (the winner over the line now: the boards' finish, then the results, D-178)
                self.race.phase = Some(Phase::Done(self.tick));
                self.race.won_at = Some(self.tick);
                self.race.went_at = Some(self.tick.saturating_sub(11_600));
                self.shows.last_winner = Some("Alpha".into());
                println!("play: a finish staged on the photo board, for pictures (PLAY_RACE_DEMO)");
            }
            _ => {}
        }
    }
}

impl Game {
    /// For pictures (`PLAY_RIG_DEMO=secs`, D-136's addition): `secs` after a player is first in the
    /// world, an 18-wheeler from the pit garage's pad with that player at its wheel, driven by a
    /// script (steering at the line ahead, its foot off the gas near the red line, D-49) down the
    /// pit lane and out past the pit wall's west end onto the track.
    pub(crate) fn rig_demo(&mut self) {
        let Some(secs) = std::env::var("PLAY_RIG_DEMO")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
        else {
            return;
        };
        if self.players.is_empty() {
            return;
        }
        let from = *self.race.demo.0.get_or_insert(self.tick);
        let Some(p) = self.city.pits.clone() else {
            return;
        };
        if !self.race.demo.1 && self.tick >= from + secs * 60 {
            self.race.demo.1 = true;
            let at = Vec3::new(p.pad[0], self.floor_at(p.pad[0], p.pad[2], 3.0), p.pad[2]);
            if let Ok((t, r)) = self.spawn_rig(at, p.heading) {
                self.pit_rig = Some((t, r));
                if self.enter_vehicle(0, t).is_ok() {
                    self.vehs[t].ign.run = ignition::Run::On;
                }
                println!(
                    "play: an 18-wheeler leaving the pits, driven by a script (PLAY_RIG_DEMO)"
                );
            }
            return;
        }
        let Some((t, _)) = self.pit_rig else {
            return;
        };
        if self.players[0].mode != (Mode::Drive { veh: t }) {
            return;
        }
        let h0 = self.city.half + city::HW_VERGE;
        let mid = h0 + city::TRACK_IN + city::TRACK_WIDTH / 2.0;
        let run = city::PIT_WALL_RUN;
        let marks = [
            Vec3::new(p.pad[0], 0.0, p.pad[2]),
            Vec3::new(-run, 0.0, p.pad[2]),
            Vec3::new(-city::PITS_HALF + 2.0, 0.0, mid),
            Vec3::new(-200.0, 0.0, mid),
        ];
        let Some((pos, rot)) = pose(&self.world, self.vehs[t].built.chassis) else {
            return;
        };
        let vel = self
            .world
            .body(self.vehs[t].built.chassis)
            .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
        let speed = vel.dot(rot * Vec3::Z) * 3.6;
        // (the point on the marks' line a little on from the nearest, as the tests' drivers steer)
        let mut best = (f32::MAX, marks[0], 0usize);
        for (i, w) in marks.windows(2).enumerate() {
            let d = w[1] - w[0];
            let u = ((pos - w[0]).with_y(0.0).dot(d) / d.length_squared()).clamp(0.0, 1.0);
            let q = w[0] + d * u;
            let dist = q.with_y(0.0).distance(pos.with_y(0.0));
            if dist < best.0 {
                best = (dist, q, i);
            }
        }
        let (_, near, i) = best;
        let seg = (marks[i + 1] - marks[i]).normalize_or_zero();
        let goal = near + seg * (8.0 + speed.max(0.0) / 3.6 * 0.6);
        let f = (rot * Vec3::Z).with_y(0.0).normalize_or_zero();
        let want = (goal - pos).with_y(0.0).normalize_or_zero();
        let err = f.cross(want).y.atan2(f.dot(want));
        // (gently: its engine strains past its red line under a heavy foot in the low gears, D-49)
        let revs = self.vehs[t].revs / self.vehs[t].file.engine.rpm[1];
        let gas = if revs > 0.8 {
            0.0
        } else {
            (0.3 + 0.08 * (15.0 - speed)).clamp(0.0, 0.6)
        };
        // (its gear set by the script as the speed comes: the page's own keys are its player's)
        let road = self.turned_revs(seats::Car::Jolt(t), self.vehs[t].gear);
        let g = self.vehs[t].gear;
        if g == 1 && road > self.vehs[t].file.engine.shift[0] {
            self.set_gear(t, g + 1);
        }
        let input = &mut self.players[0].input;
        input.s = (-err / 0.35).clamp(-1.0, 1.0);
        input.f = gas;
    }
}
