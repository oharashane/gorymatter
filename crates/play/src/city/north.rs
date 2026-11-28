//! The north district (D-140; the owner, 2026-11-10: "move the factory, warehouse, car lot
//! dealership and auto shop all that same area / the hospital should be there too, with a bigger
//! wider roof to land on / let's move one jeep, one bike, one ebike, one sedan next to a spawn
//! point thats next to a fountain near the front of the hospital"): one connected place on the
//! band north of the town, running through under the highway's bridge (`bridge.rs`) to the race
//! track's pits (`pits.rs`).
//!
//! - **Its streets**: the town's two main streets run on north out of town to the pits' ground
//!   (`Gen::highway`'s mouths), and a cross street joins them between the district's two blocks.
//! - **The hospital's block** (`HOSPITAL_BLOCK`), the town's next block north of the street you
//!   start in, across the town's last street: the hospital (`hospital.rs`, moved as a whole by
//!   `hospital::MOVED`; bigger since D-140's addition, its helipad painted on its roof, its red
//!   cross on its front wall under the roof's edge), its forecourt to the west, and a plaza before
//!   it with the fountain (`things/fountain.toml`) where players start (`City::start`), benches,
//!   trees and lamps round it; the hospital's car park along the plaza's west side, its bays
//!   painted, the jeep, the sedan and the motorbike each in a bay, the e-bikes' rack on the
//!   pavement by them.
//! - **The auto shop's block** (`SHOP_BLOCK`), north of the cross street: the auto shop (D-36,
//!   `places.rs`), its door to the east street.
//! - **The dealership and its car park** on the west side of the street you start in (D-128, as
//!   they were); **the factory** east of the east street (`grow.rs`, the warehouse moved and
//!   grown), its doors shut until E opens them; the race track's garage north of the factory, its
//!   pit boxes along the lane under the bridge (`pits.rs`); **the junk yard's plot** east of the
//!   factory (the junk yard and its derby course since D-147, `play::junk`). The jump ramps (`RAMPS`) stand on the open band west of the
//!   town's westmost street behind the dealership, rising west.
//! - **The zombies' sources** (`play::manhole`): seven open manholes round the town and the
//!   district, none near the race track, one up the street you start by; E shuts a cover.
//! - **Where they were**: the hospital's lots on the middle block are paved (a plaza, joined to
//!   the open paving north of the corner building); the auto shop's half of its block is paved and
//!   kept clear for a court house (`COURT_HOUSE`).
//!
//! The blocks are raised as the town's are (a sidewalk slab 15 cm up, its kerbs sloped, `sidewalk`),
//! so the hospital and the auto shop stand on them as they stood downtown. Their parts are the
//! hospital's (`City::hospital_parts`, made after the town's), but the auto shop's, made in the
//! town's list where they were. Nothing here draws from the town's random numbers.

use super::*;

