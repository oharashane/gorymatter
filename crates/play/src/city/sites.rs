//! Places as sites (D-180's stage 4): a place is built where it has always stood, then set down as
//! a whole on its site, turned by quarter turns about the world's origin and shifted (`Site`).
//! Everything it made goes with it: its parts, lights, glows, signs, things, cars, posts, crates,
//! hulls, homes and its records (`Gen::move_since`). Quarter turns keep every box square to the
//! town, so what reads the town as boxes (the light map, the raised places, the zombies' map, the
//! screens' map) reads a moved place as it reads any other. With no site moved the town is made as
//! it always was, to the bit (nothing here runs).
//!
//! Nothing here draws from the town's random numbers.

use super::*;

/// Where a place stands: `turn` quarter turns about the world's origin (from +x toward +z), then
/// `shift` (m, on the half metre).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Site {
    pub turn: u8,
    pub shift: Vec3,
}

impl Site {
    /// The place where it was built.
    pub const HOME: Site = Site {
        turn: 0,
        shift: Vec3::ZERO,
    };

    /// A site shifted by (x, z), unturned.
    pub fn shifted(x: f32, z: f32) -> Site {
        Site {
            turn: 0,
            shift: Vec3::new(x, 0.0, z),
        }
    }

    /// A site turned `turn` quarter turns about the world's origin, unshifted (the town's turn,
    /// D-180's stage 4b).
    pub fn turned(turn: u8) -> Site {
        Site {
            turn: turn % 4,
            shift: Vec3::ZERO,
        }
    }

    /// This site, then `outer` after it: a place set down here and the whole then set down on
    /// `outer` (a layout's place on its site, the town turned under it).
    pub fn then(&self, outer: Site) -> Site {
        Site {
            turn: (self.turn + outer.turn) % 4,
            shift: outer.way(self.shift) + outer.shift,
        }
    }

    /// The site that undoes this one.
    pub fn undo(&self) -> Site {
        let back = Site::turned((4 - self.turn % 4) % 4);
        Site {
            turn: back.turn,
            shift: -back.way(self.shift),
        }
    }

    /// Whether it leaves the place where it was built.
    pub fn is_home(&self) -> bool {
        self.turn % 4 == 0 && self.shift == Vec3::ZERO
    }

    /// Its turn (radians, from +x toward +z).
    pub fn angle(&self) -> f32 {
        (self.turn % 4) as f32 * std::f32::consts::FRAC_PI_2
    }

    /// A way turned with it.
    pub fn way(&self, v: Vec3) -> Vec3 {
        match self.turn % 4 {
            0 => v,
            1 => Vec3::new(-v.z, v.y, v.x),
            2 => Vec3::new(-v.x, v.y, -v.z),
            _ => Vec3::new(v.z, v.y, -v.x),
        }
    }

    /// A point set down with it.
    pub fn point(&self, p: Vec3) -> Vec3 {
        self.way(p) + self.shift
    }

    /// A point (x, y, z) as an array, set down with it.
    pub fn at(&self, p: [f32; 3]) -> [f32; 3] {
        self.point(Vec3::from(p)).into()
    }

    /// A rect (x0, z0, x1, z1) set down with it.
    pub fn rect(&self, r: [f32; 4]) -> [f32; 4] {
        let (a, b) = (
            self.point(Vec3::new(r[0], 0.0, r[1])),
            self.point(Vec3::new(r[2], 0.0, r[3])),
        );
        [a.x.min(b.x), a.z.min(b.z), a.x.max(b.x), a.z.max(b.z)]
    }

    /// A box (x0, y0, z0, x1, y1, z1) set down with it.
    pub fn bx(&self, b: [f32; 6]) -> [f32; 6] {
        let (p, q) = (
            self.point(Vec3::new(b[0], b[1], b[2])),
            self.point(Vec3::new(b[3], b[4], b[5])),
        );
        [
            p.x.min(q.x),
            p.y.min(q.y),
            p.z.min(q.z),
            p.x.max(q.x),
            p.y.max(q.y),
            p.z.max(q.z),
        ]
    }

    /// Its turn as a rotation about the upright (as `daily::turn_city` turns a plot).
    pub fn quat(&self) -> Quat {
        Quat::from_rotation_y(-self.angle())
    }

