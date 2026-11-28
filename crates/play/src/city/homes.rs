//! Where the vehicles that left the car lot stand (D-131; the owner, 2026-11-07: "let's move the
//! school bus and plow and police car out of the dealership lot, only cars that you might find at
//! a dealership / they can be placed around town, one bus, one plow, some police cars surrounding
//! a bldg / yeah let's put the beamer and the challenger in the show room for now").
//!
//! - **The showroom's two**: the sports saloon (his "beamer") and the muscle car (his
//!   "challenger") on the dealership's showroom floor (`dealer.rs`), either side of the pad, each
//!   turned toward the door to drive out of it.
//! - **The bus** at a bus stop's kerb (D-116's stops), facing the way the kerb's traffic goes, its
//!   door to the stop: the first of the town's stops whose kerb is clear of everything parked or
//!   left in the road, the ramps, the place you start and the open spot's ground north of the
//!   middle block where play's tests build; none clear, the kerb of the cross street behind the
//!   corner building.
//! - **The plow** (the dually, D-53) in the freight yard inside its north gate, facing out of it,
//!   where a yard would keep it for the winter roads.
//! - **The police**: up to four cars pulled up at angles in the kerb lane along the street fronts of
//!   the town's tallest building round the middle block (seed 1987's is the 79 m tower across the
//!   cross street north of the hospital), as if something were going on inside; each clear of the
//!   cars, wrecks, crates, ramps and raised places already there, of the bus, of the street you
//!   start in and of the manholes. The first is made in the turn the lot's police car was made in
//!   (`Home::late` false), the rest at the first step after everything else.
//! - **The monster truck** (D-132) on the race track's grass inside its north gate, between the
//!   gate's road and the start's grid, facing the way the race runs: made at the first step after
//!   the track (`Game::make_track_homes`), on its grass.
//! - **The dump truck** (D-133) in the freight yard between its two sheds by the north gate, nosed
//!   south into the yard, its bed to the fence: where a yard keeps its works truck. It is no lot
//!   car: it is made at the first step after the race track and the monster truck, last of all
//!   (`Home::late`, and `HomeKind::Dump` waits for `dump::make_dump`), so every body made before it
//!   is made as it was.
//! - **The helicopter** (D-134) on a helipad on the open ground north of the town, east of the
//!   street you start in, its nose to the town: made at the first step after the dump truck, last
//!   of all (`heli::make_heli`), its pad paint that is drawn and never a body.
//! - **The lowrider** (D-141) at the kerb of the cross street in front of the corner building, by
//!   the restaurant's door, facing east with its right side to the kerb: the first of a few places
//!   along the building's front that is clear (`LOWRIDER_XS`; seed 1987's town has it at the first,
//!   (−9.0, −34.4)). It is made at the first step after
//!   everything else, the lap boards included (`lowrider::make_lowrider`), and its home is the last,
//!   so no other home's index or place moves.
//!
//! - **The trash trucks** (D-143) in two bays at their depot on the open ground in the south-west,
//!   facing east to its gate; made at the first step after everything else (`trash::make_trash`),
//!   a fresh one when one is wrecked, stuck or cleared (`trash.rs`, not `comeback.rs`).
//!
//! - **The works yard's machines** (D-142) on the open ground of the south outskirts west of the
//!   street that runs south from the town's west side, side by side facing it: made at the first
//!   step after everything else (`works::make_works`), after every other home so none of theirs
//!   moves.
//!
//! - **The roadster** (D-145) on the showroom's floor in the middle of its back half, behind the
//!   pad, facing the door (`ROADSTER_SHOWN`): made at the first step after the works yard's machines
//!   and the court house's walls (D-146)
//!   (`roadster::make_roadster`), the last home of all.
//!
//! None of these draws from the town's random numbers or adds a part: a home is a place, and the
//! game makes the vehicle there (`lot.rs`, `comeback.rs`).

use super::*;

/// What a home is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HomeKind {
    Showroom,
    Bus,
    Plow,
    Police,
    /// The monster truck's by the race track's grid (D-132), made after the track.
    Monster,
    /// The dump truck (D-133).
    Dump,
    /// The helicopter (D-134).
    Heli,
    /// The lowrider (D-141).
    Lowrider,
    /// A trash truck's bay at the depot (D-143).
    Trash,
    /// A machine in the works yard (D-142).
    Works,
    /// The stretch limo (D-155): its front half's place; its back half stands behind it.
    Limo,
    /// A tow truck's place in the junk yard (D-147).
    Tow,
    /// A vehicle made with the junk yard (D-147: the second monster truck by the derby course).
    Yard,
    /// The roadster on the showroom's floor (D-145).
    Roadster,
}

