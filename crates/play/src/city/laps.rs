//! The race track's boards (D-135; the owner, on the sandbox plan's fifth question, D-124:
//! "records, leader board"): a leaderboard beside the start line, showing the fastest laps, and
//! a timing tower across the track from it, showing the laps under way and the last one set.
//! What they show is the game's (`play::laps`, `play::screen`'s laps and timing feeds); here,
//! where they stand.
//!
//! - **The leaderboard** (`things/leaderboard.toml`, `Thing::LapBoard`): built as the billboard
//!   downtown is (D-126), a 7 m frame on two steel posts with a screen of 40 by 20 characters,
//!   `BOARD_PAST` m past the line (before it since the line moved west past the footbridge, D-136's
//!   second addition), its face to the east: to the cars coming down the straight and to the grid.
//!   It stood on the grass inside the straight; since the pits moved inside (D-140) their lane's way
//!   out runs there, and it stands across the track in the middle of the gravel.
//! - **The timing tower** (`things/timing-tower.toml`, `Thing::TimingTower`): a steel column with
//!   a smaller screen on top, `TOWER_ALONG` m along the straight from its middle and `TOWER_OUT` m
//!   out past the closing wall's line, beside race control in the stand's bay outside the track,
//!   its screen to the track (there in D-136's bay; across the track on the gravel while race
//!   control stood under the highway's bridge, D-140; back in the bay since D-140's third
//!   addition).
//! - **The record board** (D-157, `things/record-board.toml`, `Thing::RecordBoard`): a smaller
//!   board of each car's record, `RECORD_BEHIND` m behind the start switch on the paving inside
//!   the straight, its face to the switch, so whoever stands there to start a race reads it. Its
//!   screen is the last of all, and the game makes it at the end of the first step.
//! - Each is a thing that moves and breaks (D-102): one body welded to the ground at its foot, a
//!   light out in front of its screen (baked in the town until it falls, as the billboard's), its
//!   screen a sign of state `screen` the page draws from the server's rows, shot out by a round;
//!   knocked down or shot out, each (and the race's gantry and photo board) is stood up again whole
//!   a minute later, once its place is clear (D-157's addition, `play::breakables::MENDS`).
//!
//! Their parts stand among the town's things (after the dealership's and the corner building's,
//! before the hospital and the places whose parts are counted from the end of the list), lifted
//! out with the other things; the game makes them at the first step after everything else, the
//! helicopter included (`Game::make_lap_boards`), so every body made before them is made as it
//! was. Nothing here draws from the town's random numbers.

use super::billboard::SCREEN_COLOR;
use super::track::{EDGE_IN, START_ALONG, TRACK_IN, TRACK_OUT, TRACK_WIDTH, WALL_OUT};
use super::*;

/// The leaderboard's place past the line, the race's way (m), and its frame's numbers (as
/// `things/leaderboard.toml`'s: the frame's depth, its bottom's height and its height) and its
/// screen's size (m, 4:3).
const BOARD_PAST: f32 = -6.0;
const BOARD_FRAME: [f32; 3] = [0.7, 4.6, 5.4];
const BOARD_SCREEN: [f32; 2] = [6.4, 4.8];
/// The timing tower's place along the straight from its middle, the race's way, and out past the
/// closing wall's line (m), its frame (as `things/timing-tower.toml`'s) and its screen.
const TOWER_ALONG: f32 = 11.4;
const TOWER_OUT: f32 = 11.2;
const TOWER_FRAME: [f32; 3] = [0.6, 6.0, 4.0];
const TOWER_SCREEN: [f32; 2] = [4.8, 3.6];
/// The start lights' gantry (D-136): its place past the line (m), its board's frame and screen
/// (as `things/start-gantry.toml`'s).
const GANTRY_PAST: f32 = 2.0;
const GANTRY_FRAME: [f32; 3] = [0.5, 6.8, 4.0];
const GANTRY_SCREEN: [f32; 2] = [4.8, 3.6];
/// Its low screens on its legs (D-136's addition): each one's place to the right of the middle
/// looking at it (m), its middle's height, its width and height, and the depth of the box it is
/// on (as `things/start-gantry.toml`'s `lights_l` and `lights_r`).
const GANTRY_LOW: [[f32; 5]; 2] = [[-9.0, 1.4, 0.8, 0.6, 0.5], [9.0, 1.4, 0.8, 0.6, 0.5]];
/// The photo finish's board by race control (D-136): its place along the straight from its
/// middle (it stayed when the line moved, D-136's second addition) and out past the closing wall's
/// line (m: before race control in the stand's bay, its screens to the track, as in D-136's bay and
/// again since D-140's third addition), its frame, each screen, how far apart their middles are (as
/// `things/photo-board.toml`'s).
const PHOTO_ALONG: f32 = 1.0;
const PHOTO_OUT: f32 = 7.9;
const PHOTO_FRAME: [f32; 3] = [0.5, 3.0, 4.0];
const PHOTO_SCREEN: [f32; 2] = [4.8, 3.6];
const PHOTO_APART: f32 = 5.3;
/// The lap records' small board (D-157, `things/record-board.toml`): how far along the straight
/// the pole box's middle is (the start switch stands beside it, `play::race`: `START_ALONG` less
/// the grid's first box's 1 m, 6 m back and half its 3.7 m), how far in from the track's inner edge
/// the switch stands, how far behind the switch the board stands, its frame and its screen.
pub const POLE_ALONG: f32 = START_ALONG - 1.0 - 6.0 - 1.85;
pub const SWITCH_IN: f32 = 0.7;
const RECORD_BEHIND: f32 = 4.0;
const RECORD_FRAME: [f32; 3] = [0.4, 2.2, 3.0];
const RECORD_SCREEN: [f32; 2] = [3.2, 2.4];
/// A screen's face stands this far off its frame's.
const GLASS: f32 = 0.02;

