//! The spiders' wits, measured (D-100): how lit the town is, where its dark alleys are, the
//! spider's size on the walk grid, and the hunt before and after.
//!
//!     cargo test -p play --release prowl_ -- --ignored --nocapture

use super::*;
use crate::spider::tests::{AT, far_game};
use crate::tests::smart::{clear, feet, put};

/// The alleys' raster: a cell (m), and how far past the town's edge it reaches (m).
const RASTER: f32 = 0.5;
const RASTER_PAST: f32 = 12.0;
/// What counts in the raster: a box over `SOLID_TALL` m tall that starts under `SOLID_LOW` m
/// (anything a spider walks into); one over `WALL_TALL` m is a wall (an alley's side).
const SOLID_TALL: f32 = 1.0;
const SOLID_LOW: f32 = 2.0;
const WALL_TALL: f32 = 3.0;
/// An alley for a spider: a way between walls on both sides, `ALLEY_NARROW`..`ALLEY_WIDE` m
/// across (a spider's feet stand 4.5 m apart, D-100), at least `ALLEY_LONG` m long, dark; looked
/// for across it this far either side (m).
const ALLEY_NARROW: f32 = 4.6;
const ALLEY_WIDE: f32 = 11.0;
const ALLEY_LONG: f32 = 10.0;
const ALLEY_LOOK: f32 = 8.0;
/// Its middle's room to the nearest solid (m): the spider stands there.
const ALLEY_ROOM: f32 = 2.3;
/// Two alleys at least this far apart (m), and this far from where players start.
const ALLEYS_APART: f32 = 40.0;
const ALLEY_FROM_START: f32 = 30.0;

/// A dark way between walls a spider fits: its cells' middles, where a spider would stand,
/// which way it runs, how dark it is (the mean light of its cells), how wide and long (m).
#[derive(Clone, Debug)]
pub(crate) struct Alley {
    pub(crate) cells: Vec<Vec3>,
    pub(crate) lair: Vec3,
    pub(crate) along: Vec3,
    pub(crate) light: f32,
    pub(crate) width: f32,
    pub(crate) length: f32,
}

/// The town's solid boxes on a raster: 0 open, 1 solid, 2 a wall.
struct Raster {
    x0: f32,
    z0: f32,
    n: usize,
    cell: Vec<u8>,
}

impl Raster {
    fn of(city: &city::City) -> Self {
        let half = city.half + RASTER_PAST;
        let n = (2.0 * half / RASTER).ceil() as usize;
        let mut r = Raster {
            x0: -half,
            z0: -half,
            n,
            cell: vec![0; n * n],
        };
        for p in &city.parts {
            let city::Part::Box { b, .. } = p else {
                continue;
            };
            let tall = b[4] - b[1].max(0.0);
            if tall < SOLID_TALL || b[1] > SOLID_LOW {
                continue;
            }
            let v = if tall >= WALL_TALL { 2 } else { 1 };
            let (i0, j0) = r.index_of(b[0], b[2]);
            let (i1, j1) = r.index_of(b[3], b[5]);
            for j in j0..=j1 {
                for i in i0..=i1 {
                    let c = r.centre(i, j);
                    if c.x > b[0] && c.x < b[3] && c.z > b[2] && c.z < b[5] {
                        let k = j * n + i;
                        r.cell[k] = r.cell[k].max(v);
                    }
                }
            }
        }
        r
    }

    fn index_of(&self, x: f32, z: f32) -> (usize, usize) {
        let f = |v: f32, o: f32| (((v - o) / RASTER).floor().max(0.0) as usize).min(self.n - 1);
        (f(x, self.x0), f(z, self.z0))
    }

    fn centre(&self, i: usize, j: usize) -> Vec3 {
        Vec3::new(
            self.x0 + (i as f32 + 0.5) * RASTER,
            0.0,
            self.z0 + (j as f32 + 0.5) * RASTER,
        )
    }

    fn at(&self, i: i64, j: i64) -> u8 {
        if i < 0 || j < 0 || i >= self.n as i64 || j >= self.n as i64 {
            return 0;
        }
        self.cell[j as usize * self.n + i as usize]
    }

    /// From cell (i, j) along (di, dj) cells, how far (m) to the first solid cell (`walls`: a
    /// wall), and whether one was met within `most` m.
    fn reach(&self, i: usize, j: usize, di: i64, dj: i64, most: f32, walls: bool) -> (f32, bool) {
        let step = RASTER * ((di * di + dj * dj) as f32).sqrt();
        let mut d = 0.0;
        let (mut x, mut z) = (i as i64, j as i64);
        while d < most {
            x += di;
            z += dj;
            d += step;
            let v = self.at(x, z);
            if v >= if walls { 2 } else { 1 } {
                return (d - step * 0.5, true);
            }
        }
        (most, false)
    }
}

/// The town's dark alleys: ways between walls a spider fits, dark, long enough; the best (the
/// darkest, then the longest) first, each `ALLEYS_APART` from those before it and
/// `ALLEY_FROM_START` from where players start, none in `avoid` (the hospital's refuge, the car
/// lot).
pub(crate) fn find_alleys(
    city: &city::City,
    light: &mut dark::LightMap,
    avoid: &[[f32; 4]],
) -> Vec<Alley> {
    let r = Raster::of(city);
    let n = r.n;
    let start = Vec3::from(city.spawn);
    // each open cell: is it in an alley, and which way does the alley run
    let mut way = vec![0u8; n * n];
    let mut wide = vec![0.0f32; n * n];
    const AXES: [(i64, i64); 4] = [(1, 0), (0, 1), (1, 1), (1, -1)];
    let debug = std::env::var("PROWL_DEBUG").is_ok();
    let mut hist = [0u32; 24];
    let (mut open, mut roomy, mut walled) = (0u32, 0u32, 0u32);
    for j in 0..n {
        for i in 0..n {
            if r.cell[j * n + i] != 0 {
                continue;
            }
            let c = r.centre(i, j);
            if avoid.iter().any(|a| {
                c.x > a[0].min(a[2]) - 4.0
                    && c.x < a[0].max(a[2]) + 4.0
                    && c.z > a[1].min(a[3]) - 4.0
                    && c.z < a[1].max(a[3]) + 4.0
            }) {
                continue;
            }
            // (room for the spider: nothing solid within `ALLEY_ROOM` any way)
            let room = (0..8).all(|k| {
                let a = k as f32 * std::f32::consts::TAU / 8.0;
                let (di, dj) = (a.cos().round() as i64, a.sin().round() as i64);
                r.reach(i, j, di, dj, ALLEY_ROOM, false).0 >= ALLEY_ROOM - RASTER
            });
            open += 1;
            if !room {
                if debug {
                    // (the widths of walled ways too narrow for the room)
                    for &(di, dj) in &AXES {
                        let (a, wa) = r.reach(i, j, di, dj, ALLEY_LOOK, true);
                        let (b, wb) = r.reach(i, j, -di, -dj, ALLEY_LOOK, true);
                        if wa && wb {
                            hist[((a + b) as usize).min(23)] += 1;
                        }
                    }
                }
                continue;
            }
            roomy += 1;
            for (k, &(di, dj)) in AXES.iter().enumerate() {
                let (a, wa) = r.reach(i, j, di, dj, ALLEY_LOOK, true);
                let (b, wb) = r.reach(i, j, -di, -dj, ALLEY_LOOK, true);
                let across = a + b;
                if debug && wa && wb {
                    walled += 1;
                    hist[(across as usize).min(23)] += 1;
                }
                if !(wa && wb && (ALLEY_NARROW..=ALLEY_WIDE).contains(&across)) {
                    continue;
                }
                // (and open the other way: a way, not a pocket)
                let (pi, pj) = (-dj, di);
                let (c1, _) = r.reach(i, j, pi, pj, ALLEY_LONG, false);
                let (c2, _) = r.reach(i, j, -pi, -pj, ALLEY_LONG, false);
                if c1 + c2 < ALLEY_LONG {
                    continue;
                }
                if way[j * n + i] == 0 || across < wide[j * n + i] {
                    way[j * n + i] = k as u8 + 1;
                    wide[j * n + i] = across;
                }
            }
        }
    }
    if debug {
        eprintln!(
            "ALLEY DEBUG: open {open}, roomy {roomy}, walled both sides {walled}; widths (m) \
             {hist:?}; alley cells {}",
            way.iter().filter(|w| **w != 0).count()
        );
    }
    // the cells, in runs joined where they touch
    let mut seen = vec![false; n * n];
    let mut found: Vec<Alley> = Vec::new();
    for j0 in 0..n {
        for i0 in 0..n {
            if way[j0 * n + i0] == 0 || seen[j0 * n + i0] {
                continue;
            }
            let mut stack = vec![(i0, j0)];
            seen[j0 * n + i0] = true;
            let mut cells = Vec::new();
            let mut widths = 0.0;
            let mut axes = [0u32; 4];
            while let Some((i, j)) = stack.pop() {
                cells.push(r.centre(i, j));
                widths += wide[j * n + i];
                axes[way[j * n + i] as usize - 1] += 1;
                for (di, dj) in [(1i64, 0i64), (-1, 0), (0, 1), (0, -1)] {
                    let (x, z) = (i as i64 + di, j as i64 + dj);
                    if x < 0 || z < 0 || x >= n as i64 || z >= n as i64 {
                        continue;
                    }
                    let k = z as usize * n + x as usize;
                    if way[k] != 0 && !seen[k] {
                        seen[k] = true;
                        stack.push((x as usize, z as usize));
                    }
                }
            }
            // which way it runs: across its narrowest axis
            let k = (0..4).max_by_key(|&k| axes[k]).unwrap_or(0);
            let (di, dj) = AXES[k];
            let along = Vec3::new(-dj as f32, 0.0, di as f32).normalize();
            let proj: Vec<f32> = cells.iter().map(|c| c.dot(along)).collect();
            let length = proj.iter().copied().fold(f32::MIN, f32::max)
                - proj.iter().copied().fold(f32::MAX, f32::min)
                + RASTER;
            let lights: Vec<f32> = cells.iter().map(|c| light.at(*c)).collect();
            let mean = lights.iter().sum::<f32>() / lights.len() as f32;
            if debug && cells.len() > 8 {
                let mid = cells.iter().copied().sum::<Vec3>() / cells.len() as f32;
                eprintln!(
                    "ALLEY DEBUG run: {} cells about ({:.1}, {:.1}), {length:.1} m long, \
                     {:.1} wide, light {mean:.3}",
                    cells.len(),
                    mid.x,
                    mid.z,
                    widths / cells.len() as f32
                );
            }
            if length < ALLEY_LONG {
                continue;
            }
            if mean >= dark::DARK {
                continue;
            }
            // the lair: its darkest cell nearest its middle
            let mid = cells.iter().copied().sum::<Vec3>() / cells.len() as f32;
            let lair = cells
                .iter()
                .zip(&lights)
                .min_by(|a, b| {
                    let ka = a.1 * 40.0 + a.0.distance(mid);
                    let kb = b.1 * 40.0 + b.0.distance(mid);
                    ka.total_cmp(&kb)
                })
                .map(|(c, _)| *c)
                .unwrap_or(mid);
            found.push(Alley {
                width: widths / cells.len() as f32,
                cells,
                lair,
                along,
                light: mean,
                length,
            });
        }
    }
    found.sort_by(|a, b| {
        (b.length * (dark::DARK - b.light)).total_cmp(&(a.length * (dark::DARK - a.light)))
    });
    let mut kept: Vec<Alley> = Vec::new();
    for a in found {
        if a.lair.distance(start.with_y(0.0)) < ALLEY_FROM_START {
            continue;
        }
        if kept.iter().all(|k| k.lair.distance(a.lair) >= ALLEYS_APART) {
            kept.push(a);
        }
    }
    kept
}