/// A vehicle's home outside the car lot: its model, where it stands (its frame's middle on the
/// ground) and which way it faces (degrees, 0 along +Z, 90 along +X), and whether it is made at
/// the first step after everything else (`late`) or in the turn its model had in the lot.
#[derive(Clone, Debug)]
pub struct Home {
    pub model: &'static str,
    pub name: &'static str,
    pub kind: HomeKind,
    pub at: [f32; 3],
    pub heading: f32,
    pub late: bool,
}

impl Home {
    /// As a bay with no lines and no square, for the game to make its vehicle as a lot's car is
    /// made (parked, asleep until driven) and to make a fresh one there (`comeback`).
    pub fn bay(&self) -> Bay {
        Bay {
            model: self.model,
            name: self.name,
            at: self.at,
            heading: self.heading,
            spot: self.at,
            lines: None,
        }
    }
}

/// The showroom's two: model, name, place against the showroom's south-west corner (x, z), heading.
/// (behind the front's two windows, 6 m in from the glass under the showroom's lights, each
/// pointed at the door's middle so it drives straight out, clear of the pad and the terminal)
const SHOWROOM_CARS: [(&str, &str, f32, f32, f32); 2] = [
    ("muscle", "muscle car", 17.0, 5.0, 45.0),
    ("saloon", "sports saloon", 17.0, 19.0, 135.0),
];
/// The roadster's place on the showroom's floor against its south-west corner (x, z) and its
/// heading (D-145): in the middle of the room's back half, behind the pad, facing the door so it
/// drives straight out of it over the pad, clear of the desk and the other two; and far enough back
/// that a car the factory delivers to the pad (D-149) stops on it short of the roadster's nose, not
/// 6 m short of it (D-143's driver).
pub const ROADSTER_SHOWN: [f32; 3] = [4.2, 12.0, 90.0];
/// The plow's place in the freight yard, inside its north gate (x −50 to −32 on z −170), facing
/// north out of it.
const PLOW_AT: ([f32; 2], f32) = ([-36.0, -181.0], 0.0);
/// The dump truck's place in the freight yard (D-133): between the two sheds east of the north
/// gate (x −20 to −10 and 4 to 18, their south walls at z −184 and −186), nosed south into the yard
/// so it drives straight out, its tailgate 6.6 m short of the fence; and its footprint's half length
/// and width.
const DUMP_AT: ([f32; 2], f32) = ([-3.0, -180.5], 180.0);
const DUMP_HALF: [f32; 2] = [3.9, 1.3];
/// The works yard (D-142): its ground (x0, z0, x1, z1), the south outskirts' open ground west of the
/// street that runs south from the town's west side to the highway (its west kerb at x −134), south
/// of the trash trucks' depot's pad (its south edge at z −188, D-143) and inside the highway's
/// straight (x −163); and each machine's
/// model, name, place (x, z) and heading (facing the street, to drive out onto it), and its
/// footprint's half length and width.
pub const WORKS_YARD: [f32; 4] = [-162.0, -252.0, -136.0, -190.0];
pub const WORKS: [(&str, &str, [f32; 2], f32, [f32; 2]); 2] = [
    ("dozer", "bulldozer", [-144.0, -198.0], 90.0, [2.7, 1.8]),
    ("roller", "steamroller", [-144.0, -209.0], 90.0, [3.2, 1.3]),
];
/// The works yard's lamps (D-142's addition; the owner, 2026-11-10: "the construction yard should
/// have lights"): six steel masts round its edge, on its west side and by the street, at its ends
/// and its middle, each a floodlight at its head shining down; the height of the lamp's lens, and
/// its light's colour, strength and reach (m), the race track's and the lots' warm white.
pub const WORKS_LAMPS: [[f32; 2]; 6] = [
    [-161.0, -192.0],
    [-137.0, -192.0],
    [-161.0, -219.0],
    [-137.0, -219.0],
    [-161.0, -250.0],
    [-137.0, -250.0],
];
pub const WORKS_LAMP_UP: f32 = 9.0;
const WORKS_LAMP: (&str, f32, f32) = ("#ffe2b0", 2.2, 28.0);
/// The junk yard's lamps' light (D-147): the works yard's warm white, reaching a little further.
const JUNK_LAMP: (&str, f32, f32) = ("#ffe2b0", 2.2, 32.0);