/// The hospital's block and the auto shop's (x0, z0, x1, z1), between the two streets that run
/// north (their middles at x −41 and 41), either side of the cross street.
pub const HOSPITAL_BLOCK: [f32; 4] = [-30.0, 134.0, 30.0, 194.0];
pub const SHOP_BLOCK: [f32; 4] = [-30.0, 216.0, 30.0, 262.0];
/// The hospital's block with its sidewalk and a metre and a half round (x0, z0, x1, z1): what is
/// set down on the hospital's site with it (D-180's stage 4b addition).
pub const HOSPITAL_GROUND: [f32; 4] = [
    HOSPITAL_BLOCK[0] - SIDEWALK - 1.5,
    HOSPITAL_BLOCK[1] - SIDEWALK - 1.5,
    HOSPITAL_BLOCK[2] + SIDEWALK + 1.5,
    HOSPITAL_BLOCK[3] + SIDEWALK + 1.5,
];
/// The auto shop's lot on its block (its door on its east side, to the east street).
pub const SHOP_LOT: [f32; 4] = [-30.0, 222.0, 30.0, 250.0];
/// The cross street's middle (z) between them.
pub const CROSS: f32 = 205.0;
/// The fountain's middle (on the plaza before the hospital's doors) and where players start, west
/// of it toward the street: (x, z).
pub const FOUNTAIN: [f32; 2] = [-10.0, 166.0];
pub const START: [f32; 2] = [-17.5, 166.0];
/// The four beside it, parked noses to the street (heading, degrees, 0 along +z): a jeep and a
/// motorbike from the two of each at the kerb where players started (`City::parked`), the car
/// park's sedan, and the first e-bike rack (`play::ebike::RACKS`).
/// (Each in a bay of the hospital's car park since D-140's addition; the owner: "there cars by the
/// fountain need to be parked more naturally in parking spots as of a real hospital".)
pub const START_JEEP: [f32; 3] = [-26.0, 162.5, 270.0];
pub const START_SEDAN: [f32; 3] = [-26.0, 159.5, 270.0];
/// (The motorbike a bay further on since D-140's fourth addition, an empty bay between it and the
/// jeep; the owner, 2026-11-12: "by the hospital, the jeep is spawning on top of the motorcycle".)
pub const START_BIKE: [f32; 3] = [-26.0, 168.5, 270.0];
/// The hospital's car park (D-140's addition): a row of bays along the plaza's west side, their
/// noses to the street: x0, x1 (6 m deep) and the bays' sides from z0 every `BAY_W` m.
pub const PARK: [f32; 3] = [-29.0, -23.0, 152.0];
pub const BAY_W: f32 = 3.0;
const BAYS: usize = 10;
/// The plaza's benches (x, z, turned: along x when true) and trees (x, z), round the fountain
/// and in its corners (D-140's addition; the owner: "sure more to the plaza than just the
/// fountain").
const BENCHES: [(f32, f32, bool); 4] = [
    (-10.0, 159.5, true),
    (-10.0, 172.5, true),
    (-8.0, 145.0, false),
    (-8.0, 187.0, false),
];
const TREES: [[f32; 2]; 4] = [[-14.0, 141.0], [-2.0, 141.0], [-14.0, 190.0], [-2.0, 190.0]];
/// The plot kept for the junk yard and its dirt course (x0, z0, x1, z1): east of the factory's
/// ground, its south edge on the east street out of town (the town's last street, its edge at z
/// 134); built on since D-147 (`play::junk`).
#[cfg_attr(not(test), allow(dead_code))]
pub const JUNK_YARD: [f32; 4] = [170.0, 136.0, 230.0, 236.0];
/// The plot downtown kept clear for a court house: the auto shop's half of its block, on the street
/// you start in (a main street) and the cross street south of it, 2 m in from the block's edges (the
/// corners' signals stand 1.2 m in; the auto shop's lot was the block's half to 2 m short of its
/// middle).
#[cfg_attr(not(test), allow(dead_code))]
pub const COURT_HOUSE: [f32; 4] = [-110.0, -28.0, -54.0, -2.0];
/// The jump ramps (D-26), since D-140's addition on the open band west of the town's westmost
/// street, behind the dealership (the owner, 2026-11-10: "let's make the ramps wider but also make
/// them point into an area with lots of room to go and recover, not right into the highway curve
/// and wall"): each one's middle (x, z), `city::RAMP_WIDE` across, rising west (-x). Their straight
/// run-up east of them is the band, the street and the dealership's lot to the showroom's back wall
/// (`RUNUP`: the showroom spans both ramps), and west of them is the band's bare ground to the
/// highway's inner edge on its straight side (`RUNOUT` or more). Measured
/// (`tests::north::ramp_runout`): from a standing start that far back the fastest, the cyber
/// truck, leaves the lip at 116 km/h, touches down 40 m on and, braking hard from there, stands
/// still 88 m past the lip; from 100 m back, 104 m.
pub const RAMPS: [[f32; 2]; 2] = [[-156.5, 146.0], [-156.5, 158.0]];
/// Which way they rise.
pub const RAMP_WAY: Vec3 = Vec3::NEG_X;
/// Their run-up from the showroom's back wall to their foot, and the room past their lip to the
/// highway's inner edge that is kept clear (m; the cyber truck's 88 m and a margin).
#[cfg_attr(not(test), allow(dead_code))]
pub const RUNUP: f32 = 71.0;
#[cfg_attr(not(test), allow(dead_code))]
pub const RUNOUT: f32 = 100.0;
/// The plaza's lamps (static, as the car park's): their places (x, z).
const PLAZA_LAMPS: [[f32; 2]; 4] = [[-22.0, 150.0], [-22.0, 184.0], [-2.0, 186.0], [-2.0, 146.0]];