/// Where pictures and traces go (gitignored).
pub(crate) fn runs() -> PathBuf {
    let d = repo_root().join("train/runs/spiders");
    std::fs::create_dir_all(&d).ok();
    d
}

/// A picture from above: `x0..x1` by `z0..z1` (m) at `px` pixels a metre, north (+z) up.
pub(crate) struct Picture {
    pub(crate) x0: f32,
    pub(crate) z1: f32,
    pub(crate) px: f32,
    pub(crate) w: usize,
    pub(crate) h: usize,
    pub(crate) rgb: Vec<[u8; 3]>,
}

impl Picture {
    pub(crate) fn new(x0: f32, z0: f32, x1: f32, z1: f32, px: f32) -> Self {
        let (w, h) = (((x1 - x0) * px) as usize, ((z1 - z0) * px) as usize);
        Picture {
            x0,
            z1,
            px,
            w,
            h,
            rgb: vec![[0, 0, 0]; w * h],
        }
    }

    /// The world point at a pixel's middle.
    pub(crate) fn world(&self, i: usize, j: usize) -> Vec3 {
        Vec3::new(
            self.x0 + (i as f32 + 0.5) / self.px,
            0.0,
            self.z1 - (j as f32 + 0.5) / self.px,
        )
    }

    pub(crate) fn pixel(&self, p: Vec3) -> Option<(usize, usize)> {
        let (i, j) = ((p.x - self.x0) * self.px, (self.z1 - p.z) * self.px);
        (i >= 0.0 && j >= 0.0 && (i as usize) < self.w && (j as usize) < self.h)
            .then(|| (i as usize, j as usize))
    }

    pub(crate) fn dot(&mut self, p: Vec3, r: f32, c: [u8; 3]) {
        let n = (r * self.px).ceil() as i32;
        if let Some((i, j)) = self.pixel(p) {
            for dj in -n..=n {
                for di in -n..=n {
                    if (di * di + dj * dj) as f32 > (r * self.px).powi(2) {
                        continue;
                    }
                    let (x, y) = (i as i32 + di, j as i32 + dj);
                    if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
                        self.rgb[y as usize * self.w + x as usize] = c;
                    }
                }
            }
        }
    }

    pub(crate) fn line(&mut self, a: Vec3, b: Vec3, r: f32, c: [u8; 3]) {
        let n = ((b - a).with_y(0.0).length() * self.px).ceil().max(1.0) as usize;
        for k in 0..=n {
            self.dot(a + (b - a) * (k as f32 / n as f32), r, c);
        }
    }

    /// Written as a PNG (through a PPM and Python's PIL), its path.
    pub(crate) fn save(&self, name: &str) -> PathBuf {
        let ppm = runs().join(format!("{name}.ppm"));
        let mut bytes = format!("P6\n{} {}\n255\n", self.w, self.h).into_bytes();
        for p in &self.rgb {
            bytes.extend_from_slice(p);
        }
        std::fs::write(&ppm, bytes).expect("the picture written");
        let png = runs().join(format!("{name}.png"));
        let ok = std::process::Command::new("python3")
            .args([
                "-c",
                "import sys; from PIL import Image; Image.open(sys.argv[1]).save(sys.argv[2])",
            ])
            .arg(&ppm)
            .arg(&png)
            .status()
            .is_ok_and(|s| s.success());
        if ok {
            std::fs::remove_file(&ppm).ok();
            png
        } else {
            ppm
        }
    }
}

/// The light at a point as a colour: deep blue under `DARK`, then dim brown to sodium orange
/// and pale yellow, on a log scale.
pub(crate) fn light_colour(l: f32) -> [u8; 3] {
    if l < dark::DARK {
        let k = l / dark::DARK;
        return [
            (10.0 + 14.0 * k) as u8,
            (12.0 + 16.0 * k) as u8,
            (30.0 + 26.0 * k) as u8,
        ];
    }
    // (0 at DARK, 1 at 2.0)
    let t = ((l / dark::DARK).ln() / (2.0 / dark::DARK).ln()).clamp(0.0, 1.0);
    let lerp = |a: [f32; 3], b: [f32; 3], k: f32| {
        [
            (a[0] + (b[0] - a[0]) * k) as u8,
            (a[1] + (b[1] - a[1]) * k) as u8,
            (a[2] + (b[2] - a[2]) * k) as u8,
        ]
    };
    if t < 0.5 {
        lerp([70.0, 40.0, 30.0], [210.0, 110.0, 40.0], t * 2.0)
    } else {
        lerp([210.0, 110.0, 40.0], [255.0, 236.0, 170.0], (t - 0.5) * 2.0)
    }
}

/// The town drawn from above: the light on the ground, and what the walk grid has shut
/// (`grid`: from the physics, tile by tile; slow) or the city's boxes over a metre tall.
pub(crate) fn town_picture(
    g: &mut Game,
    x0: f32,
    z0: f32,
    x1: f32,
    z1: f32,
    px: f32,
    grid: bool,
) -> Picture {
    let mut pic = Picture::new(x0, z0, x1, z1, px);
    let solid: Vec<[f32; 6]> = g
        .city
        .parts
        .iter()
        .filter_map(|p| match p {
            city::Part::Box { b, .. } if b[4] - b[1].max(0.0) >= 1.0 && b[1] < 2.0 => Some(*b),
            _ => None,
        })
        .collect();
    for j in 0..pic.h {
        for i in 0..pic.w {
            let p = pic.world(i, j);
            let l = g.den.light.at(p);
            let shut = if grid {
                g.nav.cell_now(&g.world, p).1 == 0
            } else {
                solid
                    .iter()
                    .any(|b| p.x > b[0] && p.x < b[3] && p.z > b[2] && p.z < b[5])
            };
            pic.rgb[j * pic.w + i] = if shut { [92, 92, 100] } else { light_colour(l) };
        }
    }
    pic
}

/// How lit the town is (seed 1987): the light over its open ground, in steps, and a picture.
#[test]
#[ignore]
fn prowl_light_map() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let half = g.city.half;
    let t0 = Instant::now();
    let solid: Vec<[f32; 6]> = g
        .city
        .parts
        .iter()
        .filter_map(|p| match p {
            city::Part::Box { b, .. } if b[4] - b[1].max(0.0) >= 1.0 && b[1] < 2.0 => Some(*b),
            _ => None,
        })
        .collect();
    let mut vals = Vec::new();
    let mut x = -half + 0.5;
    while x < half {
        let mut z = -half + 0.5;
        while z < half {
            let p = Vec3::new(x, 0.0, z);
            if !solid
                .iter()
                .any(|b| p.x > b[0] && p.x < b[3] && p.z > b[2] && p.z < b[5])
            {
                vals.push(g.den.light.at(p));
            }
            z += 1.0;
        }
        x += 1.0;
    }
    let took = t0.elapsed().as_secs_f64();
    vals.sort_by(|a, b| a.total_cmp(b));
    let q = |f: f32| vals[((vals.len() - 1) as f32 * f) as usize];
    let dark = vals.iter().filter(|v| **v < dark::DARK).count();
    eprintln!(
        "LIGHT seed 1987: {} cells of the town's open ground, {} lights; worked out in {:.0} ms ({} tiles); \
         light at the 10th, 25th, 50th, 75th, 90th, 99th centile {:.3} {:.3} {:.3} {:.3} {:.3} \
         {:.3}, most {:.3}; dark (under {}) {:.1}%",
        vals.len(),
        g.city.lights.len(),
        took * 1000.0,
        g.den.light.built,
        q(0.1),
        q(0.25),
        q(0.5),
        q(0.75),
        q(0.9),
        q(0.99),
        vals[vals.len() - 1],
        dark::DARK,
        100.0 * dark as f32 / vals.len() as f32
    );
    let pic = town_picture(
        &mut g,
        -half - 6.0,
        -half - 6.0,
        half + 6.0,
        half + 6.0,
        3.0,
        false,
    );
    eprintln!("PICTURE {}", pic.save("town-light-1987").display());
}