/// The bus: its frame's middle to its bumpers (ahead, behind) and its half width (`busbay`'s, D-111),
/// and how far its side keeps from the kerb's edge.
const BUS_AHEAD: f32 = 4.75;
const BUS_BEHIND: f32 = 7.1;
const BUS_HALF: f32 = 1.25;
const KERB_GAP: f32 = 0.4;
/// A car's footprint as the generator reckons it (`cars_touch`): half its length and width.
const CAR_HALF: [f32; 2] = [2.4, 1.0];
/// The police: how many at most, how far apart (m), how far out from the kerb's edge into the road
/// each one's middle stands, how far it is turned toward the building off the kerb's line (degrees),
/// and how far along a front from its ends.
const POLICE: usize = 4;
const POLICE_APART: f32 = 7.5;
const POLICE_OUT: f32 = 2.5;
const POLICE_SKEW: f32 = 25.0;
const POLICE_END: f32 = 3.5;
/// Kept this far from where you start, from a ramp's middle and from a manhole (m).
const FROM_START: f32 = 20.0;
const FROM_RAMP: f32 = 10.0;
const FROM_SOURCE: f32 = 8.0;
/// The monster truck's half length and width, bumpers and tyres (D-132; its place since D-147 by the
/// derby course, `junk::MONSTERS`).
const MONSTER_HALF: [f32; 2] = [2.95, 1.88];
/// The lowrider's places along the corner building's front on the cross street (D-141), each its
/// frame's middle's x: first by the restaurant's door (the building runs from x −29 to 1, the
/// restaurant east of x −16, its door from x −10.8 to −9.2), then further east along it, then in
/// front of the store; its footprint's half length and width (its bumpers 2.67 m ahead of its
/// frame's middle and 2.97 m behind, its sides 1.01 m out), and its middle behind the frame's.
pub const LOWRIDER_XS: [f32; 4] = [-9.0, -3.5, -22.5, -26.0];
const LOWRIDER_HALF: [f32; 2] = [2.82, 1.01];
const LOWRIDER_BACK: f32 = 0.15;
/// The stretch limo's places along the court house's front (D-155), each its front half's frame's
/// middle's z: the riders' doors by the middle of the steps first, then nearer either end; its
/// footprint's half length and width (its bumpers 2.47 m ahead of the front half's frame's middle
/// and 8.08 m behind since D-155's addition made it longer, its running boards 1.19 m out), and its
/// middle behind the front half's frame's.
pub const LIMO_ZS: [f32; 3] = [-9.5, -7.0, -12.0];
const LIMO_HALF: [f32; 2] = [5.3, 1.19];
const LIMO_BACK: f32 = 2.8;
/// The way ahead of its nose, its kerb up to the next crossing, kept clear of the street's cars
/// moved to the kerb after the homes are set (`north_moves`) for it to leave by (m): one moved
/// there stood 2 m ahead of it, where it went when driven off up the street, and it shoved that
/// 35 m, getting round the corner only when the sedan happened to slew aside (softcar2-on). Moved
/// cars find no kerb there and keep their places in the lanes, as any does with no kerb free.
const LIMO_PULL_OUT: f32 = 60.0;
/// Room kept about its place for a moved car (m, along it): the fresh limo's home must be clear
/// for it to come back (`Game::home_clear`, each half's outline 0.3 m over), and a car moved 0.3 m
/// off its tail had its bumper in that outline, so none ever came (softcar2-on).
const LIMO_TAIL_ROOM: f32 = 2.0;
/// The ground north of the middle block where play's tests build (round the open spot at (−15,
/// 10): the footing's wall, the wand's wall 35 m along +z, its sedan): x0, z0, x1, z1.
const TESTS_GROUND: [f32; 4] = [-45.0, 0.0, 0.0, 60.0];

/// Whether two rectangles overlap: each a middle, its long axis (unit, on the ground) and half its
/// length and width.
fn boxes_touch(a: Vec3, au: Vec3, ah: [f32; 2], b: Vec3, bu: Vec3, bh: [f32; 2]) -> bool {
    let side = |u: Vec3| Vec3::new(-u.z, 0.0, u.x);
    let (av, bv) = (side(au), side(bu));
    let d = (b - a).with_y(0.0);
    [au, av, bu, bv].iter().all(|n| {
        let r = |u: Vec3, v: Vec3, h: [f32; 2]| h[0] * u.dot(*n).abs() + h[1] * v.dot(*n).abs();
        d.dot(*n).abs() < r(au, av, ah) + r(bu, bv, bh)
    })
}

/// A heading's way along the ground.
fn way(heading: f32) -> Vec3 {
    let h = heading.to_radians();
    Vec3::new(h.sin(), 0.0, h.cos())
}