    /// A yaw turned with it, where a yaw grows the other way round (a car's, a loose thing's: its
    /// way (cos, -sin)).
    pub fn yaw(&self, yaw: f32) -> f32 {
        yaw - self.angle()
    }

    /// A heading in degrees turned with it (0 along +Z, 90 along +X: a home's, a bay's).
    pub fn heading(&self, h: f32) -> f32 {
        h - 90.0 * (self.turn % 4) as f32
    }
}

/// Where everything made from here on starts in each of the town's lists.
#[derive(Clone)]
pub(super) struct Since {
    made: Made,
    things: usize,
    posts: usize,
    barrels: usize,
    cars: usize,
    crates: usize,
    loose: usize,
    solids: usize,
    foot: usize,
    homes: usize,
    parked: usize,
    wrecks: usize,
    cops: usize,
    chargers: usize,
    helipads: usize,
    help: usize,
    alleys: usize,
    raised: usize,
    rooms: usize,
}

/// Whether `p` stands in `within` (x0, z0, x1, z1), or there is no `within`.
fn inside(within: Option<[f32; 4]>, p: Vec3) -> bool {
    within.is_none_or(|r| p.x >= r[0] && p.x <= r[2] && p.z >= r[1] && p.z <= r[3])
}

/// A part's middle (where it stands, for `within`).
fn middle_of(p: &Part) -> Option<Vec3> {
    Some(match p {
        Part::Box { b, .. } => Vec3::new(b[0] + b[3], b[1] + b[4], b[2] + b[5]) * 0.5,
        Part::Rbox { c, .. } => Vec3::from(*c),
        Part::Quad { p0, u, v, .. } => Vec3::from(*p0) + (Vec3::from(*u) + Vec3::from(*v)) * 0.5,
        Part::Cyl { x, y, z, .. } | Part::Cone { x, y, z, .. } => Vec3::new(*x, *y, *z),
        Part::Surface { v, .. } => {
            v.iter().fold(Vec3::ZERO, |m, p| m + Vec3::from(*p)) / v.len().max(1) as f32
        }
        Part::Corner { x, z, .. } => Vec3::new(*x, 0.0, *z),
        Part::Gone => return None,
    })
}

impl Gen {
    /// Where everything made from here on starts.
    pub(super) fn since(&self) -> Since {
        Since {
            made: self.mark(),
            things: self.c.things.len(),
            posts: self.c.posts.len(),
            barrels: self.c.barrels.len(),
            cars: self.c.cars.len(),
            crates: self.c.crates.len(),
            loose: self.c.loose.len(),
            solids: self.c.solids.len(),
            foot: self.c.foot.len(),
            homes: self.c.homes.len(),
            parked: self.c.parked.len(),
            wrecks: self.c.wrecks.len(),
            cops: self.c.cops.len(),
            chargers: self.c.chargers.len(),
            helipads: self.c.helipads.len(),
            help: self.c.help.len(),
            alleys: self.c.alleys.len(),
            raised: self.c.raised.len(),
            rooms: self.c.rooms.len(),
        }
    }