/// The spider's size: where its feet stand about its middle, standing and walking.
#[test]
#[ignore]
fn prowl_spider_size() {
    let mut g = far_game();
    clear(&mut g);
    g.spawn_spider(AT, 0.0).expect("a spider");
    g.spiders[0].told = Some((Vec3::Z, 0.0));
    for _ in 0..120 {
        g.step();
    }
    let report = |g: &Game, what: &str| {
        let (c, r, _, _) = g.spiders[0].spider.torso_state(&g.world);
        let inv = r.inverse();
        let feet: Vec<Vec3> = g.spiders[0]
            .spider
            .feet(&g.world)
            .iter()
            .map(|f| inv * (*f - c))
            .collect();
        let side = feet.iter().map(|f| f.x.abs()).fold(0.0, f32::max);
        let ahead = feet.iter().map(|f| f.z).fold(f32::MIN, f32::max);
        let behind = feet.iter().map(|f| f.z).fold(f32::MAX, f32::min);
        let reach = feet
            .iter()
            .map(|f| f.with_y(0.0).length())
            .fold(0.0, f32::max);
        eprintln!(
            "SIZE {what}: feet out to {side:.2} m either side, {ahead:.2} m ahead, {behind:.2} m \
             behind its middle; the farthest {reach:.2} m from it; its middle {:.2} m up; feet {:?}",
            c.y,
            feet.iter()
                .map(|f| format!("({:.2}, {:.2})", f.x, f.z))
                .collect::<Vec<_>>()
        );
    };
    report(&g, "standing");
    g.spiders[0].told = Some((Vec3::Z, 1.0));
    let mut most = (0.0f32, 0.0f32);
    for t in 0..360 {
        g.step();
        if t > 120 {
            let (c, r, _, _) = g.spiders[0].spider.torso_state(&g.world);
            let inv = r.inverse();
            for f in g.spiders[0].spider.feet(&g.world) {
                let l = inv * (f - c);
                most.0 = most.0.max(l.x.abs());
                most.1 = most.1.max(l.with_y(0.0).length());
            }
        }
    }
    report(&g, "walking at full speed");
    eprintln!(
        "SIZE walking 4 s: feet at most {:.2} m to a side, {:.2} m from its middle",
        most.0, most.1
    );
    let _ = (feet(&g), put as fn(&mut Game, Vec3));
}

/// The town's dark alleys, for seeds the tests build: each one's place, size and light, and a
/// picture of seed 1987's.
#[test]
#[ignore]
fn prowl_alleys() {
    let seeds: Vec<u32> = std::env::var("PROWL_SEEDS")
        .unwrap_or("1987,7,1,2,3,42,777,2024,2026".into())
        .split(',')
        .filter_map(|s| s.trim().parse().ok())
        .collect();
    for seed in seeds {
        let mut g = Game::new(seed, &repo_root()).expect("a game");
        let avoid = g.spider_avoid();
        let t0 = Instant::now();
        let alleys = find_alleys(&g.city, &mut g.den.light, &avoid);
        eprintln!(
            "ALLEYS seed {seed}: {} found in {:.0} ms",
            alleys.len(),
            t0.elapsed().as_secs_f64() * 1000.0
        );
        for a in &alleys {
            eprintln!(
                "  lair ({:.1}, {:.1}), {:.1} m long, {:.1} m wide, light {:.3}, {} cells, along \
                 ({:.2}, {:.2})",
                a.lair.x,
                a.lair.z,
                a.length,
                a.width,
                a.light,
                a.cells.len(),
                a.along.x,
                a.along.z
            );
        }
        for a in &g.city.alleys {
            let mid = a.middle();
            let n = 9;
            let lights: Vec<f32> = (0..=n)
                .map(|k| {
                    let p = a.ends[0] + (a.ends[1] - a.ends[0]) * (k as f32 / n as f32);
                    g.den.light.at(p)
                })
                .collect();
            eprintln!(
                "  MADE alley about ({:.1}, {:.1}), {:.1} m long, walls {:?}; its light along it \
                 {:?}",
                mid.x,
                mid.z,
                a.ends[0].distance(a.ends[1]),
                a.walls,
                lights
                    .iter()
                    .map(|l| (l * 1000.0).round() / 1000.0)
                    .collect::<Vec<_>>()
            );
        }
        if seed == 1987 {
            let half = g.city.half;
            let mut pic = town_picture(
                &mut g,
                -half - 6.0,
                -half - 6.0,
                half + 6.0,
                half + 6.0,
                3.0,
                false,
            );
            for (k, a) in alleys.iter().enumerate() {
                let c = if k < 2 {
                    [80, 220, 120]
                } else {
                    [60, 120, 200]
                };
                for p in &a.cells {
                    pic.dot(*p, 0.25, c);
                }
                pic.dot(a.lair, 1.2, [255, 60, 200]);
            }
            for a in &g.city.alleys {
                pic.line(a.ends[0], a.ends[1], 0.4, [255, 60, 200]);
            }
            eprintln!("PICTURE {}", pic.save("alleys-1987").display());
        }
    }
}

/// A part of the town drawn from above (`PROWL_AT` x0,z0,x1,z1, `PROWL_PX` pixels a metre,
/// `PROWL_GRID` 1 for the walk grid), for looking.
#[test]
#[ignore]
fn prowl_look() {
    let b: Vec<f32> = std::env::var("PROWL_AT")
        .unwrap_or("-134,-134,134,134".into())
        .split(',')
        .filter_map(|s| s.trim().parse().ok())
        .collect();
    let px: f32 = std::env::var("PROWL_PX")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(4.0);
    let seed: u32 = std::env::var("PROWL_SEED")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(1987);
    let grid = std::env::var("PROWL_GRID").is_ok_and(|v| v == "1");
    let mut g = Game::new(seed, &repo_root()).expect("a game");
    let mut pic = town_picture(&mut g, b[0], b[1], b[2], b[3], px, grid);
    // a metre grid every 10 m
    for k in ((b[0] / 10.0).ceil() as i32)..=((b[2] / 10.0).floor() as i32) {
        for j in 0..pic.h {
            let i = ((k as f32 * 10.0 - b[0]) * px) as usize;
            if i < pic.w && j % 4 == 0 {
                pic.rgb[j * pic.w + i] = [40, 140, 60];
            }
        }
    }
    for k in ((b[1] / 10.0).ceil() as i32)..=((b[3] / 10.0).floor() as i32) {
        let j = ((b[3] - k as f32 * 10.0) * px) as usize;
        for i in (0..pic.w).step_by(4) {
            if j < pic.h {
                pic.rgb[j * pic.w + i] = [40, 140, 60];
            }
        }
    }
    let start = Vec3::from(g.city.spawn);
    pic.dot(start, 1.0, [255, 255, 255]);
    eprintln!(
        "PICTURE {} (start at ({:.1}, {:.1}))",
        pic.save(&format!("look-{seed}")).display(),
        start.x,
        start.z
    );
}

// ---------------------------------------------------------------- the hunt, measured

/// What runs measured, added up over runs (spider-seconds where it says).
#[derive(Default, Debug, Clone)]
pub(crate) struct Tally {
    pub(crate) runs: u32,
    pub(crate) secs: f32,
    /// Spider-seconds hunting; of those, behind cover with no line from the player and not
    /// nearer them over the last `PROGRESS_FOR` s (shielded), hiding on purpose (waiting in the
    /// dark, backing off), in the dark.
    pub(crate) hunt: f32,
    pub(crate) shielded: f32,
    pub(crate) hiding: f32,
    pub(crate) dark_hunt: f32,
    /// Spider-seconds idle, and of those in the dark.
    pub(crate) idle: f32,
    pub(crate) dark_idle: f32,
    /// Spider-seconds hunting before the run's first bite (the way from its lair), and of those
    /// in the dark.
    pub(crate) approach: f32,
    pub(crate) dark_approach: f32,
    /// The first bite in each run that had one (s), runs bitten, bites in all, stuck deaths.
    pub(crate) reach: Vec<f32>,
    pub(crate) bites: u32,
    pub(crate) stuck: u32,
    pub(crate) plans: u32,
    pub(crate) stalls: u32,
    pub(crate) waits: u32,
    pub(crate) backs: u32,
    /// Each step's wall time (ms), and `spiders`' time on the CPU a tick (µs: sum, ticks, most).
    pub(crate) step_ms: Vec<f32>,
    pub(crate) spiders_us: (f64, u32, f64),
}

/// Not nearer by this (m) over this (s): no progress.
const PROGRESS: f32 = 1.0;
const PROGRESS_FOR: f32 = 3.0;
/// How often the line from the player is looked along (ticks).
const LOOK_EVERY: u64 = 6;

impl Tally {
    pub(crate) fn add(&mut self, o: &Tally) {
        self.runs += o.runs;
        self.secs += o.secs;
        self.hunt += o.hunt;
        self.shielded += o.shielded;
        self.hiding += o.hiding;
        self.dark_hunt += o.dark_hunt;
        self.idle += o.idle;
        self.dark_idle += o.dark_idle;
        self.approach += o.approach;
        self.dark_approach += o.dark_approach;
        self.reach.extend(&o.reach);
        self.bites += o.bites;
        self.stuck += o.stuck;
        self.plans += o.plans;
        self.stalls += o.stalls;
        self.waits += o.waits;
        self.backs += o.backs;
        self.step_ms.extend(&o.step_ms);
        self.spiders_us.0 += o.spiders_us.0;
        self.spiders_us.1 += o.spiders_us.1;
        self.spiders_us.2 = self.spiders_us.2.max(o.spiders_us.2);
    }

    pub(crate) fn line(&self) -> String {
        let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len().max(1) as f32;
        let mut ms = self.step_ms.clone();
        ms.sort_by(|a, b| a.total_cmp(b));
        let q = |f: f32| {
            ms.get(((ms.len().max(1) - 1) as f32 * f) as usize)
                .copied()
                .unwrap_or(0.0)
        };
        format!(
            "{} runs: reached {} ({:.1} s on average), bites {}, stuck deaths {}; hunting {:.0} \
             spider-s: shielded {:.1} s ({:.1}%), hiding on purpose {:.1} s, in the dark {:.1}% \
             (on the way to the first bite {:.1}% of {:.0} s); idle {:.0} spider-s, in the dark \
             {:.1}%; plans {}, stalls {}, waits {}, backs {}; \
             step {:.2} ms mean, {:.2} 99th, {:.1} most; spiders() {:.0} µs a tick (CPU), {:.0} most",
            self.runs,
            self.reach.len(),
            mean(&self.reach),
            self.bites,
            self.stuck,
            self.hunt,
            self.shielded,
            100.0 * self.shielded / self.hunt.max(1e-6),
            self.hiding,
            100.0 * self.dark_hunt / self.hunt.max(1e-6),
            100.0 * self.dark_approach / self.approach.max(1e-6),
            self.approach,
            self.idle,
            100.0 * self.dark_idle / self.idle.max(1e-6),
            self.plans,
            self.stalls,
            self.waits,
            self.backs,
            mean(&self.step_ms),
            q(0.99),
            ms.last().copied().unwrap_or(0.0),
            self.spiders_us.0 / self.spiders_us.1.max(1) as f64,
            self.spiders_us.2
        )
    }
}

