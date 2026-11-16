//! How lit the town is (D-100): the light of every lamp, lit window, sign and fire in the city,
//! worked out on the ground as the page bakes it (`lightShare` in the page: each light's
//! strength, reach, fall-off, spot cone and the hard shadows of the walls and buildings near it),
//! weighed by how bright its colour looks. The moon lights everywhere alike (no moon shadows,
//! D-20), and so does the page's ambient light, so both are left out: what this map tells apart is
//! lamp-lit ground from the dark between. (D-121 made the moon stronger and kept the ambient at its
//! moon-up level all night; the lamps, and so this map, are as they were.)
//!
//! It is made a tile at a time where something asks (`at`), and a light the page puts out (a lamp
//! post knocked down, a fire barrel moved: the game's `dead_lights`) is taken out of it again
//! (`sync`).

use crate::city::{City, Part};
use glam::{Quat, Vec3};

/// A cell of the map (m) and a tile's side (cells): the page bins its lights by 16 m too.
pub(crate) const CELL: f32 = 1.0;
const TILE: i32 = 16;
/// The map's extent, tiles: x from `-ORIGIN` tiles, z the same (as the walk grid's, -512 to
/// 1,536 m east, -512 to 512 m north).
const ORIGIN: i32 = 32;
const TILES_X: i32 = 128;
const TILES_Z: i32 = 64;
/// The page's light gain and how it turns a light's range into its reach and fall-off
/// (`buildCity`: `I: l.i * LIGHT_GAIN, R: l.r * 1.15, K: l.r * 0.62`).
const GAIN: f32 = 1.9;
const REACH: f32 = 1.15;
const FALL: f32 = 0.62;
/// The height the ground is lit at (m).
const GROUND: f32 = 0.05;
/// Ground lit by the lamps less than this is dark: when set (D-100), a quarter of what the full
/// moon gave level ground (the page's moon was 1.1 strong then; D-121 made it 1.4). The moon and
/// the ambient light all level ground alike, so a place's lamp light alone says whether it looks
/// darker than the ground about it, whatever the moon is doing.
pub(crate) const DARK: f32 = 0.05;

struct Lamp {
    p: Vec3,
    /// Its strength times how bright its colour looks, its reach squared and fall-off squared.
    i: f32,
    r: f32,
    k2: f32,
    dir: Option<Vec3>,
    co: f32,
    ci: f32,
    /// The walls and buildings near it that cast its shadows (found when first needed).
    occ: Option<Vec<u32>>,
    out: bool,
}

/// The light on the town's ground, a tile at a time.
pub(crate) struct LightMap {
    lamps: Vec<Lamp>,
    occ: Vec<[f32; 6]>,
    /// A turned one's turn undone and its box in its own frame (a layout's plot set down turned,
    /// D-180); none for one square to the town.
    turned: Vec<Option<(Quat, [f32; 6])>>,
    /// The lamps reaching each tile.
    bins: Vec<Vec<u32>>,
    tiles: Vec<Option<Box<[f32]>>>,
    /// How many of the game's dead lights are taken out.
    dead: usize,
    /// Tiles worked out in all.
    pub(crate) built: u32,
}

/// sRGB to linear, as three.js reads a hex colour.
fn linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// How bright a colour looks (its luminance, from `#rrggbb`).
fn luminance(hex: &str) -> f32 {
    let h = hex.trim_start_matches('#');
    let ch = |k: usize| {
        u8::from_str_radix(h.get(k..k + 2).unwrap_or("ff"), 16).unwrap_or(255) as f32 / 255.0
    };
    0.2126 * linear(ch(0)) + 0.7152 * linear(ch(2)) + 0.0722 * linear(ch(4))
}

fn smooth(x: f32) -> f32 {
    x * x * (3.0 - 2.0 * x)
}

fn slot(tx: i32, tz: i32) -> Option<usize> {
    let (x, z) = (tx + ORIGIN, tz + ORIGIN);
    ((0..TILES_X).contains(&x) && (0..TILES_Z).contains(&z)).then(|| (z * TILES_X + x) as usize)
}