    /// Everything made since `from` set down on `site`; with `within`, only what stands in it (x0,
    /// z0, x1, z1: another place made in the middle of this one in the town's order, the auto
    /// shop in the north district while the court house's block is made, stays where it is).
    pub(super) fn move_since(&mut self, from: &Since, within: Option<[f32; 4]>, site: Site) {
        if site.is_home() {
            return;
        }
        let now = self.since();
        let q = site.quat();
        // the parts
        for i in from.made.parts.0..now.made.parts.0 {
            if !middle_of(&self.c.parts[i]).is_some_and(|m| inside(within, m)) {
                continue;
            }
            let part = &mut self.c.parts[i];
            match part {
                Part::Box { b, .. } => *b = site.bx(*b),
                Part::Rbox { c, q: r, .. } => {
                    *c = site.at(*c);
                    let n = q * Quat::from_xyzw(r[0], r[1], r[2], r[3]);
                    *r = [n.x, n.y, n.z, n.w];
                }
                Part::Quad { p0, u, v, n, .. } => {
                    *p0 = site.at(*p0);
                    *u = site.way(Vec3::from(*u)).into();
                    *v = site.way(Vec3::from(*v)).into();
                    *n = site.way(Vec3::from(*n)).into();
                }
                Part::Cyl { x, y, z, .. } | Part::Cone { x, y, z, .. } => {
                    let p = site.point(Vec3::new(*x, *y, *z));
                    (*x, *y, *z) = (p.x, p.y, p.z);
                }
                Part::Surface { v, .. } => {
                    for p in v.iter_mut() {
                        *p = site.at(*p);
                    }
                }
                Part::Corner { x, z, a0, .. } => {
                    let p = site.point(Vec3::new(*x, 0.0, *z));
                    (*x, *z) = (p.x, p.z);
                    *a0 += site.angle();
                }
                Part::Gone => {}
            }
        }
        // the lights, glows, halos, signs and glowing boxes
        for i in from.made.lights.0..now.made.lights.0 {
            {
                let l = &self.c.lights[i];
                if !inside(within, Vec3::new(l.x, l.y, l.z)) {
                    continue;
                }
            }
            let l = &mut self.c.lights[i];
            let p = site.point(Vec3::new(l.x, l.y, l.z));
            (l.x, l.y, l.z) = (p.x, p.y, p.z);
            if let Some(d) = l.dir.as_mut() {
                *d = site.way(Vec3::from(*d)).into();
            }
        }
        // (a glowing triangle whole, its middle in `within`: the marks count triangles, nine
        // numbers each; until D-180's stage 4b addition only each one's first corner moved)
        for ch in 0..self.c.emis.len() {
            for i in from.made.emis[ch].0..now.made.emis[ch].0 {
                {
                    let p = &self.c.emis[ch].p[9 * i..9 * i + 9];
                    let m =
                        Vec3::new(p[0] + p[3] + p[6], p[1] + p[4] + p[7], p[2] + p[5] + p[8]) / 3.0;
                    if !inside(within, m) {
                        continue;
                    }
                }
                for p in self.c.emis[ch].p[9 * i..9 * i + 9].chunks_mut(3) {
                    let w = site.point(Vec3::new(p[0], p[1], p[2]));
                    (p[0], p[1], p[2]) = (w.x, w.y, w.z);
                }
            }
        }
        for ch in 0..self.c.halos.len() {
            for i in from.made.halos[ch].0..now.made.halos[ch].0 {
                {
                    let p = &self.c.halos[ch].p[3 * i..3 * i + 3];
                    if !inside(within, Vec3::new(p[0], p[1], p[2])) {
                        continue;
                    }
                }
                let p = &mut self.c.halos[ch].p[3 * i..3 * i + 3];
                let w = site.point(Vec3::new(p[0], p[1], p[2]));
                (p[0], p[1], p[2]) = (w.x, w.y, w.z);
            }
        }
        for i in from.made.signs.0..now.made.signs.0 {
            {
                let g = &self.c.signs[i];
                if !inside(within, Vec3::new(g.x, g.y, g.z)) {
                    continue;
                }
            }
            let s = &mut self.c.signs[i];
            let p = site.point(Vec3::new(s.x, s.y, s.z));
            (s.x, s.y, s.z) = (p.x, p.y, p.z);
            let n = site.way(Vec3::new(s.nx, 0.0, s.nz));
            (s.nx, s.nz) = (n.x, n.z);
        }
        for i in from.made.glows.0..now.made.glows.0 {
            {
                let g = self.c.glow_boxes[i];
                if !inside(within, Vec3::new(g[0] + g[3], 0.0, g[2] + g[5]) * 0.5) {
                    continue;
                }
            }
            self.c.glow_boxes[i] = site.bx(self.c.glow_boxes[i]);
        }
        // what stands on them
        for i in from.things..now.things {
            if !self.c.things[i].anchor.is_none_or(|a| inside(within, a)) {
                continue;
            }
            let t = &mut self.c.things[i];
            t.anchor = t.anchor.map(|a| site.point(a));
        }
        for i in from.posts..now.posts {
            if !inside(within, self.c.posts[i].base) {
                continue;
            }
            let p = &mut self.c.posts[i];
            p.base = site.point(p.base);
            p.head = site.point(p.head);
            p.head2 = p.head2.map(|h| site.point(h));
        }
        for i in from.barrels..now.barrels {
            if !inside(within, self.c.barrels[i].at) {
                continue;
            }
            self.c.barrels[i].at = site.point(self.c.barrels[i].at);
        }
        for i in from.cars..now.cars {
            if !inside(within, self.c.cars[i].at) {
                continue;
            }
            let k = &mut self.c.cars[i];
            k.at = site.point(k.at);
            k.yaw = site.yaw(k.yaw);
        }
        for i in from.crates..now.crates {
            if !inside(within, self.c.crates[i]) {
                continue;
            }
            self.c.crates[i] = site.point(self.c.crates[i]);
        }
        for i in from.loose..now.loose {
            if !inside(within, self.c.loose[i].at) {
                continue;
            }
            let l = &mut self.c.loose[i];
            l.at = site.point(l.at);
            l.yaw = site.yaw(l.yaw);
        }
        for i in from.solids..now.solids {
            {
                let v = &self.c.solids[i];
                let m =
                    v.iter().fold(Vec3::ZERO, |m, p| m + Vec3::from(*p)) / v.len().max(1) as f32;
                if !inside(within, m) {
                    continue;
                }
            }
            for p in self.c.solids[i].iter_mut() {
                *p = site.at(*p);
            }
        }
        for i in from.foot..now.foot {
            {
                let f = self.c.foot[i];
                if !inside(within, Vec3::new(f[0] + f[2], 0.0, f[1] + f[3]) * 0.5) {
                    continue;
                }
            }
            self.c.foot[i] = site.rect(self.c.foot[i]);
        }
        for i in from.homes..now.homes {
            if !inside(within, Vec3::from(self.c.homes[i].at)) {
                continue;
            }
            let h = &mut self.c.homes[i];
            h.at = site.at(h.at);
            h.heading = site.heading(h.heading);
        }
        for i in from.parked..now.parked {
            if !inside(within, self.c.parked[i].at) {
                continue;
            }
            let p = &mut self.c.parked[i];
            p.at = site.point(p.at);
            p.heading = site.heading(p.heading);
        }
        for i in from.wrecks..now.wrecks {
            if !inside(within, self.c.wrecks[i].0) {
                continue;
            }
            let w = &mut self.c.wrecks[i];
            *w = (site.point(w.0), site.yaw(w.1));
        }
        for i in from.cops..now.cops {
            if !inside(within, self.c.cops[i].at) {
                continue;
            }
            let c = &mut self.c.cops[i];
            c.at = site.point(c.at);
            c.yaw = site.yaw(c.yaw);
        }
        for i in from.chargers..now.chargers {
            if !inside(within, Vec3::from(self.c.chargers[i].at)) {
                continue;
            }
            let c = &mut self.c.chargers[i];
            c.at = site.at(c.at);
            c.plug = site.at(c.plug);
            let f = site.way(Vec3::new(c.face[0], 0.0, c.face[1]));
            c.face = [f.x, f.z];
        }
        for i in from.helipads..now.helipads {
            if !inside(within, Vec3::from(self.c.helipads[i].at)) {
                continue;
            }
            let h = &mut self.c.helipads[i];
            h.at = site.at(h.at);
            h.heading = site.heading(h.heading);
        }
        for i in from.help..now.help {
            if !inside(within, self.c.help[i].0) {
                continue;
            }
            let h = &mut self.c.help[i];
            *h = (site.point(h.0), site.way(h.1));
        }
        for i in from.alleys..now.alleys {
            if !inside(within, self.c.alleys[i].middle()) {
                continue;
            }
            let a = &mut self.c.alleys[i];
            a.ends = a.ends.map(|e| site.point(e));
            for w in a.walls.iter_mut() {
                *w = site.bx(*w);
            }
        }
        for i in from.raised..now.raised {
            if !inside(within, self.c.raised[i].face) {
                continue;
            }
            let r = &mut self.c.raised[i];
            r.rect = site.rect(r.rect);
            r.face = site.point(r.face);
            r.out = site.way(r.out);
        }
        // the rooms and their doors (D-186's addition)
        for i in from.rooms..now.rooms {
            {
                let f = self.c.rooms[i].rect;
                if !inside(within, Vec3::new(f[0] + f[2], 0.0, f[1] + f[3]) * 0.5) {
                    continue;
                }
            }
            let r = &mut self.c.rooms[i];
            r.rect = site.rect(r.rect);
            r.open = r.open.map(|o| site.rect(o));
            for d in r.doors.iter_mut() {
                d.at = site.point(d.at);
                d.out = site.way(d.out);
            }
        }
    }
}