impl Gen {
    /// Whether a footprint (its middle, long axis, half length and width, `margin` more all round)
    /// is clear of what the town has left in its streets and on its kerbs: the abandoned cars and
    /// wrecks, the vehicles parked where you start, the crates, the ramps, the raised places, the
    /// homes already chosen, the place you start, the manholes, the street you start in and the
    /// open spot's ground.
    fn street_clear(&self, at: Vec3, u: Vec3, h: [f32; 2], margin: f32) -> bool {
        let hm = [h[0] + margin, h[1] + margin];
        let car_axis = |yaw: f32| Vec3::new(yaw.cos(), 0.0, -yaw.sin());
        if self
            .c
            .cars
            .iter()
            .any(|k| boxes_touch(at, u, hm, k.at, car_axis(k.yaw), CAR_HALF))
            || self
                .c
                .wrecks
                .iter()
                .any(|(w, y)| boxes_touch(at, u, hm, *w, car_axis(*y), CAR_HALF))
            || self
                .c
                .parked
                .iter()
                .any(|p| boxes_touch(at, u, hm, p.at, way(p.heading), CAR_HALF))
        {
            return false;
        }
        if self
            .c
            .crates
            .iter()
            .any(|k| boxes_touch(at, u, hm, *k, Vec3::X, [0.6, 0.6]))
        {
            return false;
        }
        let [rl, rw, _] = RAMP;
        if self.c.ramps.iter().any(|(m, w)| {
            boxes_touch(at, u, hm, *m, *w, [rl / 2.0, rw / 2.0])
                || m.with_y(0.0).distance(at.with_y(0.0)) < FROM_RAMP
        }) {
            return false;
        }
        if self.c.raised.iter().any(|r| {
            let m = Vec3::new(
                (r.rect[0] + r.rect[2]) / 2.0,
                0.0,
                (r.rect[1] + r.rect[3]) / 2.0,
            );
            let half = [(r.rect[2] - r.rect[0]) / 2.0, (r.rect[3] - r.rect[1]) / 2.0];
            boxes_touch(at, u, hm, m, Vec3::X, half)
        }) {
            return false;
        }
        if self.c.homes.iter().any(|o| {
            let (half, mid) = footprint(o);
            boxes_touch(at, u, hm, mid, way(o.heading), half)
        }) {
            return false;
        }
        let spawn = Vec3::from(self.c.spawn).with_y(0.0);
        if spawn.distance(at.with_y(0.0)) < FROM_START {
            return false;
        }
        // (the manholes the risen come out of: up the street you start in 100 m, and down the
        // cross street west of the start, as the server puts them)
        let (sx, sz) = (self.c.streets[1], self.c.streets[1]);
        for s in [
            Vec3::new(sx, 0.0, sz + 100.0),
            Vec3::new(sx - 41.0, 0.0, sz),
        ] {
            if s.distance(at.with_y(0.0)) < FROM_SOURCE {
                return false;
            }
        }
        // (the street you start in, where the horde starts, north of the start)
        if (at.x - sx).abs() < STREET / 2.0 && at.z > sz {
            return false;
        }
        let t = TESTS_GROUND;
        let m = Vec3::new((t[0] + t[2]) / 2.0, 0.0, (t[1] + t[3]) / 2.0);
        !boxes_touch(
            at,
            u,
            hm,
            m,
            Vec3::X,
            [(t[2] - t[0]) / 2.0, (t[3] - t[1]) / 2.0],
        )
    }

    /// The homes (see the module's note), after the town's raised places and the dealership.
    pub(super) fn homes(&mut self, blocks: &[[f32; 4]]) {
        // the showroom's two
        if self.c.dealer.is_some() {
            let [sx0, sz0, _, _] = SHOWROOM;
            for (model, name, dx, dz, heading) in SHOWROOM_CARS {
                self.c.homes.push(Home {
                    model,
                    name,
                    kind: HomeKind::Showroom,
                    at: [sx0 + dx, lot::BASE, sz0 + dz],
                    heading,
                    late: false,
                });
            }
        }
        // the plow in the freight yard
        if self.c.outskirts.is_some() {
            let ([x, z], heading) = PLOW_AT;
            self.c.homes.push(Home {
                model: "dually",
                name: "dually",
                kind: HomeKind::Plow,
                at: [x, 0.0, z],
                heading,
                late: false,
            });
        }
        self.bus_home();
        self.police_homes(blocks);
        self.monster_home();
        // the dump truck in the freight yard, after every other home so none of theirs moves
        // (D-133)
        if self.c.outskirts.is_some() {
            let ([x, z], heading) = DUMP_AT;
            self.c.homes.push(Home {
                model: "dump",
                name: "dump truck",
                kind: HomeKind::Dump,
                at: [x, 0.0, z],
                heading,
                late: true,
            });
            // the helicopter on its pad on the dealership's roof (D-152), after the dump truck's
            // so no home's index moves (D-134)
            let [x, z] = crate::heli::PAD;
            self.c.homes.push(Home {
                model: "heli",
                name: "helicopter",
                kind: HomeKind::Heli,
                at: [x, crate::heli::PAD_Y, z],
                heading: crate::heli::HEADING,
                late: true,
            });
            // the trash trucks' bays at their depot in the south-west, after the helicopter's so
            // no home's index moves (D-143)
            // (the first the front loader, the second the rear loader: with one truck, the front
            // loader, D-143's addition)
            for (i, [x, z]) in crate::trash::BAYS.into_iter().enumerate() {
                let (model, name) = if i == 0 {
                    ("loader", "front loader")
                } else {
                    ("trash", "trash truck")
                };
                self.c.homes.push(Home {
                    model,
                    name,
                    kind: HomeKind::Trash,
                    at: [x, 0.0, z],
                    heading: crate::trash::BAY_HEADING,
                    late: true,
                });
            }
        }
        // the lowrider at the corner building's kerb, so no home's index moves (D-141)
        self.lowrider_home();
        // the works yard's machines, so no home's index moves (D-142)
        if self.c.outskirts.is_some() {
            for (model, name, [x, z], heading, _) in WORKS {
                self.c.homes.push(Home {
                    model,
                    name,
                    kind: HomeKind::Works,
                    at: [x, 0.0, z],
                    heading,
                    late: true,
                });
            }
        }
        // the stretch limo outside the court house, after the works yard's so no home's index moves
        // (D-155)
        self.limo_home();
        // the junk yard's tow trucks and the second monster truck, after every other home (the
        // limo's too) so none of theirs moves (D-147)
        if self.c.outskirts.is_some() {
            for [x, z, heading] in crate::junk::TOW_HOMES {
                self.c.homes.push(Home {
                    model: "tow",
                    name: "tow truck",
                    kind: HomeKind::Tow,
                    at: [x, 0.0, z],
                    heading,
                    late: true,
                });
            }
            let [x, z, heading] = crate::junk::MONSTERS[1];
            self.c.homes.push(Home {
                model: "monster",
                name: "monster truck",
                kind: HomeKind::Yard,
                at: [x, 0.0, z],
                heading,
                late: true,
            });
        }
        // the roadster on the showroom's floor, last of all, after the limo's and the junk yard's, so no home's index moves (D-145)
        if self.c.dealer.is_some() {
            let [sx0, sz0, _, _] = SHOWROOM;
            let [dx, dz, heading] = ROADSTER_SHOWN;
            self.c.homes.push(Home {
                model: "roadster",
                name: "roadster",
                kind: HomeKind::Roadster,
                at: [sx0 + dx, lot::BASE, sz0 + dz],
                heading,
                late: true,
            });
        }
    }

