//! The town's map for the cars' centre screens (D-178's addition; the owner, 2026-11-15: "a map can
//! be added to the tesla's screens but it still must be ascii and retro futuristic").
//!
//! - **What it is made of**: the drivers' own road graph (`autodrive::Roads::whole`: the town's
//!   streets, the ring highway and its bridge), each carriageway a segment with its half width; the
//!   race track's middle line round the ring; what is built, as a mask of 2 m cells (every box of
//!   the town and of each plot re-made since, D-176, taller than a person and larger than a car's
//!   footprint, turned boxes as turned); and the places the cybercabs go, by name.
//! - **Sent once** to a page, gzipped, at `/map/<key>.json` (its key in the welcome), and made
//!   again when the town changes (the day's plots re-made, a street moved): a new key and a `map`
//!   event. The page draws it on a centre screen in braille dots round the car, heading up
//!   (`@map` in a screen's file); nothing of it crosses the socket while anyone drives.

use super::*;

/// The built mask's cell (m), and what counts as built: taller than this (m) with a footprint of at
/// least this (m²).
const CELL: f32 = 2.0;
const TALL: f32 = 2.2;
const FOOT: f32 = 6.0;
/// The track's middle line drawn with this many points.
const TRACK_POINTS: usize = 96;

impl Game {
    /// The map as the pages read it.
    pub(crate) fn map_json(&self) -> String {
        let roads = crate::autodrive::Roads::whole(&self.city, crate::cab::HIGHWAY);
        let segs: Vec<Value> = roads
            .edges
            .iter()
            .enumerate()
            .map(|(k, &[a, b])| {
                let (p, q) = (roads.nodes[a], roads.nodes[b]);
                let r1 = |v: f32| (v * 10.0).round() / 10.0;
                json!([
                    r1(p.x),
                    r1(p.z),
                    r1(q.x),
                    r1(q.z),
                    r1(roads.half.get(k).copied().unwrap_or(city::STREET / 2.0)),
                    u8::from(roads.speed.get(k).copied().flatten().is_some())
                ])
            })
            .collect();
        // the race track's middle: the ring at its distance from the highway's inner edge
        let h0 = self.city.half + city::HW_VERGE;
        let track: Vec<Value> = if self.city.track.is_some() {
            let r = h0 + (city::TRACK_IN + city::TRACK_OUT) / 2.0;
            ring(r)
                .into_iter()
                .map(|p| json!([(p.x * 10.0).round() / 10.0, (p.z * 10.0).round() / 10.0]))
                .collect()
        } else {
            Vec::new()
        };
        // what is built
        let reach = h0 + city::EDGE_IN + 20.0;
        let n = (2.0 * reach / CELL).ceil() as usize;
        let mut bits = vec![0u8; (n * n).div_ceil(8)];
        let mut mark = |x0: f32, z0: f32, x1: f32, z1: f32, inside: &dyn Fn(f32, f32) -> bool| {
            let c = |v: f32| (((v + reach) / CELL).floor().max(0.0) as usize).min(n - 1);
            for j in c(z0)..=c(z1) {
                for i in c(x0)..=c(x1) {
                    let (x, z) = (
                        -reach + (i as f32 + 0.5) * CELL,
                        -reach + (j as f32 + 0.5) * CELL,
                    );
                    if inside(x, z) {
                        let k = j * n + i;
                        bits[k / 8] |= 1 << (k % 8);
                    }
                }
            }
        };
        let parts = self
            .city
            .parts
            .iter()
            .chain(self.city.plots.iter().flat_map(|f| f.parts.iter()));
        for p in parts {
            match p {
                city::Part::Box { b, .. } => {
                    let (lo, hi) = (
                        Vec3::new(b[0].min(b[3]), b[1].min(b[4]), b[2].min(b[5])),
                        Vec3::new(b[0].max(b[3]), b[1].max(b[4]), b[2].max(b[5])),
                    );
                    if hi.y > TALL && (hi.x - lo.x) * (hi.z - lo.z) >= FOOT {
                        mark(lo.x, lo.z, hi.x, hi.z, &|_, _| true);
                    }
                }
                city::Part::Rbox { c, h, q, .. } => {
                    let rot = Quat::from_xyzw(q[0], q[1], q[2], q[3]).normalize();
                    let (cv, hv) = (Vec3::from(*c), Vec3::from(*h));
                    let top = cv.y + hv.y;
                    if top <= TALL || 4.0 * hv.x * hv.z < FOOT {
                        continue;
                    }
                    let (ax, az) = (rot * Vec3::X, rot * Vec3::Z);
                    let ex = (ax.x.abs() * hv.x + az.x.abs() * hv.z) + 0.01;
                    let ez = (ax.z.abs() * hv.x + az.z.abs() * hv.z) + 0.01;
                    let inv = rot.inverse();
                    mark(cv.x - ex, cv.z - ez, cv.x + ex, cv.z + ez, &|x, z| {
                        let l = inv * (Vec3::new(x, cv.y, z) - cv);
                        l.x.abs() <= hv.x && l.z.abs() <= hv.z
                    });
                }
                city::Part::Cyl { x, z, r, h, y, .. } if *r > 1.5 && y + h > TALL => {
                    let (x, z, r) = (*x, *z, *r);
                    mark(x - r, z - r, x + r, z + r, &|a, b| {
                        (a - x).hypot(b - z) <= r
                    });
                }
                _ => {}
            }
        }
        let built = json!({
            "x0": -reach,
            "z0": -reach,
            "cell": CELL,
            "n": n,
            "bits": base64(&bits),
        });
        // the places, by the names the cybercabs give them (no "THE"), and the track by its line
        let mut labels: Vec<Value> = crate::cab::PLACES
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let name = p.name.strip_prefix("THE ").unwrap_or(p.name);
                // (where the town's places stand, D-180's stage 4)
                let (at, _) = crate::cab::place_at(&self.city, i);
                json!([at[0], at[2], name])
            })
            .collect();
        if let Some(t) = &self.city.track {
            let m = (t.line[0] + t.line[1]) / 2.0;
            labels.push(json!([m.x, m.z, "START"]));
        }
        json!({
            "roads": segs,
            "track": track,
            "trackHalf": city::TRACK_WIDTH / 2.0,
            "built": built,
            "labels": labels,
        })
        .to_string()
    }

    /// The map made again; if it changed, its key kept and the pages told (a `map` event).
    pub(crate) fn refresh_map(&mut self) {
        let json = self.map_json();
        let key = net::fnv(json.as_bytes());
        if key == self.shows.map_key {
            return;
        }
        println!(
            "play: the centre screens' map made: {} bytes, key {key}",
            json.len()
        );
        *map_store().lock().unwrap_or_else(|e| e.into_inner()) =
            Some((key.clone(), std::sync::Arc::new(json), None));
        let told = !self.shows.map_key.is_empty();
        self.shows.map_key = key.clone();
        if told {
            self.event("map", Vec3::ZERO, json!({"key": key}));
        }
    }
}