impl Gen {
    /// The town made since `from` turned whole on `town` (D-180's stage 4b): everything standing in
    /// the town's square (not what its places made out in the district in the town's order: the
    /// auto shop, the car lot at the dealership), and what the town keeps of itself besides: its
    /// blocks, lots, plots, plan, start and spell circle.
    pub(super) fn turn_town(&mut self, from: &Since, town: Site) {
        let h = self.c.half;
        self.move_since(from, Some([-h, -h, h, h]), town);
        if let Some(d) = self.c.diner.as_mut() {
            d.moved(town);
        }
        self.turn_kept(town);
    }

    /// What the town keeps of itself besides its lists, turned on `site`: its start in the street,
    /// the players' start, the spell circle, the tour, its blocks, lots, plots and plan.
    fn turn_kept(&mut self, town: Site) {
        let c = &mut self.c;
        c.spawn = town.at(c.spawn);
        c.start = town.at(c.start);
        c.crystal = c.crystal.map(|p| town.at(p));
        if let Some(t) = c.tour.as_mut() {
            let m = town.point(Vec3::new(t.c[0], 0.0, t.c[1]));
            t.c = [m.x, m.z];
        }
        let poly = |v: &mut Vec<[f32; 2]>| {
            for p in v.iter_mut() {
                let w = town.point(Vec3::new(p[0], 0.0, p[1]));
                *p = [w.x, w.z];
            }
        };
        for b in c.gen_blocks.iter_mut() {
            *b = town.rect(*b);
        }
        for l in c.lots.iter_mut() {
            l.rect = town.rect(l.rect);
            l.block = town.rect(l.block);
        }
        c.layout_blocks.iter_mut().for_each(poly);
        c.layout_islands.iter_mut().for_each(poly);
        for p in c.layout_plots.iter_mut() {
            // (a plot's rect and block are in its frame; a square plot's frame is the world's)
            if p.is_square() {
                p.block = town.rect(p.block);
                p.rect = town.rect(p.rect);
            } else {
                p.origin = town.point(p.origin);
                p.turn += town.angle();
            }
        }
        if let Some(g) = c.layout_graph.as_mut() {
            for n in g.nodes.iter_mut() {
                *n = town.point(*n);
            }
        }
    }
}