    /// The junk yard's lamps' lights, lenses and halos (D-147), on the ends of the town's lists
    /// after the works yard's: baked by the page as every town lamp is; their masts are the game's
    /// (`junk::make_junk`), made last of all. `PLAY_NO_JUNK_LIGHTS=1` leaves them out.
    pub(super) fn junk_lights(&mut self) {
        if !self.c.homes.iter().any(|h| h.kind == HomeKind::Tow)
            || std::env::var_os("PLAY_NO_JUNK_LIGHTS").is_some()
        {
            return;
        }
        let (colour, strength, reach) = JUNK_LAMP;
        for [x, z] in crate::junk::LAMPS {
            let y = crate::junk::LAMP_UP;
            self.e_box(
                STEADY,
                x - 0.4,
                y - 0.1,
                z - 0.25,
                x + 0.4,
                y,
                z + 0.25,
                "#fff3dc",
            );
            self.light(
                x,
                y - 0.2,
                z,
                colour,
                strength,
                reach,
                STEADY,
                Lo {
                    dir: Some([0.0, -1.0, 0.0]),
                    co: 0.2,
                    ci: 0.7,
                    halo: Some(4.0),
                    ..Lo::default()
                },
            );
        }
    }

    /// The stretch limo at the kerb of the street in front of the court house (D-155), on the
    /// court house's side, facing along it with its right side to the kerb (+Z, the way traffic
    /// on that side runs), its riders' doors by the steps: the first of `LIMO_ZS` that is clear;
    /// none clear, the first. Only in a town with the court house's plot (seed 1987's has it).
    fn limo_home(&mut self) {
        let heading = 0.0;
        let u = way(heading);
        let front = super::court::COURT[2];
        // (the street whose west side the court house's front looks onto)
        let Some(&street) = self
            .c
            .streets
            .iter()
            .filter(|&&s| s - STREET / 2.0 > front - 1.0)
            .min_by(|a, b| a.total_cmp(b))
        else {
            return;
        };
        let x = street - STREET / 2.0 + SIDEWALK + KERB_GAP + LIMO_HALF[1];
        let z = LIMO_ZS
            .iter()
            .copied()
            .find(|&z| {
                let mid = Vec3::new(x, 0.0, z) - u * LIMO_BACK;
                self.street_clear(mid, u, LIMO_HALF, 0.3)
            })
            .unwrap_or(LIMO_ZS[0]);
        // (at the court house's front where its block's site set it down, D-180's stage 4)
        let site = self.c.sites.court;
        self.c.homes.push(Home {
            model: crate::limo::FRONT,
            name: "stretch limo",
            kind: HomeKind::Limo,
            at: site.at([x, 0.0, z]),
            heading: site.heading(heading),
            late: true,
        });
    }