/// Whether the player's eye at `eye` sees spider `s`'s body (its cephalothorax's or abdomen's
/// middle) with nothing between (its own bodies aside).
pub(crate) fn sees(g: &Game, eye: Vec3, s: &spider::Hunter) -> bool {
    let mut mine: Vec<BodyId> = s.spider.segments.clone();
    mine.push(s.spider.torso);
    mine.push(s.spider.abdomen);
    let filter = QueryFilter::new().exclude_bodies(&mine);
    [s.spider.torso, s.spider.abdomen].iter().any(|b| {
        let Some((p, _)) = pose(&g.world, *b) else {
            return false;
        };
        let ray = oxijolt::RayCast::new(v3(eye), (p - eye).into());
        matches!(g.world.cast_ray(&ray, &filter), Ok(None))
    })
}

/// A run's watcher: each spider's gaps to whom it hunts lately, the bites and stuck deaths seen,
/// where each spider went (every quarter second).
pub(crate) struct Watcher {
    start: u64,
    base: (u32, u32, u32, u32),
    gaps: Vec<VecDeque<f32>>,
    bitten: Vec<u32>,
    said: usize,
    pub(crate) trails: Vec<Vec<Vec3>>,
    pub(crate) t: Tally,
}

impl Watcher {
    pub(crate) fn new(g: &Game) -> Self {
        let counts =
            |f: fn(&crate::prowl::Wits) -> u32| g.spiders.iter().map(|s| f(&s.wits)).sum::<u32>();
        Watcher {
            start: g.tick,
            base: (
                counts(|w| w.plans),
                counts(|w| w.stalls),
                counts(|w| w.waits),
                counts(|w| w.backs),
            ),
            gaps: vec![VecDeque::new(); g.spiders.len()],
            bitten: g.spiders.iter().map(|s| s.bitten).collect(),
            said: g.watch.said.len(),
            trails: vec![Vec::new(); g.spiders.len()],
            t: Tally {
                runs: 1,
                ..Default::default()
            },
        }
    }

    /// After a step (`ms` its wall time).
    pub(crate) fn tick(&mut self, g: &mut Game, ms: f32) {
        let dt = DT;
        self.t.secs += dt;
        self.t.step_ms.push(ms);
        let spots = g.player_spots();
        let look = g.tick % LOOK_EVERY == 0;
        for i in 0..g.spiders.len() {
            if g.spiders[i].dead.is_some() {
                self.gaps[i].clear();
                continue;
            }
            let (pos, _, _, _) = g.spiders[i].spider.torso_state(&g.world);
            if g.tick % 15 == 0 {
                self.trails[i].push(pos);
            }
            let dark = g.den.light.at(pos) < dark::DARK;
            let b = g.spiders[i].bitten;
            if b > self.bitten[i] {
                self.t.bites += b - self.bitten[i];
                if self.t.reach.is_empty() {
                    self.t.reach.push((g.tick - self.start) as f32 * DT);
                }
                self.bitten[i] = b;
            }
            if !g.spiders[i].hunting {
                self.t.idle += dt;
                if dark {
                    self.t.dark_idle += dt;
                }
                self.gaps[i].clear();
                continue;
            }
            self.t.hunt += dt;
            if dark {
                self.t.dark_hunt += dt;
            }
            if self.t.reach.is_empty() {
                self.t.approach += dt;
                if dark {
                    self.t.dark_approach += dt;
                }
            }
            if g.spiders[i].wits.mode.hiding() {
                self.t.hiding += dt;
                self.gaps[i].clear();
                continue;
            }
            if !look {
                continue;
            }
            let Some(&p) = spots.iter().min_by(|a, b| {
                (**a - pos)
                    .with_y(0.0)
                    .length()
                    .total_cmp(&(**b - pos).with_y(0.0).length())
            }) else {
                continue;
            };
            let gap = (p - pos).with_y(0.0).length();
            let q = &mut self.gaps[i];
            q.push_back(gap);
            let keep = (PROGRESS_FOR / (LOOK_EVERY as f32 * DT)).round() as usize + 1;
            while q.len() > keep {
                q.pop_front();
            }
            let stalled = q.len() == keep && q.front().unwrap() - gap < PROGRESS;
            if stalled && !sees(g, p + Vec3::Y * (HEIGHT - 0.2), &g.spiders[i]) {
                self.t.shielded += dt * LOOK_EVERY as f32;
            }
        }
        for v in g.watch.said.iter().skip(self.said) {
            if matches!(v.who, stuck::Who::Spider(_)) {
                self.t.stuck += 1;
            }
        }
        self.said = g.watch.said.len();
    }

    /// The run's end: what the spiders' wits counted.
    pub(crate) fn end(mut self, g: &Game) -> (Tally, Vec<Vec<Vec3>>) {
        for s in &g.spiders {
            self.t.plans += s.wits.plans;
            self.t.stalls += s.wits.stalls;
            self.t.waits += s.wits.waits;
            self.t.backs += s.wits.backs;
        }
        self.t.plans -= self.base.0;
        self.t.stalls -= self.base.1;
        self.t.waits -= self.base.2;
        self.t.backs -= self.base.3;
        let (sum, n, most) = crate::prowl::cost_taken();
        self.t.spiders_us = (sum, n, most);
        (self.t, self.trails)
    }
}

/// The town (`seed`), one player, the horde taken away (unless `horde`), the spiders' knobs
/// `tune`.
pub(crate) fn town(seed: u32, tune: crate::prowl::Tune, horde: bool) -> Game {
    let mut g = Game::new(seed, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    // (in the street where players started, round which these scenes are laid, D-140)
    g.to_the_street(0);
    if !horde {
        clear(&mut g);
    }
    g.den.tune = tune;
    // (a step, so the alleys' walls stand before anything looks at the walk grid: they are made
    // at the first, D-100)
    g.step();
    g
}

/// The spiders' knobs as they were (no wits, open ground) or as they are, or with one changed by
/// name (`light=W`, `idle=W`, `flank=0`, `cut=0`, `wait=0`, `back=0`).
pub(crate) fn tune_of(name: &str) -> crate::prowl::Tune {
    let mut t = crate::prowl::Tune::default();
    for part in name.split('+') {
        let (k, v) = part.split_once('=').unwrap_or((part, ""));
        let f: f32 = v.parse().unwrap_or(0.0);
        match k {
            "before" => {
                t.wits = false;
                t.squeeze = false;
                t.rage = false;
            }
            // (the spider before D-182: no squeezing)
            "today" => {
                t.squeeze = false;
                t.rage = false;
            }
            "after" => {}
            "light" => t.light_hunt = f,
            "idle" => t.light_idle = f,
            "flank" => t.flank = f != 0.0,
            "cut" => t.cut = f != 0.0,
            "wait" => t.wait = f != 0.0,
            "back" => t.back = f != 0.0,
            "squeeze" => t.squeeze = f != 0.0,
            "rage" => t.rage = f != 0.0,
            _ => panic!("no knob {k}"),
        }
    }
    t
}

/// Steps `g` `secs` s with the player kept where they stand (put back after a bite), watched.
pub(crate) fn run(g: &mut Game, stand: Vec3, secs: f32) -> (Tally, Vec<Vec<Vec3>>) {
    crate::prowl::cost_taken();
    let mut w = Watcher::new(g);
    for _ in 0..(secs / DT) as u64 {
        let t0 = Instant::now();
        g.step();
        let ms = t0.elapsed().as_secs_f64() as f32 * 1000.0;
        w.tick(g, ms);
        g.events.clear();
        if let Some(p) = feet(g) {
            if p.with_y(0.0).distance(stand.with_y(0.0)) > 1.5 && g.players[0].mode == Mode::Walk {
                put(g, stand);
            }
        }
    }
    w.end(g)
}

/// Open ground a player could stand on near `from`: at `radii` m, every 45 degrees, its floor
/// low (not a roof), a walk cell, not in the hospital's refuge.
pub(crate) fn places_near(g: &mut Game, from: Vec3, radii: &[f32]) -> Vec<Vec3> {
    let most = radii.iter().copied().fold(0.0, f32::max);
    warm(g, from, most + 10.0);
    let refuge = g.refuge_rects();
    let mut out = Vec::new();
    for &r in radii {
        for k in 0..8 {
            let a = k as f32 * std::f32::consts::FRAC_PI_4;
            let p = from.with_y(0.0) + Vec3::new(a.sin(), 0.0, a.cos()) * r;
            let (f, cost) = g.nav.cell_now(&g.world, p);
            let inside = refuge.iter().any(|q| {
                p.x > q[0].min(q[2])
                    && p.x < q[0].max(q[2])
                    && p.z > q[1].min(q[3])
                    && p.z < q[1].max(q[3])
            });
            // (outdoors: nothing over it; room for a spider about it)
            let up = oxijolt::RayCast::new(
                RVec3::new(p.x, f + 0.5, p.z),
                oxijolt::Vec3::new(0.0, 30.0, 0.0),
            );
            let roofed = matches!(g.world.cast_ray(&up, &QueryFilter::new()), Ok(Some(_)));
            let room = g.nav.room(&g.world, 0, cell_of_test(p)).unwrap_or(0);
            if cost != 0 && f < 0.3 && !inside && !roofed && room >= 4 {
                out.push(p.with_y(f));
            }
        }
    }
    out
}

/// The walk-grid cell of a point.
fn cell_of_test(p: Vec3) -> (i32, i32) {
    crate::smart::cell_of(p)
}

/// The walk grid looked at, and its room worked out, within `r` m of `at` now (a spider idle in
/// its alley has it looked at while it waits).
pub(crate) fn warm(g: &mut Game, at: Vec3, r: f32) {
    let n = (r / 8.0).ceil() as i32 + 1;
    for dz in -n..=n {
        for dx in -n..=n {
            let p = at + Vec3::new(dx as f32 * 8.0, 0.0, dz as f32 * 8.0);
            g.nav.cell_now(&g.world, p);
        }
    }
    for dz in -n + 1..n {
        for dx in -n + 1..n {
            let p = at + Vec3::new(dx as f32 * 8.0, 0.0, dz as f32 * 8.0);
            let _ = g.nav.room(&g.world, 0, crate::smart::cell_of(p));
        }
    }
}

/// One hunt from a lair: the town (seed 1987), the player standing at `stand`, a spider at the
/// lair `lair` facing `yaw`, `tune`, `secs`.
pub(crate) fn lair_hunt(
    lair: Vec3,
    yaw: f32,
    stand: Vec3,
    tune: crate::prowl::Tune,
    secs: f32,
) -> (Tally, Vec<Vec<Vec3>>, Game) {
    let mut g = town(1987, tune, false);
    put(&mut g, stand);
    warm(&mut g, lair, 72.0);
    g.spawn_spider(lair, yaw).expect("a spider");
    let i = g.spiders.len() - 1;
    g.spiders[i].wits.lair = lair;
    let (t, trails) = run(&mut g, stand, secs);
    (t, trails, g)
}

/// The places the alley hunts are measured from and to: each alley's lair (and facing), and up
/// to `most` places 30 and 42 m from it.
pub(crate) fn alley_places(most: usize) -> Vec<(Vec3, f32, Vec<Vec3>)> {
    let mut g = town(1987, crate::prowl::Tune::default(), false);
    let mut out = Vec::new();
    let mut taken = Vec::new();
    while let Some((lair, yaw)) = g.lair_for(&taken, &[]) {
        taken.push(lair);
        let mut places = places_near(&mut g, lair, &[30.0, 42.0]);
        // (spread: every other first)
        let mut spread: Vec<Vec3> = places.iter().step_by(2).copied().collect();
        spread.extend(places.iter().skip(1).step_by(2).copied());
        places = spread;
        places.truncate(most);
        out.push((lair, yaw, places));
        if taken.len() >= g.city.alleys.len() {
            break;
        }
    }
    out
}

/// Runs `jobs` three at a time (the machine is shared), in order.
pub(crate) fn three_at_a_time<T: Send + 'static>(
    jobs: Vec<Box<dyn FnOnce() -> T + Send>>,
) -> Vec<T> {
    let mut out: Vec<Option<T>> = (0..jobs.len()).map(|_| None).collect();
    let mut jobs: Vec<(usize, Box<dyn FnOnce() -> T + Send>)> =
        jobs.into_iter().enumerate().collect();
    jobs.reverse();
    while !jobs.is_empty() {
        let batch: Vec<_> = (0..3).filter_map(|_| jobs.pop()).collect();
        let handles: Vec<_> = batch
            .into_iter()
            .map(|(k, f)| (k, std::thread::spawn(f)))
            .collect();
        for (k, h) in handles {
            out[k] = Some(h.join().expect("a run"));
        }
    }
    out.into_iter().map(|o| o.unwrap()).collect()
}