/// A board as made: its kind, where it is held (its foot on the ground), its screen's middle and
/// the way it faces, and its screen's number among the game's.
#[derive(Clone, Debug)]
#[cfg_attr(not(test), allow(dead_code))]
pub struct LapBoard {
    pub kind: Thing,
    pub anchor: Vec3,
    pub screen: Vec3,
    pub out: Vec3,
    pub number: usize,
}

impl Gen {
    /// The leaderboard and the timing tower by the start line (see the module's note).
    pub(super) fn lap_boards(&mut self) {
        let h0 = self.c.half + HW_VERGE;
        let (n, way) = track::start_side();
        let along = |past: f32, d: f32| n * (h0 + d) + way * (START_ALONG + past);
        let boards = [
            (
                Thing::LapBoard,
                along(BOARD_PAST, (TRACK_OUT + EDGE_IN) / 2.0),
                -way,
                BOARD_FRAME,
                BOARD_SCREEN,
                4.5,
            ),
            (
                Thing::TimingTower,
                n * (h0 + EDGE_IN + TOWER_OUT) + way * TOWER_ALONG,
                -n,
                TOWER_FRAME,
                TOWER_SCREEN,
                3.0,
            ),
        ];
        for (kind, anchor, out, frame, screen, halo) in boards {
            let made = self.screen_board(kind, anchor, out, frame, screen, halo, &[0.0], &[]);
            let (face, number) = made[0];
            self.c.lap_boards.push(LapBoard {
                kind,
                anchor,
                screen: face,
                out,
                number,
            });
        }
        // the race's (D-136): the start lights' gantry over the line, its board to the grid; the
        // photo finish's board before race control, its two screens to the track
        let gantry = n * (h0 + TRACK_IN + TRACK_WIDTH / 2.0) + way * (START_ALONG + GANTRY_PAST);
        let photo = n * (h0 + EDGE_IN + PHOTO_OUT) + way * PHOTO_ALONG;
        let race = [
            (
                Thing::StartGantry,
                gantry,
                -way,
                GANTRY_FRAME,
                GANTRY_SCREEN,
                2.0,
                vec![0.0],
            ),
            (
                Thing::PhotoBoard,
                photo,
                -n,
                PHOTO_FRAME,
                PHOTO_SCREEN,
                2.5,
                vec![-PHOTO_APART / 2.0, PHOTO_APART / 2.0],
            ),
        ];
        for (kind, anchor, out, frame, screen, halo, across) in race {
            // (the gantry's start lights again low on its two legs, at a driver's eyes, for those
            // whose roof hides the board, D-136's addition; the owner: "let's add starting lights
            // down the poles of the big screen above the track (some cars can't see the big board
            // through the roof)")
            let low: &[[f32; 5]] = if kind == Thing::StartGantry {
                &GANTRY_LOW
            } else {
                &[]
            };
            for (face, number) in
                self.screen_board(kind, anchor, out, frame, screen, halo, &across, low)
            {
                self.c.race_boards.push(LapBoard {
                    kind,
                    anchor,
                    screen: face,
                    out,
                    number,
                });
            }
        }
        // the lap records' small board behind the start switch, its face to it and to whoever
        // stands there to start a race (D-157; the owner asked for the switches to be the place he
        // stands): on the paving behind the switch's board, clear over it
        let at = n * (h0 + TRACK_IN - SWITCH_IN - RECORD_BEHIND) + way * POLE_ALONG;
        let made = self.screen_board(
            Thing::RecordBoard,
            at,
            n,
            RECORD_FRAME,
            RECORD_SCREEN,
            2.0,
            &[0.0],
            &[],
        );
        let (face, number) = made[0];
        self.c.record_board = Some(LapBoard {
            kind: Thing::RecordBoard,
            anchor: at,
            screen: face,
            out: n,
            number,
        });
    }