/// Where each place that may move stands (D-180's stage 4).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sites {
    /// The court house and the burger place's block (`PLACES_BLOCK`).
    pub court: Site,
    /// The middle block: the corner building, the billboard, the paving where the hospital stood.
    pub middle: Site,
    /// The town's quarter turns inside the ring (D-180's stage 4b): its plan, its blocks and its
    /// places turned about the world's origin under the highway, the race track and its pits, the
    /// north district with the spawn and the hospital, the factory, the dealership and the
    /// outskirts, which stand as one site where they always stood. `court` and `middle` above
    /// carry it.
    pub town: u8,
    /// The hospital's block with the plaza, the fountain and the start (D-180's stage 4b addition):
    /// at home in the north district, or on one of the three places for it on the open band west
    /// of the town (`HOSPITAL_SITES`). Not turned with the town: it is the ring's.
    pub hospital: Site,
}

impl Sites {
    /// The town's turn as a site.
    pub fn town_site(&self) -> Site {
        Site::turned(self.town)
    }
}

/// Where the hospital's block may stand (D-180's stage 4b addition; the owner, 2026-11-23: "spawn
/// and hospital move as their own piece yes"): at home in the north district between the two
/// streets that run north (its front on the west one), and turned a quarter onto the open band west
/// of the town between the streets that run west from it there (its front on the south one): by the
/// streets at z 41 and 123, at -41 and 41, and at -123 and -41. Each is a grid block's ground with
/// streets on three sides, its back to open ground, its front on a street of the drivers' roads.
pub const HOSPITAL_SITES: [Site; 4] = [
    Site::HOME,
    Site {
        turn: 1,
        shift: Vec3::new(0.0, 0.0, 82.0),
    },
    Site {
        turn: 1,
        shift: Vec3::ZERO,
    },
    Site {
        turn: 1,
        shift: Vec3::new(0.0, 0.0, -82.0),
    },
];