/// The hunt from the alleys, before and after (`PROWL_TUNES`, `;` between, as `tune_of` reads;
/// `before;after` unless set; `PROWL_PLACES` places an alley, 6; `PROWL_SECS` 60): each lair to
/// each place, the player standing there; reached, stuck, shielded, dark, cost.
#[test]
#[ignore]
fn prowl_alley_hunts() {
    let tunes: Vec<String> = std::env::var("PROWL_TUNES")
        .unwrap_or("before;after".into())
        .split(';')
        .map(String::from)
        .collect();
    let most: usize = std::env::var("PROWL_PLACES")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(6);
    let secs: f32 = std::env::var("PROWL_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(60.0);
    let places = alley_places(most);
    for name in &tunes {
        let tune = tune_of(name);
        let mut jobs: Vec<Box<dyn FnOnce() -> (String, Tally) + Send>> = Vec::new();
        for (a, (lair, yaw, stands)) in places.iter().enumerate() {
            for (k, &stand) in stands.iter().enumerate() {
                let (lair, yaw) = (*lair, *yaw);
                jobs.push(Box::new(move || {
                    let (t, _, mut g) = lair_hunt(lair, yaw, stand, tune, secs);
                    let lit = g.den.light.at(stand);
                    (
                        format!(
                            "alley {a} place {k} ({:.0}, {:.0}) lit {lit:.2}, {:.0} m: first bite {:?}, \
                             shielded {:.1} s, dark {:.0}% (on the way {:.0}%), stuck {}, waits {}",
                            stand.x,
                            stand.z,
                            stand.distance(lair),
                            t.reach.first(),
                            t.shielded,
                            100.0 * t.dark_hunt / t.hunt.max(1e-6),
                            100.0 * t.dark_approach / t.approach.max(1e-6),
                            t.stuck,
                            t.waits
                        ),
                        t,
                    )
                }));
            }
        }
        let mut all = Tally::default();
        for (line, t) in three_at_a_time(jobs) {
            eprintln!("HUNT {name}: {line}");
            all.add(&t);
        }
        eprintln!("HUNTS {name}: {}", all.line());
    }
}

/// The far floor, quiet, the spiders' knobs `tune`.
pub(crate) fn far(tune: crate::prowl::Tune) -> Game {
    let mut g = far_game();
    clear(&mut g);
    g.den.tune = tune;
    g.step();
    g
}

/// A sedan parked at `at`, facing `heading` degrees, nobody in it.
pub(crate) fn park(g: &mut Game, at: Vec3, heading: f32) -> usize {
    let slot = g.vehs.iter().position(|v| v.model == "sedan").unwrap();
    let group = g.vehs[slot].group;
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path("sedan"))).unwrap();
    tune(&mut file);
    g.despawn_vehicle(slot);
    g.spawn_vehicle("sedan", file, group, at, heading, false, None)
        .unwrap()
}

/// Hiding behind a car (the far floor): a sedan broadside, the player crouched 1.6 m behind its
/// middle, a spider 25 m out on the other side at `angle` degrees off square; `secs`.
pub(crate) fn behind_car(
    angle: f32,
    tune: crate::prowl::Tune,
    secs: f32,
) -> (Tally, Vec<Vec<Vec3>>) {
    let mut g = far(tune);
    warm(&mut g, AT, 40.0);
    park(&mut g, AT, 90.0);
    let stand = AT - Vec3::Z * 1.6;
    put(&mut g, stand);
    for _ in 0..60 {
        g.step();
    }
    let from = Quat::from_rotation_y(angle.to_radians()) * Vec3::Z * 25.0;
    let at = AT + from;
    let to = stand - at;
    g.spawn_spider(at, to.x.atan2(to.z)).expect("a spider");
    g.spiders[0].wits.lair = at;
    run(&mut g, stand, secs)
}

/// Reaching a player who hides behind a car, before and after (`PROWL_TUNES`), from five ways.
#[test]
#[ignore]
fn prowl_behind_a_car() {
    let tunes: Vec<String> = std::env::var("PROWL_TUNES")
        .unwrap_or("before;after".into())
        .split(';')
        .map(String::from)
        .collect();
    for name in &tunes {
        let tune = tune_of(name);
        let jobs: Vec<Box<dyn FnOnce() -> (f32, Tally) + Send>> =
            [-40.0f32, -20.0, 0.0, 20.0, 40.0]
                .into_iter()
                .map(|a| {
                    Box::new(move || (a, behind_car(a, tune, 60.0).0))
                        as Box<dyn FnOnce() -> (f32, Tally) + Send>
                })
                .collect();
        let mut all = Tally::default();
        for (a, t) in three_at_a_time(jobs) {
            eprintln!(
                "CAR {name} from {a:+.0} degrees: first bite {:?}, shielded {:.1} s, stuck {}, stalls {}",
                t.reach.first(),
                t.shielded,
                t.stuck,
                t.stalls
            );
            all.add(&t);
        }
        eprintln!("CARS {name}: {}", all.line());
    }
}