    /// The works yard's lamps' lights, lenses and halos (D-142's addition), on the ends of the
    /// town's lists after everything, the helipads' too: baked by the page as every town lamp is
    /// (no light added to the page's frame) and in the town's light map; their masts are the
    /// game's (`works::make_works`), made last of all. `PLAY_NO_WORKS_LIGHTS=1` leaves them out, for
    /// comparing the page's cost.
    pub(super) fn works_lights(&mut self) {
        if !self.c.homes.iter().any(|h| h.kind == HomeKind::Works)
            || std::env::var_os("PLAY_NO_WORKS_LIGHTS").is_some()
        {
            return;
        }
        let (colour, strength, reach) = WORKS_LAMP;
        for [x, z] in WORKS_LAMPS {
            let y = WORKS_LAMP_UP;
            self.e_box(
                STEADY,
                x - 0.35,
                y - 0.1,
                z - 0.2,
                x + 0.35,
                y,
                z + 0.2,
                "#fff3dc",
            );
            self.light(
                x,
                y - 0.2,
                z,
                colour,
                strength,
                reach,
                STEADY,
                Lo {
                    dir: Some([0.0, -1.0, 0.0]),
                    co: 0.2,
                    ci: 0.7,
                    halo: Some(4.0),
                    ..Lo::default()
                },
            );
        }
    }

    /// The lowrider at the kerb of the cross street in front of the corner building (see the
    /// module's note): facing east, its right side to the kerb, at the first of `LOWRIDER_XS`
    /// clear; none clear, the first.
    fn lowrider_home(&mut self) {
        let heading = 90.0;
        let u = way(heading);
        let z = self.c.streets[1] + STREET / 2.0 - SIDEWALK - KERB_GAP - LOWRIDER_HALF[1];
        let x = LOWRIDER_XS
            .iter()
            .copied()
            .find(|&x| {
                let mid = Vec3::new(x, 0.0, z) - u * LOWRIDER_BACK;
                self.street_clear(mid, u, LOWRIDER_HALF, 0.3)
            })
            .unwrap_or(LOWRIDER_XS[0]);
        // (on the middle block's south kerb where its site set it down, D-180's stage 4)
        let site = self.c.sites.middle;
        self.c.homes.push(Home {
            model: "lowrider",
            name: "lowrider",
            kind: HomeKind::Lowrider,
            at: site.at([x, 0.0, z]),
            heading: site.heading(heading),
            late: true,
        });
    }

    /// The monster truck on the race track's grass by the grid (see the module's note): the north
    /// straight's (side 1, its way along the race's, west).
    fn monster_home(&mut self) {
        // (since D-147 at the derby course's west end by the junk yard, the owner: "that's where a
        // couple monster trucks sit"; its index as it was)
        let [x, z, heading] = crate::junk::MONSTERS[0];
        self.c.homes.push(Home {
            model: "monster",
            name: "monster truck",
            kind: HomeKind::Monster,
            at: [x, 0.0, z],
            heading,
            late: true,
        });
    }

    /// The bus at the first clear bus stop (see the module's note).
    fn bus_home(&mut self) {
        let stops: Vec<RaisedMark> = self
            .c
            .raised
            .iter()
            .filter(|r| r.kind == RaisedKind::BusStop)
            .cloned()
            .collect();
        // (its box's middle on the stop's middle: the frame's middle that far ahead of it)
        let mid_ahead = (BUS_BEHIND - BUS_AHEAD) / 2.0;
        let half = [(BUS_AHEAD + BUS_BEHIND) / 2.0, BUS_HALF];
        let mut pick = None;
        for s in &stops {
            // (facing so its right side, the door's, is to the kerb: the traffic's way there)
            let heading = (-s.out.z).atan2(s.out.x).to_degrees();
            let u = way(heading);
            let mid = s.face.with_y(0.0) + s.out * (KERB_GAP + BUS_HALF);
            // (a margin under the kerb's gap: the stop's own platform reaches the road's edge)
            if self.street_clear(mid, u, half, 0.3) {
                pick = Some((mid + u * mid_ahead, heading));
                break;
            }
        }
        // (none clear: the cross street's kerb in front of the corner building, facing east, its
        // door to the kerb)
        let (at, heading) = pick.unwrap_or_else(|| {
            let z = self.c.streets[1] + STREET / 2.0 - SIDEWALK - KERB_GAP - BUS_HALF;
            // (where the middle block's site set it, the town's turn with it, D-180's stage 4)
            let town = self.c.sites.middle;
            (town.point(Vec3::new(-10.0, 0.0, z)), town.heading(90.0))
        });
        self.c.homes.push(Home {
            model: "bus",
            name: "school bus",
            kind: HomeKind::Bus,
            at: [at.x, 0.0, at.z],
            heading,
            late: false,
        });
    }