/// The hospital's site numbered `k` (any number, round the four).
pub fn hospital_site(k: u8) -> Site {
    HOSPITAL_SITES[(k % HOSPITAL_SITES.len() as u8) as usize]
}

/// Near home (D-180's stage 4b, second addition; the owner, 2026-11-25: "hospital should be near
/// home"): a site whose block's middle stands within this of the block's middle at home (m). Home
/// is the north district, where the hospital and the spawn stood before they moved; the spawn moves
/// with the hospital's block, so home is that place, not the spawn's.
pub const HOSPITAL_NEAR: f32 = 200.0;

/// How far site `k`'s block's middle stands from the block's middle at home (m).
pub fn hospital_from_home(k: u8) -> f32 {
    let [x0, z0, x1, z1] = super::north::HOSPITAL_BLOCK;
    let m = Vec3::new((x0 + x1) / 2.0, 0.0, (z0 + z1) / 2.0);
    hospital_site(k).point(m).distance(m)
}

/// Whether site `k` is free for the hospital's block (D-180's stage 4b, second addition): its
/// ground and its sidewalk clear of the town's blocks and of every place beyond the town that stands
/// where it always stands (the dealership, the auto shop's block, the factory and its yard, the
/// range, the junk yard, the freight and works yards and Dock Road, the off-road ground, the jump
/// ramps' run-up and run-out), and inside the highway. The places beyond the town do not move with a
/// layout or the town's turn, so neither does this; `layout_the_hospital_stands_whole_on_each_site`
/// checks it against every solid of every layout.
pub fn hospital_site_valid(k: u8) -> bool {
    let g = hospital_site(k).rect(super::north::HOSPITAL_GROUND);
    let meets = |r: [f32; 4]| g[0] < r[2] && g[2] > r[0] && g[1] < r[3] && g[3] > r[1];
    let ramps = {
        let z = super::north::RAMPS.map(|r| r[1]);
        let w = RAMP_WIDE / 2.0 + 2.0;
        [-300.0, z[0].min(z[1]) - w, -80.0, z[0].max(z[1]) + w]
    };
    let town = 112.0;
    let inside = HW_VERGE + 134.0 - 1.0;
    let taken = [
        [-town, -town, town, town],
        super::dealer::DEALER,
        super::north::SHOP_BLOCK,
        super::grow::FACTORY,
        super::base::YARD,
        super::base::RANGE_YARD,
        super::north::JUNK_YARD,
        super::grow::YARD,
        super::homes::WORKS_YARD,
        [
            -300.0,
            super::grow::DOCK_ROAD.0 - super::grow::DOCK_ROAD.1 / 2.0,
            300.0,
            super::grow::DOCK_ROAD.0 + super::grow::DOCK_ROAD.1 / 2.0,
        ],
        super::grow::OFFROAD[0],
        super::grow::OFFROAD[1],
        ramps,
    ];
    taken.iter().all(|r| !meets(*r)) && g.iter().all(|v| v.abs() < inside)
}

/// The hospital's site for a town made after one with it on `was` (D-180's stage 4b, second
/// addition): the nearest valid site to home within `HOSPITAL_NEAR` but the one it had (a full
/// regeneration still moves it, never twice running on one site, as stage 4b's addition has it);
/// if none, the nearest valid site but the one it had; if none, the one it had. Chosen by distance
/// alone, never by the seed: at home and the nearest place west it takes them in turn.
pub fn hospital_after(was: u8) -> u8 {
    let n = HOSPITAL_SITES.len() as u8;
    let mut order: Vec<u8> = (0..n)
        .filter(|&k| k != was && hospital_site_valid(k))
        .collect();
    order.sort_by(|a, b| hospital_from_home(*a).total_cmp(&hospital_from_home(*b)));
    order
        .iter()
        .copied()
        .find(|&k| hospital_from_home(k) <= HOSPITAL_NEAR)
        .or_else(|| order.first().copied())
        .unwrap_or(was)
}