/// The ring at `r` from the middle (as `city::out_of` measures it: straight sides, corners round
/// about points `HW_CORNER` out along each diagonal), `TRACK_POINTS` points round, closed.
fn ring(r: f32) -> Vec<Vec3> {
    let c = city::HW_CORNER;
    let rc = r - c;
    let mut out = Vec::with_capacity(TRACK_POINTS + 1);
    // (each corner a quarter circle; the straights join them)
    let per = TRACK_POINTS / 4;
    for k in 0..4 {
        let (sx, sz) = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)][k];
        let a0 = k as f32 * std::f32::consts::FRAC_PI_2;
        for j in 0..per {
            let a = a0 + std::f32::consts::FRAC_PI_2 * j as f32 / (per - 1) as f32;
            out.push(Vec3::new(sx * c + rc * a.cos(), 0.0, sz * c + rc * a.sin()));
        }
    }
    if let Some(&f) = out.first() {
        out.push(f);
    }
    out
}

/// `bytes` as base64 (the standard alphabet, padded), as a page's `atob` reads it.
fn base64(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        for k in 0..4 {
            if k <= c.len() {
                out.push(A[(n >> (18 - 6 * k) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

type Stored = (
    String,
    std::sync::Arc<String>,
    Option<std::sync::Arc<Vec<u8>>>,
);

fn map_store() -> &'static std::sync::Mutex<Option<Stored>> {
    static S: std::sync::Mutex<Option<Stored>> = std::sync::Mutex::new(None);
    &S
}

/// The map gzipped, if `key` is its key now (made once a key).
pub(crate) fn map_gz(key: &str) -> Option<std::sync::Arc<Vec<u8>>> {
    use std::io::Write as _;
    let mut g = map_store().lock().unwrap_or_else(|e| e.into_inner());
    let (k, json, gz) = g.as_mut()?;
    if k != key {
        return None;
    }
    if let Some(z) = gz {
        return Some(z.clone());
    }
    let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::new(6));
    e.write_all(json.as_bytes()).ok()?;
    let z = std::sync::Arc::new(e.finish().ok()?);
    *gz = Some(z.clone());
    Some(z)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_as_a_page_reads_it() {
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"M"), "TQ==");
    }

    /// The ring's points stand at its distance from the middle as `city::out_of` measures it.
    #[test]
    fn the_ring_is_the_track_middle() {
        let r = 400.0;
        for p in ring(r) {
            assert!(
                (city::out_of(p, 0.0) - r).abs() < 0.05,
                "{p} at {}",
                city::out_of(p, 0.0)
            );
        }
    }
}