    /// The police round the town's tallest building near the middle (see the module's note).
    fn police_homes(&mut self, blocks: &[[f32; 4]]) {
        // (a layout's blocks are built on later, plot by plot, D-180: the police along the longest
        // side of its blocks instead, in its kerb lane)
        if !self.c.layout_blocks.is_empty() {
            self.police_side();
            return;
        }
        let n = (blocks.len() as f64).sqrt().round() as usize;
        let middle = |k: usize| (k / n, k % n) == (n / 2, n / 2);
        // (where the town's turn set the places' block, D-180's stage 4b)
        let places = self.c.sites.town_site().rect(PLACES_BLOCK);
        let shop =
            |b: &[f32; 4]| (b[0] - places[0]).abs() < 0.01 && (b[1] - places[1]).abs() < 0.01;
        // the tallest: each footprint's highest box
        let town = if self.c.town_parts == 0 {
            self.c.parts.len()
        } else {
            self.c.town_parts
        };
        let mut tall: Vec<(f32, [f32; 4], [f32; 4])> = Vec::new();
        for f in &self.c.foot {
            let Some(b) = blocks.iter().enumerate().find_map(|(k, b)| {
                (f[0] >= b[0] - 0.01
                    && f[2] <= b[2] + 0.01
                    && f[1] >= b[1] - 0.01
                    && f[3] <= b[3] + 0.01
                    && !middle(k)
                    && !shop(b))
                .then_some(*b)
            }) else {
                continue;
            };
            let top = self.c.parts[..town]
                .iter()
                .filter_map(|p| match p {
                    Part::Box { b: x, .. }
                        if x[0] >= f[0] - 0.01
                            && x[3] <= f[2] + 0.01
                            && x[2] >= f[1] - 0.01
                            && x[5] <= f[3] + 0.01 =>
                    {
                        Some(x[4])
                    }
                    _ => None,
                })
                .fold(0.0f32, f32::max);
            tall.push((top, *f, b));
        }
        // (the tallest whose fronts have room for three or more, else the one with the most)
        tall.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut best: Vec<Home> = Vec::new();
        for (_, f, b) in tall {
            let got = self.police_round(f, b);
            if got.len() > best.len() {
                best = got;
            }
            if best.len() >= 3 {
                break;
            }
        }
        self.c.homes.extend(best);
    }

    /// A layout's police (D-180): up to `POLICE` homes in the kerb lane along the longest side of
    /// its blocks, nosed in toward the block every other one the other way, as round a building.
    fn police_side(&mut self) {
        let mut sides: Vec<(f32, Vec3, Vec3, Vec3)> = Vec::new();
        for poly in &self.c.layout_blocks {
            let n = poly.len();
            for i in 0..n {
                let a = Vec3::new(poly[i][0], 0.0, poly[i][1]);
                let b = Vec3::new(poly[(i + 1) % n][0], 0.0, poly[(i + 1) % n][1]);
                let u = (b - a).normalize_or_zero();
                // (outward: to the right of an anticlockwise outline)
                sides.push((a.distance(b), a, u, Vec3::new(u.z, 0.0, -u.x)));
            }
        }
        sides.sort_by(|x, y| y.0.total_cmp(&x.0));
        let kerb = SIDEWALK + POLICE_OUT;
        for (len, a, along, out) in sides {
            let mut homes: Vec<Home> = Vec::new();
            let mut s = POLICE_END + 4.0;
            while s <= len - POLICE_END - 4.0 && homes.len() < POLICE {
                let at = a + along * s + out * kerb;
                let base = if homes.len() % 2 == 0 { along } else { -along };
                let r = POLICE_SKEW.to_radians();
                let u = (base * r.cos() - out * r.sin()).normalize();
                if self.street_clear(at, u, CAR_HALF, 0.6) {
                    homes.push(Home {
                        model: "police",
                        name: "police car",
                        kind: HomeKind::Police,
                        at: [at.x, 0.0, at.z],
                        heading: u.x.atan2(u.z).to_degrees(),
                        late: !homes.is_empty(),
                    });
                    s += POLICE_APART;
                } else {
                    s += 0.5;
                }
            }
            if homes.len() >= 3 {
                self.c.homes.extend(homes);
                return;
            }
        }
    }