impl LightMap {
    /// The map of `city`'s lights, nothing worked out yet.
    pub(crate) fn new(city: &City) -> Self {
        let lamps: Vec<Lamp> = city
            .lights
            .iter()
            .map(|l| Lamp {
                p: Vec3::new(l.x, l.y, l.z),
                i: l.i * GAIN * luminance(&l.color),
                r: l.r * REACH,
                k2: (l.r * FALL).powi(2),
                dir: l.dir.map(Vec3::from),
                co: l.co,
                ci: l.ci,
                occ: None,
                out: false,
            })
            .collect();
        // what casts the lights' shadows, as the page has it: the walls and buildings (a box at
        // least 3 m tall and half a metre thick), and a ceiling however thin
        // (and the plots re-made, D-176)
        let mut occ: Vec<[f32; 6]> = city
            .parts
            .iter()
            .chain(city.plots.iter().flat_map(|f| f.parts.iter()))
            .filter_map(|p| match p {
                Part::Box { b, s, .. }
                    if (b[4] - b[1] >= 3.0 && (b[3] - b[0]).min(b[5] - b[2]) >= 0.5)
                        || s == "ceiling" =>
                {
                    Some(*b)
                }
                _ => None,
            })
            .collect();
        let mut turned: Vec<Option<(Quat, [f32; 6])>> = vec![None; occ.len()];
        // (a re-made plot's boxes turned about the upright, as a layout's plots stand, D-180)
        for p in city.plots.iter().flat_map(|f| f.parts.iter()) {
            let Part::Rbox { c, h, q, s, .. } = p else {
                continue;
            };
            let tall = 2.0 * h[1] >= 3.0 && 2.0 * h[0].min(h[2]) >= 0.5;
            if !(tall || s == "ceiling") || q[0].abs() > 1e-4 || q[2].abs() > 1e-4 {
                continue;
            }
            let rot = Quat::from_xyzw(q[0], q[1], q[2], q[3]).normalize();
            let (c, h) = (Vec3::from(*c), Vec3::from(*h));
            let lc = rot.inverse() * c;
            let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
            for k in 0..8 {
                let corner = Vec3::new(
                    if k & 1 == 0 { -h.x } else { h.x },
                    if k & 2 == 0 { -h.y } else { h.y },
                    if k & 4 == 0 { -h.z } else { h.z },
                );
                let w = c + rot * corner;
                lo = lo.min(w);
                hi = hi.max(w);
            }
            occ.push([lo.x, lo.y, lo.z, hi.x, hi.y, hi.z]);
            turned.push(Some((
                rot.inverse(),
                [
                    lc.x - h.x,
                    lc.y - h.y,
                    lc.z - h.z,
                    lc.x + h.x,
                    lc.y + h.y,
                    lc.z + h.z,
                ],
            )));
        }
        let mut bins = vec![Vec::new(); (TILES_X * TILES_Z) as usize];
        let side = TILE as f32 * CELL;
        for (i, l) in lamps.iter().enumerate() {
            let (a, b) = (
                ((l.p.x - l.r) / side).floor() as i32,
                ((l.p.x + l.r) / side).floor() as i32,
            );
            let (c, d) = (
                ((l.p.z - l.r) / side).floor() as i32,
                ((l.p.z + l.r) / side).floor() as i32,
            );
            for tz in c..=d {
                for tx in a..=b {
                    if let Some(s) = slot(tx, tz) {
                        bins[s].push(i as u32);
                    }
                }
            }
        }
        LightMap {
            lamps,
            occ,
            turned,
            bins,
            tiles: (0..TILES_X * TILES_Z).map(|_| None).collect(),
            dead: 0,
            built: 0,
        }
    }

    /// How lit the ground is at `p` (its cell's middle): the page's units, weighed by how bright
    /// each light's colour looks.
    pub(crate) fn at(&mut self, p: Vec3) -> f32 {
        let (cx, cz) = ((p.x / CELL).floor() as i32, (p.z / CELL).floor() as i32);
        let (tx, tz) = (cx.div_euclid(TILE), cz.div_euclid(TILE));
        let Some(s) = slot(tx, tz) else {
            return 0.0;
        };
        if self.tiles[s].is_none() {
            self.work(s, tx, tz);
        }
        let i = (cz.rem_euclid(TILE) * TILE + cx.rem_euclid(TILE)) as usize;
        self.tiles[s].as_ref().map_or(0.0, |t| t[i])
    }

    /// How lit the ground is at `p` exactly (not its cell), with `extra` boxes casting shadows
    /// as well (a building not made yet).
    pub(crate) fn at_with(&mut self, p: Vec3, extra: &[[f32; 6]]) -> f32 {
        let side = TILE as f32 * CELL;
        let Some(s) = slot((p.x / side).floor() as i32, (p.z / side).floor() as i32) else {
            return 0.0;
        };
        let list = self.bins[s].clone();
        self.near(&list);
        let at = p.with_y(GROUND);
        let mut sum = 0.0;
        for &i in &list {
            let l = &self.lamps[i as usize];
            if l.out {
                continue;
            }
            let w = self.share(l, at);
            if w > 0.0 && !extra.iter().any(|b| shades(b, at, l.p)) {
                sum += w;
            }
        }
        sum
    }

    /// Every tile from `lo` to `hi` worked out now (a tile asked for mid-plan cost a planning tick
    /// a third of a millisecond each).
    pub(crate) fn warm(&mut self, lo: Vec3, hi: Vec3) {
        let side = TILE as f32 * CELL;
        for tz in (lo.z / side).floor() as i32..=(hi.z / side).floor() as i32 {
            for tx in (lo.x / side).floor() as i32..=(hi.x / side).floor() as i32 {
                if let Some(s) = slot(tx, tz) {
                    if self.tiles[s].is_none() {
                        self.work(s, tx, tz);
                    }
                }
            }
        }
    }

    /// Whether `p` is dark (`DARK`).
    pub(crate) fn dark(&mut self, p: Vec3) -> bool {
        self.at(p) < DARK
    }