/// Idle in the town, nobody near (the player on the far floor): spiders set down at open places
/// along the town's streets, lit and dark; how long they keep to the dark, before and after.
#[test]
#[ignore]
fn prowl_idle_dark() {
    let tunes: Vec<String> = std::env::var("PROWL_TUNES")
        .unwrap_or("before;after".into())
        .split(';')
        .map(String::from)
        .collect();
    let secs: f32 = std::env::var("PROWL_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(120.0);
    // (the places: on the streets between the blocks, every 30 m, open, room for a spider)
    let spots: Vec<Vec3> = {
        let mut g = town(1987, crate::prowl::Tune::default(), false);
        let streets = g.city.streets.clone();
        let mut out = Vec::new();
        for &sv in &streets {
            for t in [-60.0f32, 60.0] {
                for p in [Vec3::new(sv + 4.0, 0.0, t), Vec3::new(t, 0.0, sv - 4.0)] {
                    let (f, cost) = g.nav.cell_now(&g.world, p);
                    if cost != 0 && f < 0.3 {
                        out.push(p.with_y(f));
                    }
                }
            }
        }
        out
    };
    for name in &tunes {
        let tune = tune_of(name);
        let jobs: Vec<Box<dyn FnOnce() -> (Vec3, f32, f32, Tally) + Send>> = spots
            .iter()
            .map(|&p| {
                Box::new(move || {
                    let mut g = town(1987, tune, false);
                    g.world
                        .create_body(
                            &Shape::new_box(oxijolt::Vec3::new(5.0, 1.0, 5.0)).unwrap(),
                            &BodySettings::new_static().position(RVec3::new(AT.x, -1.0, 300.0)),
                        )
                        .unwrap();
                    put(&mut g, AT + Vec3::new(0.0, 0.0, 300.0));
                    warm(&mut g, p, 72.0);
                    let lit0 = g.den.light.at(p);
                    g.spawn_spider(p, 0.0).expect("a spider");
                    let lair = g.lair_for(&[], &[]).map_or(p, |l| l.0);
                    g.spiders[0].wits.lair = lair;
                    let (t, _) = run(&mut g, AT + Vec3::new(0.0, 0.0, 300.0), secs);
                    let end = g.spiders[0].spider.torso_state(&g.world).0;
                    (p, lit0, g.den.light.at(end), t)
                }) as Box<dyn FnOnce() -> (Vec3, f32, f32, Tally) + Send>
            })
            .collect();
        let mut all = Tally::default();
        for (p, lit0, lit1, t) in three_at_a_time(jobs) {
            eprintln!(
                "IDLE {name} from ({:.0}, {:.0}) lit {lit0:.2}: in the dark {:.0}% of {:.0} s, lit {lit1:.2} at the end",
                p.x,
                p.z,
                100.0 * t.dark_idle / t.idle.max(1e-6),
                t.idle
            );
            all.add(&t);
        }
        eprintln!("IDLES {name}: {}", all.line());
    }
}

/// Two spiders after one player (the far floor): side by side 8 m apart, 30 m out at each of four
/// bearings; the angle between them seen from the player when the second comes within 6 m (or at
/// the first bite), flanking and not.
#[test]
#[ignore]
fn prowl_flank() {
    let tunes: Vec<String> = std::env::var("PROWL_TUNES")
        .unwrap_or("after+flank=0;after".into())
        .split(';')
        .map(String::from)
        .collect();
    for name in &tunes {
        let tune = tune_of(name);
        let jobs: Vec<Box<dyn FnOnce() -> (f32, Option<f32>, Option<f32>) + Send>> =
            [0.0f32, 90.0, 180.0, 270.0]
                .into_iter()
                .map(|b| {
                    Box::new(move || {
                        let mut g = far(tune);
                        warm(&mut g, AT, 40.0);
                        put(&mut g, AT);
                        let turn = Quat::from_rotation_y(b.to_radians());
                        for dx in [-4.0f32, 4.0] {
                            let at = AT + turn * Vec3::new(dx, 0.0, 30.0);
                            let to = AT - at;
                            g.spawn_spider(at, to.x.atan2(to.z)).expect("a spider");
                        }
                        let mut angle = None;
                        let mut bite = None;
                        let mut w = Watcher::new(&g);
                        for _ in 0..(40.0 / DT) as u64 {
                            g.step();
                            w.tick(&mut g, 0.0);
                            let p: Vec<Vec3> = g
                                .spiders
                                .iter()
                                .map(|s| s.spider.torso_state(&g.world).0)
                                .collect();
                            let near = p.iter().all(|q| (*q - AT).with_y(0.0).length() < 6.0);
                            let bit = g.spiders.iter().any(|s| s.bitten > 0);
                            if angle.is_none() && (near || bit) {
                                let (a, c) = ((p[0] - AT).with_y(0.0), (p[1] - AT).with_y(0.0));
                                angle = Some(a.angle_between(c).to_degrees());
                            }
                            if bit && bite.is_none() {
                                bite = Some(g.tick as f32 * DT);
                            }
                            if feet(&g).is_some_and(|f| f.distance(AT) > 1.5)
                                && g.players[0].mode == Mode::Walk
                            {
                                put(&mut g, AT);
                            }
                        }
                        (b, angle, bite)
                    })
                        as Box<dyn FnOnce() -> (f32, Option<f32>, Option<f32>) + Send>
                })
                .collect();
        let mut angles = Vec::new();
        for (b, a, bite) in three_at_a_time(jobs) {
            eprintln!(
                "FLANK {name} from {b:.0} degrees: apart {a:?} degrees seen from the player, first bite {bite:?} s"
            );
            angles.extend(a);
        }
        eprintln!(
            "FLANKS {name}: apart {:.0} degrees on average ({} of 4 came within 6 m or bit)",
            angles.iter().sum::<f32>() / angles.len().max(1) as f32,
            angles.len()
        );
    }
}

/// A player walking across in front of a spider (the far floor): from 30 m to one side to 30 m
/// to the other, `off` m ahead of it, at `pace` m/s; the nearest it came and the first bite,
/// cutting off and not.
#[test]
#[ignore]
fn prowl_cut_off() {
    let tunes: Vec<String> = std::env::var("PROWL_TUNES")
        .unwrap_or("after+cut=0;after".into())
        .split(';')
        .map(String::from)
        .collect();
    for name in &tunes {
        let tune = tune_of(name);
        let mut jobs: Vec<Box<dyn FnOnce() -> (f32, f32, f32, Option<f32>) + Send>> = Vec::new();
        for off in [16.0f32, 22.0] {
            for pace in [2.0f32, 2.5, 3.0] {
                jobs.push(Box::new(move || {
                    let mut g = far(tune);
                    warm(&mut g, AT, 40.0);
                    g.spawn_spider(AT, 0.0).expect("a spider");
                    let mut nearest = f32::MAX;
                    let mut bite = None;
                    let secs = 60.0 / pace;
                    for t in 0..(secs / DT) as u64 {
                        let x = -30.0 + pace * t as f32 * DT;
                        let p = AT + Vec3::new(x, 0.0, off);
                        if g.players[0].mode == Mode::Walk {
                            put(&mut g, p);
                        }
                        g.step();
                        let s = g.spiders[0].spider.torso_state(&g.world).0;
                        nearest = nearest.min((s - p).with_y(0.0).length());
                        if g.spiders[0].bitten > 0 && bite.is_none() {
                            bite = Some(t as f32 * DT);
                        }
                    }
                    (off, pace, nearest, bite)
                }));
            }
        }
        let mut bit = 0;
        let mut near = Vec::new();
        for (off, pace, n, b) in three_at_a_time(jobs) {
            eprintln!(
                "CUT {name}: {off:.0} m ahead at {pace:.1} m/s: nearest {n:.1} m, first bite {b:?}"
            );
            bit += b.is_some() as u32;
            near.push(n);
        }
        eprintln!(
            "CUTS {name}: bitten {bit} of 6, nearest {:.1} m on average",
            near.iter().sum::<f32>() / near.len() as f32
        );
    }
}

/// Shot at: a spider hunting from its alley, a round past it when it comes within 15 m; how far
/// it went from the player after, how lit where it stopped, and when it bit, before and after.
#[test]
#[ignore]
fn prowl_back_off() {
    let tunes: Vec<String> = std::env::var("PROWL_TUNES")
        .unwrap_or("before;after".into())
        .split(';')
        .map(String::from)
        .collect();
    let places = alley_places(4);
    for name in &tunes {
        let tune = tune_of(name);
        let mut jobs: Vec<Box<dyn FnOnce() -> String + Send>> = Vec::new();
        for (lair, yaw, stands) in &places {
            for &stand in stands {
                let (lair, yaw) = (*lair, *yaw);
                jobs.push(Box::new(move || {
                    let mut g = town(1987, tune, false);
                    put(&mut g, stand);
                    warm(&mut g, lair, 72.0);
                    g.spawn_spider(lair, yaw).expect("a spider");
                    g.spiders[0].wits.lair = lair;
                    let mut shot: Option<f32> = None;
                    let mut farthest = 0.0f32;
                    let mut back_at: Option<(f32, f32)> = None;
                    let mut bite = None;
                    for t in 0..(70.0 / DT) as u64 {
                        g.step();
                        g.events.clear();
                        let s = g.spiders[0].spider.torso_state(&g.world).0;
                        let gap = (s - stand).with_y(0.0).length();
                        if shot.is_none() && gap < 15.0 {
                            let eye = stand + Vec3::Y * (HEIGHT - 0.2);
                            g.rounds_past_spiders(eye, &[s]);
                            shot = Some(t as f32 * DT);
                        }
                        if shot.is_some() && bite.is_none() {
                            farthest = farthest.max(gap);
                            if let crate::prowl::Mode::Back(spot) = g.spiders[0].wits.mode {
                                back_at = Some((g.den.light.at(spot), (spot - stand).with_y(0.0).length()));
                            }
                        }
                        if g.spiders[0].bitten > 0 && bite.is_none() {
                            bite = Some(t as f32 * DT);
                        }
                        if feet(&g).is_some_and(|f| f.distance(stand) > 1.5) && g.players[0].mode == Mode::Walk {
                            put(&mut g, stand);
                        }
                    }
                    format!(
                        "from ({:.0}, {:.0}): shot at {shot:?} s, then went out to {farthest:.1} m, its dark place \
                         (light, m from you) {back_at:?}, first bite {bite:?} s",
                        stand.x, stand.z
                    )
                }));
            }
        }
        for line in three_at_a_time(jobs) {
            eprintln!("BACK {name} {line}");
        }
    }
}

/// The town as the game makes it (seed 1987, its horde), its spiders in the two alleys, the
/// player standing 60 s at each of three places (where players start, then 35 m from each
/// alley): stuck deaths, bites, shielded, dark, and what a step costs, before and after.
#[test]
#[ignore]
fn prowl_town() {
    let tunes: Vec<String> = std::env::var("PROWL_TUNES")
        .unwrap_or("before;after".into())
        .split(';')
        .map(String::from)
        .collect();
    let secs: f32 = std::env::var("PROWL_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(60.0);
    for name in &tunes {
        let tune = tune_of(name);
        let mut g = town(1987, tune, true);
        let start = feet(&g).unwrap();
        let mut lairs = Vec::new();
        while let Some(l) = g.lair_for(
            &lairs.iter().map(|l: &(Vec3, f32)| l.0).collect::<Vec<_>>(),
            &[],
        ) {
            lairs.push(l);
            if lairs.len() >= g.city.alleys.len() {
                break;
            }
        }
        for (at, yaw) in &lairs {
            warm(&mut g, *at, 72.0);
            g.spawn_spider(*at, *yaw).expect("a spider");
            let i = g.spiders.len() - 1;
            g.spiders[i].wits.lair = *at;
        }
        let mut stands = vec![start];
        for (at, _) in &lairs {
            if let Some(p) = places_near(&mut g, *at, &[35.0]).first() {
                stands.push(*p);
            }
        }
        let mut all = Tally::default();
        for &s in &stands {
            put(&mut g, s);
            let (t, _) = run(&mut g, s, secs);
            eprintln!("TOWN {name} at ({:.0}, {:.0}): {}", s.x, s.z, t.line());
            all.add(&t);
        }
        eprintln!("TOWNS {name}: {}", all.line());
    }
}

/// The pictures from above (`train/runs/spiders/`): a spider's way from its alley to a player
/// with the dark weighed and not; the two alleys; two spiders from one alley, flanking and not.
#[test]
#[ignore]
fn prowl_pictures() {
    let places = alley_places(8);
    // (alley 0 to its fourth place: where the dark weighed changes the way, D-100's sweep)
    let pick: usize = std::env::var("PROWL_PICK")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(3);
    let alley: usize = std::env::var("PROWL_ALLEY")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let frame = |trails: &[Vec<Vec3>], a: Vec3, b: Vec3| {
        let mut lo = a.min(b);
        let mut hi = a.max(b);
        for p in trails.iter().flatten() {
            lo = lo.min(*p);
            hi = hi.max(*p);
        }
        (lo - Vec3::splat(10.0), hi + Vec3::splat(10.0))
    };
    let (lair, yaw, stands) = places[alley].clone();
    let stand = stands[pick.min(stands.len() - 1)];
    // the way, the dark weighed (as it ships) and not (light 0)
    let mut ways = Vec::new();
    for name in ["after+light=0+wait=0", "after+wait=0"] {
        let (t, trails, g) = lair_hunt(lair, yaw, stand, tune_of(name), 30.0);
        let first = g.spiders[0].wits.route.points.clone();
        ways.push((name, trails[0].clone(), t, first));
    }
    let mut g = town(1987, crate::prowl::Tune::default(), false);
    let all: Vec<Vec<Vec3>> = ways.iter().map(|w| w.1.clone()).collect();
    let (lo, hi) = frame(&all, lair, stand);
    let mut pic = town_picture(&mut g, lo.x, lo.z, hi.x, hi.z, 8.0, true);
    for a in &g.city.alleys {
        pic.line(a.ends[0], a.ends[1], 0.25, [200, 60, 200]);
    }
    for (k, (name, trail, t, _)) in ways.iter().enumerate() {
        let c = if k == 0 {
            [235, 235, 235]
        } else {
            [60, 230, 255]
        };
        for w in trail.windows(2) {
            pic.line(w[0], w[1], 0.22, c);
        }
        let dark = trail
            .iter()
            .filter(|p| g.den.light.at(**p) < dark::DARK)
            .count();
        eprintln!(
            "WAY {name}: {} points, {:.0}% of them dark, first bite {:?}",
            trail.len(),
            100.0 * dark as f32 / trail.len().max(1) as f32,
            t.reach.first()
        );
    }
    pic.dot(lair, 1.0, [200, 60, 200]);
    pic.dot(stand, 1.0, [255, 255, 255]);
    eprintln!("PICTURE {}", pic.save("route-through-shadows").display());
    // the alleys: the whole town, and each close up
    let half = g.city.half;
    let mut pic = town_picture(
        &mut g,
        -half - 6.0,
        -half - 6.0,
        half + 6.0,
        half + 6.0,
        3.0,
        false,
    );
    for a in &g.city.alleys {
        pic.line(a.ends[0], a.ends[1], 1.2, [220, 60, 220]);
    }
    pic.dot(Vec3::from(g.city.spawn), 2.0, [255, 255, 255]);
    eprintln!("PICTURE {}", pic.save("alleys-town").display());
    for (k, a) in g.city.alleys.clone().iter().enumerate() {
        let m = a.middle();
        let mut pic = town_picture(
            &mut g,
            m.x - 30.0,
            m.z - 30.0,
            m.x + 30.0,
            m.z + 30.0,
            10.0,
            true,
        );
        pic.line(a.ends[0], a.ends[1], 0.15, [220, 60, 220]);
        eprintln!("PICTURE {}", pic.save(&format!("alley-{k}")).display());
    }
    // two spiders from one alley after one player, flanking and not
    let (lair, yaw, stands) = places[alley].clone();
    let stand = stands[pick.min(stands.len() - 1)];
    for name in ["after+wait=0+flank=0", "after+wait=0"] {
        let mut g = town(1987, tune_of(name), false);
        put(&mut g, stand);
        warm(&mut g, lair, 72.0);
        let along = Quat::from_rotation_y(yaw) * Vec3::Z;
        for at in [lair - along * 3.0, lair + along * 3.0] {
            g.spawn_spider(at, yaw).expect("a spider");
            let i = g.spiders.len() - 1;
            g.spiders[i].wits.lair = at;
        }
        let (t, trails) = run(&mut g, stand, 40.0);
        let (lo, hi) = frame(&trails, lair, stand);
        let mut pic = town_picture(&mut g, lo.x, lo.z, hi.x, hi.z, 8.0, true);
        for (k, trail) in trails.iter().enumerate() {
            let c = if k == 0 {
                [60, 230, 255]
            } else {
                [255, 120, 60]
            };
            for w in trail.windows(2) {
                pic.line(w[0], w[1], 0.22, c);
            }
        }
        pic.dot(stand, 1.0, [255, 255, 255]);
        eprintln!("FLANK PICTURE {name}: first bite {:?}", t.reach.first());
        let file = if name.contains("flank=0") {
            "two-spiders-no-flank"
        } else {
            "two-spiders-flank"
        };
        eprintln!("PICTURE {}", pic.save(file).display());
    }
}

/// One alley hunt traced each second and drawn (`PROWL_ALLEY`, `PROWL_PICK`, `PROWL_TUNE`,
/// `PROWL_SECS`), for looking into what a spider does.
#[test]
#[ignore]
fn prowl_trace() {
    let alley: usize = std::env::var("PROWL_ALLEY")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let pick: usize = std::env::var("PROWL_PICK")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let name = std::env::var("PROWL_TUNE").unwrap_or("after".into());
    let secs: f32 = std::env::var("PROWL_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(40.0);
    let places = alley_places(8);
    let (lair, yaw, stands) = places[alley].clone();
    let stand = std::env::var("PROWL_STAND")
        .ok()
        .map(|s| {
            let v: Vec<f32> = s.split(',').filter_map(|x| x.parse().ok()).collect();
            Vec3::new(v[0], 0.0, v[1])
        })
        .unwrap_or(stands[pick.min(stands.len() - 1)]);
    let mut g = town(1987, tune_of(&name), std::env::var("PROWL_HORDE").is_ok());
    put(&mut g, stand);
    warm(&mut g, lair, 72.0);
    g.spawn_spider(lair, yaw).expect("a spider");
    g.spiders[0].wits.lair = lair;
    let mut trail = Vec::new();
    let mut routes = Vec::new();
    for t in 0..(secs / DT) as u64 {
        g.step();
        g.events.clear();
        if let Some(p) = feet(&g) {
            if p.distance(stand) > 1.5 && g.players[0].mode == Mode::Walk {
                put(&mut g, stand);
            }
        }
        let s = &g.spiders[0];
        let (p, r, v, _) = s.spider.torso_state(&g.world);
        if t % 15 == 0 {
            trail.push(p);
        }
        if t % 60 == 0 {
            let f = r * Vec3::Z;
            let route = &s.wits.route;
            eprintln!(
                "TRACE {:.0} s: at ({:.1}, {:.1}) facing ({:.2}, {:.2}) {:.2} m/s, told ({:.2}, {:.2}) x {:.2}; \
                 {:?}; route {} points straight {} reached {}, to {:?}; plans {} stalls {}; bitten {}; \
                 light {:.2}",
                t as f32 * DT,
                p.x,
                p.z,
                f.x,
                f.z,
                v.with_y(0.0).length(),
                s.dir.x,
                s.dir.z,
                s.speed,
                s.wits.mode,
                route.points.len(),
                route.straight,
                route.reached,
                route.points.last().map(|q| (q.x.round(), q.z.round())),
                s.wits.plans,
                s.wits.stalls,
                s.bitten,
                g.den.light.at(p)
            );
            routes.push(route.points.clone());
        }
    }
    let lo = lair.min(stand) - Vec3::splat(15.0);
    let hi = lair.max(stand) + Vec3::splat(15.0);
    let mut pic = town_picture(&mut g, lo.x, lo.z, hi.x, hi.z, 8.0, true);
    for (k, r) in routes.iter().enumerate().step_by(5) {
        let shade = (80 + (k * 10).min(170)) as u8;
        for w in r.windows(2) {
            pic.line(w[0], w[1], 0.08, [shade, 200, 80]);
        }
    }
    for w in trail.windows(2) {
        pic.line(w[0], w[1], 0.2, [60, 230, 255]);
    }
    pic.dot(lair, 0.8, [200, 60, 200]);
    pic.dot(stand, 0.8, [255, 255, 255]);
    eprintln!(
        "PICTURE {}",
        pic.save(&format!("trace-{alley}-{pick}-{name}")).display()
    );
}

// ---------------------------------------------------------------- shooting its red joints

/// The far floor: the player at `AT` with a full `kind` in hand, a spider `d` m ahead (along
/// +Z, turned `turn` from facing them), told to stand and settled.
fn joint_range(kind: crate::guns::Kind, d: f32, turn: f32) -> Game {
    let mut g = far(crate::prowl::Tune::default());
    put(&mut g, AT);
    g.players[0].gun = Some(crate::guns::Gun::full(kind));
    g.players[0].slot = 1;
    let at = AT + Vec3::Z * d;
    g.spawn_spider(at, std::f32::consts::PI + turn)
        .expect("a spider");
    g.spiders[0].told = Some((-Vec3::Z, 0.0));
    for _ in 0..90 {
        g.step();
    }
    g
}

/// The red joints (coxae) the player could aim at: each leg's, nearest first.
fn joints(g: &Game) -> Vec<(usize, Vec3)> {
    let eye = feet(g).unwrap() + Vec3::Y * (HEIGHT - 0.18);
    let s = &g.spiders[0].spider;
    let mut v: Vec<(usize, Vec3)> = (0..lab::spider::LEGS)
        .filter(|&leg| !s.is_off(s.segments[leg * 3]))
        .filter_map(|leg| pose(&g.world, s.segments[leg * 3]).map(|p| (leg, p.0)))
        .collect();
    v.sort_by(|a, b| a.1.distance(eye).total_cmp(&b.1.distance(eye)));
    v
}

/// One aimed shot of `kind` at leg `leg`'s red joint from where the player stands: whether that
/// leg came off (and any other).
fn shoot_joint(g: &mut Game, leg: usize) -> (bool, u32) {
    let at = pose(&g.world, g.spiders[0].spider.segments[leg * 3])
        .unwrap()
        .0;
    let before = g.spiders[0].legs_lost;
    crate::guns::tests::shoot_at(g, at);
    for _ in 0..5 {
        g.step();
    }
    let s = &g.spiders[0].spider;
    (
        s.is_off(s.segments[leg * 3]),
        g.spiders[0].legs_lost - before,
    )
}

/// The hit rate on the red joints (D-100: "i think shooting at a spiders red leg joints should
/// break the leg off, with rifle and shotgun, maybe not pistol"): one aimed shot at each joint in
/// sight of a standing spider, facing you and turned side on, at 10 and 25 m, for each gun;
/// `PROWL_JOINT_TRIES` spiders a case (2).
#[test]
#[ignore]
fn prowl_joint_hits() {
    use crate::guns::Kind;
    let tries: usize = std::env::var("PROWL_JOINT_TRIES")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(2);
    for kind in [Kind::Rifle, Kind::Shotgun, Kind::Pistol] {
        for d in [10.0f32, 25.0] {
            let mut jobs: Vec<Box<dyn FnOnce() -> (u32, u32, u32) + Send>> = Vec::new();
            for t in 0..tries {
                for turn in [0.0f32, std::f32::consts::FRAC_PI_2] {
                    jobs.push(Box::new(move || {
                        let (mut shots, mut off, mut others) = (0, 0, 0);
                        // (the four nearest joints, one shot each, a fresh spider each time)
                        for k in 0..4 {
                            let mut g = joint_range(kind, d, turn + t as f32 * 0.3);
                            let Some(&(leg, _)) = joints(&g).get(k) else {
                                continue;
                            };
                            let (gone, lost) = shoot_joint(&mut g, leg);
                            shots += 1;
                            off += gone as u32;
                            others += lost.saturating_sub(gone as u32);
                        }
                        (shots, off, others)
                    }));
                }
            }
            let (mut shots, mut off, mut others) = (0, 0, 0);
            for (s, o, x) in three_at_a_time(jobs) {
                shots += s;
                off += o;
                others += x;
            }
            eprintln!(
                "JOINTS {kind:?} at {d:.0} m: {off} of {shots} aimed shots took the joint's leg off \
                 ({:.0}%), {others} other legs with them",
                100.0 * off as f32 / shots.max(1) as f32
            );
        }
    }
}

/// D-100: a rifle round at a spider's red joint takes that leg off; a pistol round there does
/// not; the spider short of legs to shots walks on, and short of four or more dies when it can
/// make no way while it hunts (D-61).
#[test]
fn shot_at_its_red_joints_a_spider_loses_legs() {
    use crate::guns::Kind;
    // the pistol: a joint struck, no leg off
    let mut g = joint_range(Kind::Pistol, 10.0, 0.0);
    let mut pistol_off = 0;
    let pistol_shots = 3;
    for k in 0..pistol_shots {
        let leg = joints(&g)[k].0;
        let (gone, lost) = shoot_joint(&mut g, leg);
        pistol_off += lost.max(gone as u32);
    }
    // the rifle: the nearest joints, one round each
    let mut g = joint_range(Kind::Rifle, 10.0, 0.0);
    let mut rifle = Vec::new();
    for _ in 0..3 {
        let leg = joints(&g)[0].0;
        rifle.push(shoot_joint(&mut g, leg).0);
    }
    let severs = g.spiders[0].legs_lost;
    // short of legs to shots, hunting: the two nearest off, then five
    let fate = |n: usize| {
        let mut g = joint_range(Kind::Rifle, 12.0, 0.0);
        let mut taken = 0;
        let mut aimed = 0;
        while taken < n && aimed < 3 * n {
            let list = joints(&g);
            let Some(&(leg, _)) = list.first() else { break };
            taken += shoot_joint(&mut g, leg).0 as usize;
            aimed += 1;
        }
        g.spiders[0].told = None;
        let (mut bite, mut died) = (None, None);
        for t in 0..(90.0 / DT) as u64 {
            g.step();
            if feet(&g).is_some_and(|f| f.distance(AT) > 1.5) && g.players[0].mode == Mode::Walk {
                put(&mut g, AT);
            }
            if bite.is_none() && g.spiders[0].bitten > 0 {
                bite = Some(t as f32 * DT);
            }
            if died.is_none() && g.spiders[0].dead.is_some() {
                died = Some(t as f32 * DT);
                break;
            }
        }
        (taken, aimed, bite, died)
    };
    let two = fate(2);
    let five = fate(5);
    eprintln!(
        "JOINT SHOTS: the pistol, {pistol_shots} aimed at joints from 10 m: {pistol_off} legs off; the \
         rifle, three aimed at the nearest joint from 10 m: {rifle:?}, {severs} legs off; two legs \
         shot off ({} shots): first bite {:?} s, dead {:?} s; five ({} shots): first bite {:?} s, \
         dead {:?} s",
        two.1, two.2, two.3, five.1, five.2, five.3
    );
    assert_eq!(pistol_off, 0, "the pistol broke a joint");
    assert!(
        severs >= 2,
        "the rifle took {severs} legs in three aimed shots"
    );
    assert!(
        two.0 == 2 && two.2.is_some(),
        "two legs short it did not bite: {two:?}"
    );
    assert!(
        five.0 == 5 && five.3.is_some(),
        "five legs short it lived: {five:?}"
    );
}

// ---------------------------------------------------------------- what is kept

/// D-100: every town the tests play has two dark alleys, each a wall a spider walls off a way
/// with, solid from the first step, and dark along its middle.
#[test]
fn two_dark_alleys_in_the_town() {
    for seed in [1987, 7] {
        let mut g = town(seed, crate::prowl::Tune::default(), false);
        assert_eq!(g.city.alleys.len(), 2, "seed {seed}: alleys");
        // (the spiders start in them, the second where the first does not stand)
        let first = g.lair_for(&[], &[]).expect("a lair").0;
        let second = g.lair_for(&[first], &[]).expect("a second lair").0;
        for (k, at) in [first, second].into_iter().enumerate() {
            assert!(
                (at - g.city.alleys[k].middle()).with_y(0.0).length() < 0.5,
                "seed {seed}: spider {k} starts at {at}, not in alley {k}"
            );
        }
        for a in g.city.alleys.clone() {
            // (as the town's maker judged it: from 3 m in from each end, dark on the whole and
            // nowhere twice dark)
            let len = a.ends[0].distance(a.ends[1]);
            let along = (a.ends[1] - a.ends[0]) / len;
            let lights: Vec<f32> = (0..=8)
                .map(|k| {
                    g.den
                        .light
                        .at(a.ends[0] + along * (3.0 + (len - 6.0) * k as f32 / 8.0))
                })
                .collect();
            let mean = lights.iter().sum::<f32>() / lights.len() as f32;
            let most = lights.iter().copied().fold(0.0, f32::max);
            let w = a.walls[0];
            let top = g.floor_at((w[0] + w[3]) / 2.0, (w[2] + w[5]) / 2.0, 10.0);
            eprintln!(
                "ALLEY seed {seed} about ({:.1}, {:.1}), {len:.1} m long: light along it {:?}, \
                 {mean:.3} on the whole; its wall's top {top:.2} m",
                a.middle().x,
                a.middle().z,
                lights
                    .iter()
                    .map(|l| (l * 1000.0).round() / 1000.0)
                    .collect::<Vec<_>>()
            );
            assert!(
                mean < dark::DARK,
                "seed {seed}: an alley lit {mean} on the whole"
            );
            assert!(
                most < 2.0 * dark::DARK,
                "seed {seed}: an alley lit {most} in a place"
            );
            assert!(
                (top - w[4]).abs() < 0.05,
                "seed {seed}: its wall is not solid ({top})"
            );
        }
    }
}

/// D-100: a spider goes round a parked car to the player hiding behind it (it walked into the
/// car before, and stayed).
#[test]
fn a_spider_goes_round_a_car_to_you() {
    let (t, _) = behind_car(0.0, crate::prowl::Tune::default(), 40.0);
    eprintln!(
        "CAR: first bite {:?} s, shielded {:.1} s, stuck deaths {}",
        t.reach.first(),
        t.shielded,
        t.stuck
    );
    assert!(
        t.reach.first().is_some_and(|s| *s < 30.0),
        "it did not reach you: {t:?}"
    );
    assert_eq!(t.stuck, 0);
}

/// D-100: a spider idle under a street lamp walks into the dark and stays there.
#[test]
fn an_idle_spider_leaves_the_light() {
    let mut g = town(1987, crate::prowl::Tune::default(), false);
    let far = AT + Vec3::new(0.0, 0.0, 300.0);
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(5.0, 1.0, 5.0)).unwrap(),
            &BodySettings::new_static().position(RVec3::new(far.x, -1.0, far.z)),
        )
        .unwrap();
    put(&mut g, far);
    // (a lit place on the ground with deep dark within 25 m of it, the nearest such to where the
    // spider was set down until D-140, (-60, -45): the dark it went to there was behind the auto
    // shop, which moved to the north district)
    let was = Vec3::new(-60.0, 0.0, -45.0);
    let mut spots: Vec<Vec3> = (0..61 * 61)
        .map(|k| {
            Vec3::new(
                -120.0 + (k % 61) as f32 * 4.0,
                0.0,
                -120.0 + (k / 61) as f32 * 4.0,
            )
        })
        .collect();
    spots.sort_by(|a, b| a.distance(was).total_cmp(&b.distance(was)));
    let ground = |g: &Game, p: Vec3| {
        let y = g.floor_at(p.x, p.z, 2.0);
        (y < 0.3 && !g.in_solid(Vec3::new(p.x, y + 1.0, p.z))).then_some(p.with_y(y))
    };
    let at = spots
        .into_iter()
        .find_map(|p| {
            let p = ground(&g, p)?;
            if g.den.light.at(p) < 1.0 {
                return None;
            }
            let dark_near = (0..13 * 13).any(|k| {
                let q = p + Vec3::new(
                    (k % 13) as f32 * 4.0 - 24.0,
                    0.0,
                    (k / 13) as f32 * 4.0 - 24.0,
                );
                let d = q.with_y(0.0).distance(p.with_y(0.0));
                d > 8.0
                    && d < 25.0
                    && ground(&g, q).is_some_and(|q| g.den.light.at(q) < dark::DARK * 0.3)
            });
            dark_near.then_some(p)
        })
        .expect("a lit place with the dark near it");
    warm(&mut g, at, 72.0);
    let lit = g.den.light.at(at);
    g.spawn_spider(at, 0.0).expect("a spider");
    let mut dark_at = None;
    for t in 0..(60.0 / DT) as u64 {
        g.step();
        let p = g.spiders[0].spider.torso_state(&g.world).0;
        if dark_at.is_none() && g.den.light.dark(p) {
            dark_at = Some(t as f32 * DT);
        }
    }
    let end = g.spiders[0].spider.torso_state(&g.world).0;
    let lit_end = g.den.light.at(end);
    eprintln!(
        "IDLE: set down lit {lit:.2}; in the dark from {dark_at:?} s; at 60 s {:.1} m off, lit {lit_end:.3}",
        (end - at).with_y(0.0).length()
    );
    assert!(lit > 0.5, "the place is not lit ({lit})");
    assert!(lit_end < dark::DARK, "it stands lit ({lit_end})");
}