    /// A thing of `kind` held at `anchor` facing `out`, with a screen for each of `across` (m to
    /// its right, looking at it, of its frame's middle; `frame` its depth, its bottom's height and
    /// its height; `screen` each one's width and height), its glow and its light: each screen's
    /// face and number.
    #[allow(clippy::too_many_arguments)]
    fn screen_board(
        &mut self,
        kind: Thing,
        anchor: Vec3,
        out: Vec3,
        [depth, y0, high]: [f32; 3],
        [w, h]: [f32; 2],
        halo: f32,
        across: &[f32],
        low: &[[f32; 5]],
    ) -> Vec<(Vec3, usize)> {
        let turn = Quat::from_rotation_y(out.x.atan2(out.z));
        let start = self.mark();
        self.place(kind.file(), anchor, turn, &[], None, None);
        let side = turn * Vec3::X;
        let mut made = Vec::new();
        let screens = across
            .iter()
            .map(|&a| [a, y0 + high / 2.0, w, h, depth])
            .chain(low.iter().copied());
        for [a, y, w, h, depth] in screens {
            // the screen, a sign the page draws from the server's rows, its face off the frame's
            let face = anchor + side * a + out * (depth / 2.0 + GLASS) + Vec3::Y * y;
            let number = self.c.signs.iter().filter(|s| s.screen.is_some()).count();
            self.c.signs.push(Sign {
                x: face.x,
                y: face.y,
                z: face.z,
                nx: out.x,
                nz: out.z,
                w,
                h,
                text: String::new(),
                color: SCREEN_COLOR.into(),
                state: "screen".into(),
                ch: STEADY,
                sub: String::new(),
                screen: Some(number),
            });
            made.push((face, number));
        }
        // its glow off its face and its light out in front of it, down onto the ground before
        // it, as the billboard's (D-126)
        let mid = anchor + out * (depth / 2.0 + GLASS) + Vec3::Y * (y0 + high / 2.0);
        let dim = rgb(SCREEN_COLOR).map(|c| c * 0.45);
        let hp = mid + out * 0.5;
        self.halo(hp.x, hp.y, hp.z, dim, halo, STEADY);
        let l = mid + out * 1.6 - Vec3::Y * 0.6;
        let dir = (out - Vec3::Y * 0.7).normalize();
        self.light(
            l.x,
            l.y,
            l.z,
            SCREEN_COLOR,
            1.6,
            16.0,
            STEADY,
            Lo {
                dir: Some(dir.into()),
                co: 0.1,
                ci: 0.6,
                halo: Some(0.0),
                ..Lo::default()
            },
        );
        self.thing(start, kind, Some(anchor));
        made
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// In every town the tests build: the leaderboard on the gravel outside the north straight
    /// before the line, facing the race coming to it, and the timing tower in the stand's bay by
    /// race control, facing the track; a thing with one screen, one light and one halo, its screen the next after the
    /// billboard's; their boxes off the track, short of the sound wall and the closing wall.
    #[test]
    fn the_lap_boards_stand_by_the_start_line() {
        for seed in [1987, 7, 42] {
            let c = generate(seed);
            let tr = c.track.as_ref().expect("the track");
            let h0 = c.half + HW_VERGE;
            assert_eq!(c.lap_boards.len(), 2, "seed {seed}");
            let first = usize::from(c.billboard.is_some());
            for (i, b) in c.lap_boards.iter().enumerate() {
                let t = c
                    .things
                    .iter()
                    .find(|t| t.kind == b.kind)
                    .unwrap_or_else(|| panic!("seed {seed}: no {}", b.kind.name()));
                assert_eq!(t.anchor, Some(b.anchor));
                assert!(!t.last, "made with the places made last");
                assert_eq!(t.made.signs.1 - t.made.signs.0, 1);
                assert_eq!(t.made.lights.1 - t.made.lights.0, 1);
                let s = &c.signs[t.made.signs.0];
                assert_eq!((s.state.as_str(), s.screen), ("screen", Some(first + i)));
                assert_eq!(b.number, first + i);
                // before the line (moved west past the footbridge, D-136's second addition); the
                // leaderboard facing back up the straight, the timing tower in the stand's bay
                // facing the track (D-136, D-140's third addition)
                assert!((b.anchor - tr.line[0]).dot(tr.forward) < 0.0, "seed {seed}");
                let (n, _) = track::start_side();
                if b.kind == Thing::LapBoard {
                    assert!(b.out.dot(tr.forward) < -0.999, "seed {seed}");
                } else {
                    assert!(b.out.dot(n) < -0.999, "seed {seed}");
                }
                // where it stands across the ring, and its parts there
                let d = b.anchor.z - h0;
                // (the leaderboard on the gravel across the track, D-140; the timing tower in the
                // stand's bay by race control since D-140's third addition, as in D-136's)
                let (lo, hi) = if b.kind == Thing::LapBoard {
                    (TRACK_OUT, EDGE_IN)
                } else {
                    (EDGE_IN, EDGE_IN + track::BAY_DEEP)
                };
                for p in &c.parts[t.made.parts.0..t.made.parts.1] {
                    let o = raised::aabb(p).expect("a box");
                    assert!(
                        o[2] - h0 > lo + 0.5 && o[5] - h0 < hi - 0.5,
                        "seed {seed}: the {}'s {o:?} out of {lo}..{hi} ({d})",
                        b.kind.name()
                    );
                }
                println!(
                    "LAP BOARD seed {seed}: the {} held at ({:.1}, {:.1}), {:.1} m out of the highway's inner edge, {:.1} m past the line; its screen {} at ({:.1}, {:.1}, {:.1})",
                    b.kind.name(),
                    b.anchor.x,
                    b.anchor.z,
                    d,
                    (b.anchor - tr.line[0]).dot(tr.forward),
                    b.number,
                    b.screen.x,
                    b.screen.y,
                    b.screen.z
                );
            }
        }
    }

    /// In every town the tests build: the record board (D-157) behind the start switch, beside
    /// the pole box, its face to the switch and the track; a thing with one screen, the last of
    /// all the town's screens, one light; its boxes on the paving between the sound wall and the
    /// switch, clear of the track.
    #[test]
    fn the_record_board_faces_the_start_switch() {
        for seed in [1987, 7, 42] {
            let c = generate(seed);
            let tr = c.track.as_ref().expect("the track");
            let h0 = c.half + HW_VERGE;
            let b = c.record_board.as_ref().expect("the record board");
            let (n, _) = track::start_side();
            let (pole, _) = tr.grid[0];
            assert!(
                (b.anchor.x - pole.x).abs() < 0.01,
                "seed {seed}: beside the pole box"
            );
            assert!((b.anchor.z - (h0 + TRACK_IN - SWITCH_IN - RECORD_BEHIND)).abs() < 0.01);
            assert!(
                b.out.dot(n) > 0.999 && b.out.dot(Vec3::Z) > 0.999,
                "facing the switch"
            );
            let screens = c.signs.iter().filter(|s| s.screen.is_some()).count();
            assert_eq!(b.number, screens - 1, "seed {seed}: its screen the last");
            let t = c
                .things
                .iter()
                .find(|t| t.kind == Thing::RecordBoard)
                .expect("its thing");
            assert_eq!(t.anchor, Some(b.anchor));
            assert_eq!(t.made.signs.1 - t.made.signs.0, 1);
            assert_eq!(t.made.lights.1 - t.made.lights.0, 1);
            for p in &c.parts[t.made.parts.0..t.made.parts.1] {
                let o = raised::aabb(p).expect("a box");
                assert!(
                    o[2] - h0 > WALL_OUT + 0.5 && o[5] - h0 < TRACK_IN - SWITCH_IN - 0.3,
                    "seed {seed}: the record board's {o:?}"
                );
            }
            println!(
                "RECORD BOARD seed {seed}: held at ({:.2}, {:.2}), its screen {} at ({:.2}, {:.2}, {:.2}); the pole box at ({:.2}, {:.2})",
                b.anchor.x,
                b.anchor.z,
                b.number,
                b.screen.x,
                b.screen.y,
                b.screen.z,
                pole.x,
                pole.z
            );
        }
    }
}