    /// The game's dead lights taken out: the tiles each reached are worked out again when next
    /// asked.
    pub(crate) fn sync(&mut self, dead: &[usize]) {
        while self.dead < dead.len() {
            let i = dead[self.dead];
            self.dead += 1;
            let Some(l) = self.lamps.get_mut(i) else {
                continue;
            };
            if l.out {
                continue;
            }
            l.out = true;
            let side = TILE as f32 * CELL;
            let (p, r) = (l.p, l.r);
            for tz in ((p.z - r) / side).floor() as i32..=((p.z + r) / side).floor() as i32 {
                for tx in ((p.x - r) / side).floor() as i32..=((p.x + r) / side).floor() as i32 {
                    if let Some(s) = slot(tx, tz) {
                        self.tiles[s] = None;
                    }
                }
            }
        }
    }

    /// A tile worked out: every cell's light from the lamps reaching it.
    fn work(&mut self, s: usize, tx: i32, tz: i32) {
        let list = self.bins[s].clone();
        self.near(&list);
        let mut t = vec![0.0f32; (TILE * TILE) as usize].into_boxed_slice();
        self.fill(tx, tz, &list, &mut t);
        self.tiles[s] = Some(t);
        self.built += 1;
    }

    /// Each of `list`'s lamps given the walls near it, if it has not been.
    fn near(&mut self, list: &[u32]) {
        for &i in list {
            if self.lamps[i as usize].occ.is_none() {
                let l = &self.lamps[i as usize];
                let (p, r) = (l.p, l.r);
                let near: Vec<u32> = self
                    .occ
                    .iter()
                    .enumerate()
                    .filter(|(_, o)| {
                        o[0] < p.x + r
                            && o[3] > p.x - r
                            && o[1] < p.y + r
                            && o[4] > p.y - r
                            && o[2] < p.z + r
                            && o[5] > p.z - r
                    })
                    .map(|(k, _)| k as u32)
                    .collect();
                self.lamps[i as usize].occ = Some(near);
            }
        }
    }

    /// Every cell of tile (`tx`, `tz`) lit by `list`'s lamps.
    fn fill(&self, tx: i32, tz: i32, list: &[u32], t: &mut [f32]) {
        for iz in 0..TILE {
            for ix in 0..TILE {
                let at = Vec3::new(
                    ((tx * TILE + ix) as f32 + 0.5) * CELL,
                    GROUND,
                    ((tz * TILE + iz) as f32 + 0.5) * CELL,
                );
                let mut sum = 0.0;
                for &i in list {
                    let l = &self.lamps[i as usize];
                    if !l.out {
                        sum += self.share(l, at);
                    }
                }
                t[(iz * TILE + ix) as usize] = sum;
            }
        }
    }

    /// One light's share at a point of level ground (the page's `lightShare`, its normal up).
    fn share(&self, l: &Lamp, p: Vec3) -> f32 {
        let d = l.p - p;
        let d2 = d.length_squared();
        if d2 >= l.r * l.r {
            return 0.0;
        }
        let dist = d2.sqrt() + 1e-6;
        let to = d / dist;
        let ndl = to.y;
        if ndl <= -0.1 {
            return 0.0;
        }
        let ndl = (ndl + 0.1) / 1.1;
        let q = 1.0 - d2 / (l.r * l.r);
        let mut w = l.i * ndl * q * q / (1.0 + d2 / l.k2);
        if let Some(dir) = l.dir {
            let c = -to.dot(dir);
            if c <= l.co {
                return 0.0;
            }
            if c < l.ci {
                w *= smooth((c - l.co) / (l.ci - l.co));
            }
        }
        if w < 0.004 {
            return 0.0;
        }
        // hard shadows: the way from the ground to the light against every box near the light
        for &k in l.occ.as_deref().unwrap_or(&[]) {
            let shaded = match &self.turned[k as usize] {
                Some((undo, b)) => shades(b, *undo * p, *undo * l.p),
                None => shades(&self.occ[k as usize], p, l.p),
            };
            if shaded {
                return 0.0;
            }
        }
        w
    }
}

/// Whether box `b` stands between the ground at `p` and a light at `l` (the page's hard
/// shadow: the way from just over the ground to the light, against the box).
fn shades(b: &[f32; 6], p: Vec3, l: Vec3) -> bool {
    let o = p + Vec3::Y * 0.06;
    let sd = l - o;
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    for a in 0..3 {
        let (oa, sa, lo, hi) = (o[a], sd[a], b[a], b[a + 3]);
        if sa.abs() < 1e-9 {
            if oa < lo || oa > hi {
                return false;
            }
        } else {
            let (mut ta, mut tb) = ((lo - oa) / sa, (hi - oa) / sa);
            if ta > tb {
                std::mem::swap(&mut ta, &mut tb);
            }
            t0 = t0.max(ta);
            t1 = t1.min(tb);
            if t0 > t1 {
                return false;
            }
        }
    }
    t1 > 0.002 && t0 < 0.995
}