impl Gen {
    /// What the hospital's block keeps of itself set down on `site` with it (D-180's stage 4b
    /// addition): the hospital's record, where players start and the sedan beside them.
    pub(super) fn hospital_moved(&mut self, site: super::sites::Site) {
        if site.is_home() {
            return;
        }
        if let Some(h) = self.c.hospital.as_mut() {
            h.moved(site);
        }
        self.c.start = site.at(self.c.start);
        for car in self.c.start_cars.iter_mut() {
            car.1 = site.at(car.1);
            car.2 = site.heading(car.2);
        }
    }

    /// The plaza's benches and trees (D-140's addition): things that move and break as the
    /// parks' are, generated among the town's things before the places made last and made with
    /// them (`ThingMark::last`); nothing drawn from the town's random numbers.
    pub(super) fn plaza_things(&mut self) {
        let y = KERB_HEIGHT;
        for (x, z, along_x) in BENCHES {
            let start = self.mark();
            let rot = if along_x {
                Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)
            } else {
                Quat::IDENTITY
            };
            self.place("bench", Vec3::new(x, y, z), rot, &[], None, None);
            self.thing(start, Thing::Bench, None);
        }
        for [x, z] in TREES {
            let start = self.mark();
            let dims: [(&str, f32); 13] = [
                ("height", 4.5),
                ("len1", 1.6),
                ("yaw1", 20.0),
                ("tilt1", 45.0),
                ("rise1", 3.4),
                ("len2", 1.4),
                ("yaw2", 140.0),
                ("tilt2", 50.0),
                ("rise2", 3.9),
                ("len3", 1.5),
                ("yaw3", 260.0),
                ("tilt3", 40.0),
                ("rise3", 4.2),
            ];
            self.place(
                "tree",
                Vec3::new(x, y, z),
                Quat::IDENTITY,
                &dims,
                None,
                None,
            );
            self.thing(start, Thing::Tree, Some(Vec3::new(x, y, z)));
        }
    }

    /// The hospital's and the auto shop's blocks, the plaza and the fountain, the cross street;
    /// where players start (see the module's note). After the hospital, among its parts.
    pub(super) fn north_blocks(&mut self) {
        for b in [HOSPITAL_BLOCK, SHOP_BLOCK] {
            self.sidewalk(b[0], b[1], b[2], b[3], SIDEWALK);
        }
        // the plaza: paved over the hospital's block, its forecourt and lobby over that
        let [x0, z0, x1, z1] = HOSPITAL_BLOCK;
        self.flat(x0, z0, x1, z1, 0.171, "lot", 3.0);
        // the auto shop's block: paved but for its lot (the shop paves its own forecourt and yard)
        let [sx0, sz0, sx1, sz1] = SHOP_BLOCK;
        self.flat(sx0, sz0, sx1, SHOP_LOT[1], 0.171, "lot", 3.0);
        self.flat(sx0, SHOP_LOT[3], sx1, sz1, 0.171, "lot", 3.0);
        // the cross street, between the two that run north
        let (a, b) = (CROSS - STREET / 2.0, CROSS + STREET / 2.0);
        self.flat(x0, a, x1, b, 0.02, "asphalt", 3.0);
        let mut x = x0 + 2.0;
        while x + 3.0 < x1 - 2.0 {
            self.flat(x, CROSS - 0.08, x + 3.0, CROSS + 0.08, 0.03, "paint", 9.0);
            x += 6.0;
        }
        // the hospital's car park: its bays' lines, the aisle's edge
        let [px0, px1, pz0] = PARK;
        for k in 0..=BAYS {
            let z = pz0 + BAY_W * k as f32;
            // (to the aisle's edge line, not under it)
            self.flat(px0, z - 0.06, px1 - 0.12, z + 0.06, 0.181, "stripe", 9.0);
        }
        self.flat(
            px1 - 0.12,
            pz0 - 0.06,
            px1,
            pz0 + BAY_W * BAYS as f32 + 0.06,
            0.182,
            "stripe",
            9.0,
        );
        // the fountain, its light, and the plaza's lamps
        let [fx, fz] = FOUNTAIN;
        self.place(
            "fountain",
            Vec3::new(fx, KERB_HEIGHT, fz),
            Quat::IDENTITY,
            &[],
            None,
            None,
        );
        self.light(
            fx,
            2.6,
            fz,
            "#9fd8ff",
            1.0,
            12.0,
            STEADY,
            Lo {
                halo: Some(2.0),
                ..Lo::default()
            },
        );
        for [x, z] in PLAZA_LAMPS {
            let y = KERB_HEIGHT;
            self.bx(
                x - 0.12,
                y,
                z - 0.12,
                x + 0.12,
                y + 7.0,
                z + 0.12,
                "metal",
                3.0,
            );
            self.e_box(
                STEADY,
                x - 0.3,
                y + 6.88,
                z - 0.3,
                x + 0.3,
                y + 6.99,
                z + 0.3,
                "#ffd9a0",
            );
            self.bx(
                x - 0.32,
                y + 7.0,
                z - 0.32,
                x + 0.32,
                y + 7.12,
                z + 0.32,
                "metal",
                3.0,
            );
            self.light(
                x,
                y + 6.7,
                z,
                "#ff9a3c",
                1.6,
                18.0,
                STEADY,
                Lo {
                    dir: Some([0.0, -1.0, 0.0]),
                    co: 0.25,
                    ci: 0.7,
                    halo: Some(3.0),
                    ..Lo::default()
                },
            );
        }
        let [x, z] = START;
        self.c.start = [x, KERB_HEIGHT, z];
        let [x, z, h] = START_SEDAN;
        self.c.start_cars = vec![("sedan", [x, KERB_HEIGHT, z], h)];
    }

    /// The vehicles that leave for the fountain (D-140), the crates and the cars cleared out of the
    /// street you started in (the owner: "let's clean up that one street of boxes and cars mid
    /// road"), at the very end, so every place the town laid out round them is as it was: a jeep
    /// and a motorbike from the kerb there; the crates stacked on the factory's floor by its racks;
    /// the cars standing in its lanes between the cross streets parked at its west kerb.
    pub(super) fn north_moves(&mut self) {
        let jeep = self.c.parked.iter().position(|p| p.model == "jeep");
        let bike = self.c.parked.iter().position(|p| p.model == "motorbike");
        // (by the fountain where the hospital's site has it, D-180's stage 4b addition)
        let site = self.c.sites.hospital;
        for (i, [x, z, h]) in [(jeep, START_JEEP), (bike, START_BIKE)] {
            if let Some(i) = i {
                self.c.parked[i].at = site.point(Vec3::new(x, KERB_HEIGHT, z));
                self.c.parked[i].heading = site.heading(h);
            }
        }
        // the crates: a pyramid of ten and a block of the rest, two wide, on the factory's floor
        // east of its racks
        let [fx0, _, _, fz1] = grow::FACTORY;
        let floor = 0.02 + 0.5 + 0.002;
        let mut at = Vec::new();
        for (layer, n) in [4, 3, 2, 1].into_iter().enumerate() {
            for k in 0..n {
                let off = k as f32 - (n as f32 - 1.0) / 2.0;
                at.push(Vec3::new(
                    fx0 + 28.0,
                    floor + layer as f32 * 1.0,
                    fz1 - 12.0 + off * 1.02,
                ));
            }
        }
        let rest = self.c.crates.len().saturating_sub(at.len());
        for k in 0..rest {
            at.push(Vec3::new(
                fx0 + 31.0 + (k % 2) as f32 * 1.1,
                floor,
                fz1 - 18.0 + (k / 2) as f32 * 1.1,
            ));
        }
        for (c, a) in self.c.crates.iter_mut().zip(at) {
            *c = a;
        }
        // the cars in the street's lanes between its cross streets: to its west kerb, in line
        let sx = self.c.streets[1];
        let (za, zb) = (
            self.c.streets[1] + STREET / 2.0,
            self.c.streets[2] - STREET / 2.0,
        );
        let kerb = sx - 6.9;
        // (the street as the town's turn set it, D-180's stage 4b: found and moved in its frame)
        let town = self.c.sites.town_site();
        let undo = town.undo();
        let yaw = town.yaw(-std::f32::consts::FRAC_PI_2);
        let lane = |c: &CarProp| {
            let p = undo.point(c.at);
            (p.x - sx).abs() < 5.5 && p.z > za && p.z < zb
        };
        let moving: Vec<usize> = (0..self.c.cars.len())
            .filter(|&i| lane(&self.c.cars[i]))
            .collect();
        let mut gone = Vec::new();
        for i in moving {
            let z0 = undo.point(self.c.cars[i].at).z;
            let free = |z: f32, g: &Gen| {
                let p = town.point(Vec3::new(kerb, 0.0, z));
                z > za + 3.0
                    && z < zb - 3.0
                    && !g
                        .c
                        .cars
                        .iter()
                        .enumerate()
                        .any(|(j, o)| j != i && cars_touch(p, yaw, o.at, o.yaw))
                    && !g.c.wrecks.iter().any(|(w, y)| cars_touch(p, yaw, *w, *y))
                    // (nor on the stretch limo's place or in its way out, softcar2-on)
                    && !g.in_limo_way(p, yaw)
            };
            let z = (0..40)
                .flat_map(|k| [k as f32 * 0.5, -(k as f32) * 0.5])
                .map(|d| z0 + d)
                .find(|&z| free(z, self));
            if let Some(z) = z {
                self.c.cars[i].at = town.point(Vec3::new(kerb, 0.0, z));
                self.c.cars[i].yaw = yaw;
            } else {
                // (one with no kerb free within 20 m is left out, as the generator leaves out a car
                // whose place is taken: since the stretch limo's way out is kept clear, the one that
                // stood in it found none; put on the kerb further off, 26.5 m back, it stood just
                // behind the limo's tail, and the robots' roadcop driving to that kerb wedged
                // between them and never got out, softcar2-on)
                gone.push(i);
            }
        }
        for i in gone.into_iter().rev() {
            self.c.cars.remove(i);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The two plots kept for later stay clear (D-140): nothing standing on them (no box, turned
    /// box, cylinder or cone, no lamp, no thing, no car, wreck, crate, parked vehicle or home), the
    /// junk yard's and the jump ramps' run-up and run-out (`RAMPS`), and on the court house's plot
    /// nothing but the court house (D-146: its parts and its lamps); and the north district where
    /// its decision says.
    #[test]
    fn the_kept_plots_stay_clear_and_the_district_stands_north() {
        for seed in [1987, 7, 42] {
            let c = generate(seed);
            let props = take_props(&mut c.clone());
            // (the junk yard stands on its plot since D-147: its lamps and homes are its own)
            let mut plots = vec![("court house", COURT_HOUSE)];
            // the ramps west of the dealership, rising west: the showroom's back wall straight
            // behind both, `RUNUP` m from their foot; past their lip `RUNOUT` m or more of the
            // band to the highway's inner edge; nothing standing on the run-up or the run-out
            assert_eq!(c.ramps.len(), RAMPS.len());
            let h0 = c.half + HW_VERGE;
            let (lip, foot) = (
                c.ramps[0].0.x - RAMP[0] / 2.0,
                c.ramps[0].0.x + RAMP[0] / 2.0,
            );
            let runout = (0..400)
                .map(|k| lip - k as f32 * 0.5)
                .find(|&x| out_of(Vec3::new(x, 0.0, c.ramps[0].0.z), h0) >= 0.0)
                .map_or(0.0, |x| lip - x);
            let (z0, z1) = (
                c.ramps.iter().map(|r| r.0.z).fold(f32::MAX, f32::min) - RAMP_WIDE / 2.0,
                c.ramps.iter().map(|r| r.0.z).fold(f32::MIN, f32::max) + RAMP_WIDE / 2.0,
            );
            for (at, way) in &c.ramps {
                assert!(*way == RAMP_WAY && at.x - RAMP[0] / 2.0 == lip);
            }
            assert!(
                (SHOWROOM[0] - foot - RUNUP).abs() < 0.01 && SHOWROOM[1] <= z0 && SHOWROOM[3] >= z1,
                "seed {seed}: the run-up {} m, the showroom {SHOWROOM:?}, the ramps {z0}..{z1}",
                SHOWROOM[0] - foot
            );
            assert!(runout >= RUNOUT, "seed {seed}: a run-out of {runout} m");
            println!("NORTH seed {seed}: the ramps' lip at x {lip}, {runout} m of run-out");
            plots.push(("ramps' run-up", [foot, z0, SHOWROOM[0] - 0.5, z1]));
            plots.push((
                "ramps' run-out",
                [lip - runout + 1.0, z0 - 6.0, lip, z1 + 6.0],
            ));
            // (the court house's own parts, D-146)
            let court_end = c.parts.len() - c.track_parts;
            let court = court_end - c.court_parts..court_end;
            assert!(
                c.court_parts > 0 && c.court.is_some(),
                "seed {seed}: no court house"
            );
            for (name, r) in plots {
                let inside = |x: f32, z: f32| x > r[0] && x < r[2] && z > r[1] && z < r[3];
                let its = name == "court house";
                let over = |lo: [f32; 2], hi: [f32; 2]| {
                    lo[0] < r[2] && hi[0] > r[0] && lo[1] < r[3] && hi[1] > r[1]
                };
                // (standing: anything up past a kerb's height but the block's sidewalk round it)
                let up = 0.25;
                for (pi, p) in c.parts.iter().enumerate() {
                    if its && court.contains(&pi) {
                        continue;
                    }
                    let hit = match p {
                        Part::Box { b, .. } => b[4] > up && over([b[0], b[2]], [b[3], b[5]]),
                        Part::Rbox { c: m, h, s, .. } if s != "sidewalk" => {
                            let e = h[0].max(h[1]).max(h[2]);
                            m[1] + e > up && over([m[0] - e, m[2] - e], [m[0] + e, m[2] + e])
                        }
                        Part::Cyl {
                            x, y, z, r: rr, h, ..
                        }
                        | Part::Cone {
                            x, y, z, r: rr, h, ..
                        } => y + h > up && over([x - rr, z - rr], [x + rr, z + rr]),
                        _ => false,
                    };
                    assert!(
                        !hit,
                        "seed {seed}: something stands on the {name}'s plot: part {pi}, {}",
                        serde_json::to_string(p).unwrap()
                    );
                }
                assert!(
                    its || c.lights.iter().all(|l| !inside(l.x, l.z)),
                    "seed {seed}: a lamp"
                );
                assert!(
                    props.posts.iter().all(|p| !inside(p.base.x, p.base.z))
                        && props.barrels.iter().all(|b| !inside(b.at.x, b.at.z))
                        && c.things
                            .iter()
                            .filter_map(|t| t.anchor)
                            .all(|a| !inside(a.x, a.z)),
                    "seed {seed}: a thing on the {name}'s plot"
                );
                assert!(
                    c.cars.iter().all(|k| !inside(k.at.x, k.at.z))
                        && c.wrecks.iter().all(|w| !inside(w.0.x, w.0.z))
                        && c.crates.iter().all(|k| !inside(k.x, k.z))
                        && c.parked.iter().all(|p| !inside(p.at.x, p.at.z))
                        && c.homes.iter().all(|h| !inside(h.at[0], h.at[2])),
                    "seed {seed}: a vehicle or a crate on the {name}'s plot"
                );
            }
            // the street players started in clear between its cross streets: no crate there, no car
            // in its lanes (the owner: "let's clean up that one street of boxes and cars mid road")
            let sx = c.streets[1];
            let (za, zb) = (sx + STREET / 2.0, c.streets[2] - STREET / 2.0);
            let lanes =
                |p: Vec3| (p.x - sx).abs() < STREET / 2.0 - SIDEWALK && p.z > za && p.z < zb;
            assert!(
                c.crates.iter().all(|k| !lanes(*k)),
                "seed {seed}: a crate in the street"
            );
            assert!(
                c.cars
                    .iter()
                    .all(|k| !lanes(k.at) || (k.at.x - sx).abs() > 6.0),
                "seed {seed}: a car in the street's lanes"
            );
            // the hospital, the auto shop and the factory north of the town, inside the highway
            let north = |x: f32, z: f32| z > c.half && out_of(Vec3::new(x, 0.0, z), h0) < 0.0;
            let h = c.hospital.as_ref().unwrap();
            let s = c.shop.as_ref().unwrap();
            let o = c.outskirts.as_ref().unwrap();
            assert!(north(h.doors[0], h.doors[2]) && north(s.kiosk[0], s.kiosk[2]));
            assert!(north(o.factory[0], o.factory[1]) && north(o.factory[2], o.factory[3]));
            assert!(north(c.start[0], c.start[2]));
            println!(
                "NORTH seed {seed}: the hospital's doors ({:.1}, {:.1}); the auto shop's terminal ({:.1}, {:.1}); the factory {:?}; where players start ({:.1}, {:.1}); the ramps {:?}",
                h.doors[0],
                h.doors[2],
                s.kiosk[0],
                s.kiosk[2],
                o.factory,
                c.start[0],
                c.start[2],
                c.ramps.iter().map(|r| (r.0.x, r.0.z)).collect::<Vec<_>>()
            );
        }
    }
}