    /// Where the police would stand round footprint `f` on block `b`: up to `POLICE` homes.
    fn police_round(&self, f: [f32; 4], b: [f32; 4]) -> Vec<Home> {
        // (looked for in the town's own frame and set down where its turn has it, D-180's stage
        // 4b: a turned town's police stand where the town as made had them, turned)
        let town = self.c.sites.town_site();
        let undo = town.undo();
        let (f, b) = (undo.rect(f), undo.rect(b));
        // its fronts on a street: each side within 1.5 m of its block's edge, the kerb lane
        // `POLICE_OUT` m out from the kerb's edge into the road
        let mut fronts: Vec<(Vec3, Vec3, f32)> = Vec::new();
        let kerb = SIDEWALK + POLICE_OUT;
        if (f[1] - b[1]).abs() < 1.5 {
            fronts.push((Vec3::new(f[0], 0.0, b[1] - kerb), Vec3::X, f[2] - f[0]));
        }
        if (b[3] - f[3]).abs() < 1.5 {
            fronts.push((Vec3::new(f[0], 0.0, b[3] + kerb), Vec3::X, f[2] - f[0]));
        }
        if (f[0] - b[0]).abs() < 1.5 {
            fronts.push((Vec3::new(b[0] - kerb, 0.0, f[1]), Vec3::Z, f[3] - f[1]));
        }
        if (b[2] - f[2]).abs() < 1.5 {
            fronts.push((Vec3::new(b[2] + kerb, 0.0, f[1]), Vec3::Z, f[3] - f[1]));
        }
        let centre = Vec3::new((f[0] + f[2]) / 2.0, 0.0, (f[1] + f[3]) / 2.0);
        let mut chosen: Vec<Vec3> = Vec::new();
        let mut homes: Vec<Home> = Vec::new();
        let mut k = 0usize;
        let centre = town.point(centre);
        'fronts: for (from, along, len) in fronts {
            let (from, along) = (town.point(from), town.way(along));
            let mut a = POLICE_END;
            while a <= len - POLICE_END {
                let at = from + along * a;
                // (nosed in toward the building off the kerb's line, every other one the other way)
                let toward = (centre - at).with_y(0.0);
                let inward = toward - along * toward.dot(along);
                let inward = inward.normalize_or_zero();
                let base = if k % 2 == 0 { along } else { -along };
                let s = POLICE_SKEW.to_radians();
                let u = (base * s.cos() + inward * s.sin()).normalize();
                let heading = u.x.atan2(u.z).to_degrees();
                if chosen.iter().all(|c| c.distance(at) >= POLICE_APART)
                    && self.street_clear(at, u, CAR_HALF, 0.6)
                {
                    homes.push(Home {
                        model: "police",
                        name: "police car",
                        kind: HomeKind::Police,
                        at: [at.x, 0.0, at.z],
                        heading,
                        late: !chosen.is_empty(),
                    });
                    chosen.push(at);
                    k += 1;
                    if chosen.len() >= POLICE {
                        break 'fronts;
                    }
                    a += POLICE_APART;
                    continue;
                }
                a += 0.5;
            }
        }
        homes
    }
}

/// A home's footprint for keeping others off it: half its length and width, and its middle.
impl Gen {
    /// Whether a car standing at `p` facing `yaw` (a car prop's) would stand on the stretch limo's
    /// place or in its way out ahead of its nose (`LIMO_PULL_OUT`).
    pub(super) fn in_limo_way(&self, p: Vec3, yaw: f32) -> bool {
        let car_axis = Vec3::new(yaw.cos(), 0.0, -yaw.sin());
        self.c
            .homes
            .iter()
            .filter(|h| h.kind == HomeKind::Limo)
            .any(|h| {
                let (half, mid) = footprint(h);
                let u = way(h.heading);
                let ahead = mid + u * (half[0] + LIMO_PULL_OUT / 2.0);
                boxes_touch(
                    mid,
                    u,
                    [half[0] + LIMO_TAIL_ROOM, half[1] + 0.3],
                    p,
                    car_axis,
                    CAR_HALF,
                ) || boxes_touch(
                    ahead,
                    u,
                    [LIMO_PULL_OUT / 2.0 + 0.3, half[1] + 0.3],
                    p,
                    car_axis,
                    CAR_HALF,
                )
            })
    }
}

fn footprint(h: &Home) -> ([f32; 2], Vec3) {
    let at = Vec3::from(h.at);
    match h.kind {
        HomeKind::Bus => (
            [(BUS_AHEAD + BUS_BEHIND) / 2.0, BUS_HALF],
            at - way(h.heading) * ((BUS_BEHIND - BUS_AHEAD) / 2.0),
        ),
        HomeKind::Plow => ([4.6, 1.6], at),
        HomeKind::Monster | HomeKind::Yard => (MONSTER_HALF, at),
        HomeKind::Tow => ([4.2, 1.3], at),
        HomeKind::Dump => (DUMP_HALF, at),
        HomeKind::Heli => ([crate::heli::PAD_HALF, crate::heli::PAD_HALF], at),
        HomeKind::Lowrider => (LOWRIDER_HALF, at - way(h.heading) * LOWRIDER_BACK),
        HomeKind::Limo => (LIMO_HALF, at - way(h.heading) * LIMO_BACK),
        // (its body to the scoop down behind it, D-143)
        HomeKind::Trash => ([4.8, 1.3], at - way(h.heading) * 1.0),
        HomeKind::Works => (
            WORKS
                .iter()
                .find(|w| w.0 == h.model)
                .map_or(CAR_HALF, |w| w.4),
            at,
        ),
        _ => (CAR_HALF, at),
    }
}
