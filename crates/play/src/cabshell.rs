//! The cybercab's shell drawn as one piece (D-148's second addition; the owner, 2026-11-12: "i
//! think the cybercabs need to look more like a one piece exoskeleton, even if it's just tight
//! seams. but the gold color is right. any chance we can make it more metallic looking?").
//!
//! The cab's painted panels stay the bodies they were (`vehicles/cab.toml`: its doors still swing up
//! on their hinges, its wings and quarters still crush, its frunk lid still opens). Only what is
//! drawn changes: each panel's box is hidden, and in its place is that panel's share of one shell,
//! big flat facets laid out once in the chassis's frame and cut along the panels' edges with a
//! seam `2 * SEAM` wide between them. Down each side, from the sill up: a facet leaning out to a
//! crease (a glowing cyan line runs along it), a facet leaning in to the belt, then upright to the
//! roof's edge round the glass. Over the top: the bonnet and the fastback flat in the middle with a
//! chamfer down to each side, rails over the canopy's glass from the screen's pillars back, a face
//! across the nose behind its lamps and grille and one across the tail. The wheels sit in faceted
//! arches. Every facet is in the car's paint and drawn as metal where the page can afford it
//! (`metal`).

use super::*;
use crate::cyber::Faces;

/// Half a seam's width (m): the shell's pieces stand this far back from each edge they share.
pub(crate) const SEAM: f32 = 0.0035;

// The side's profile (heights against the chassis's middle, m; the floor pan's top is 0.15 up):
// the sill, the crease, the belt (the glass's foot), the roof's edge and its top.
const Y_SILL: f32 = -0.16;
const Y_CREASE: f32 = 0.10;
const Y_BELT: f32 = 0.37;
const Y_EDGE: f32 = 0.86;
const Y_ROOF: f32 = 1.012;
// How far out the side stands (m): at the sill, the crease and the belt and above; the canopy's
// edge, where the rails meet its glass; the edge of the bonnet's flat.
const X_SILL: f32 = 0.862;
const X_CREASE: f32 = 0.886;
const X_BELT: f32 = 0.852;
const X_ROOF: f32 = 0.74;
const X_FLAT: f32 = 0.70;
// The wheels' arches: their middles (along, up) and their radius.
const WHEEL_Z: f32 = 1.4;
const WHEEL_Y: f32 = -0.17;
const ARCH: f32 = 0.43;
// Where the side's pieces meet along the car (m): the tail's face, the quarter and the fixed side,
// the fixed side and the door, the door and the wing, the nose's face.
const Z_TAIL: f32 = -2.085;
const Z_QUARTER: f32 = -1.45;
const Z_DOOR: f32 = -0.46;
const Z_WING: f32 = 0.90;
const Z_NOSE: f32 = 2.06;
// The bonnet's two halves meet here; the canopy's rails and the fastback here.
const Z_BONNET: f32 = 1.54;
const Z_BACK: f32 = -0.88;
// The glass in the side: the door's (along, its top) and the fixed side's (along, foot and top).
const DOOR_GLASS: [f32; 2] = [-0.31, 0.55];
const DOOR_GLASS_TOP: f32 = 0.83;
const BACK_GLASS: [f32; 2] = [-1.03, -0.53];
const BACK_GLASS_Y: [f32; 2] = [0.41, 0.83];
/// The chamfer's drop from the bonnet's flat to the side (m), and from the fastback's at its tail.
const DROP: f32 = 0.045;

/// The panels drawn as the shell, their boxes hidden: each one's middle and tilt (degrees) in the
/// file, its right-hand twin by its x.
pub(crate) const PANELS: [(&str, [f32; 3], [f32; 3]); 12] = [
    ("side_l", [0.85, 0.11, -0.97], [0.0, 0.0, 0.0]),
    ("door_l", [0.85, 0.11, 0.22], [0.0, 0.0, 0.0]),
    ("quarter_l", [0.85, 0.1, -1.83], [0.0, 0.0, 0.0]),
    ("wing_l", [0.85, 0.06, 1.6], [8.0, 0.0, 0.0]),
    ("pillar_rl", [0.82, 0.5, -1.37], [-23.0, 0.0, 0.0]),
    ("pillar_fl", [0.77, 0.69, 0.625], [-55.7, 0.0, 0.0]),
    ("bonnet_rear", [0.0, 0.33, 1.29], [9.0, 0.0, 0.0]),
    ("bonnet_front", [0.0, 0.245, 1.79], [9.0, 0.0, 0.0]),
    ("tailgate", [0.0, 0.69, -1.45], [-23.0, 0.0, 0.0]),
    ("roof", [0.0, 0.985, -0.35], [0.0, 0.0, 0.0]),
    ("tail", [0.0, 0.27, -2.07], [0.0, 0.0, 0.0]),
    ("grille", [0.0, 0.04, 2.08], [0.0, 0.0, 0.0]),
];

/// The cab's panels whose own boxes are not drawn: the shell is (the roof's glass and the grille
/// carry a share of it but are drawn as they were).
pub(crate) fn hides(model: &str, part: &str) -> bool {
    model == crate::cab::MODEL
        && !matches!(part, "roof" | "grille")
        && PANELS
            .iter()
            .any(|p| p.0 == part || twin(p.0).as_deref() == Some(part))
}

/// A panel's name without its side's letter (`side_l` and `side_r` both `side_`, `pillar_rl`
/// `pillar_r`), and its side (1 left, -1 right); a panel across the middle as it is, 1.
fn sided(part: &str) -> (&str, f32) {
    let stem = &part[..part.len().saturating_sub(1)];
    let paired = PANELS
        .iter()
        .any(|p| p.1[0] > 0.0 && &p.0[..p.0.len() - 1] == stem);
    match part.as_bytes().last() {
        Some(b'l') if paired => (&part[..part.len() - 1], 1.0),
        Some(b'r') if paired => (&part[..part.len() - 1], -1.0),
        _ => (part, 1.0),
    }
}

/// A left-hand panel's right-hand twin's name.
fn twin(left: &str) -> Option<String> {
    PANELS
        .iter()
        .find(|p| p.0 == left && p.1[0] > 0.0)
        .and_then(|_| left.strip_suffix('l'))
        .map(|s| format!("{s}r"))
}

/// Panel `part`'s place and tilt as a rotation: its own and its twin's, mirrored; and which side it
/// is on (1 left, -1 right, 0 across the middle).
fn frame(part: &str) -> Option<(Vec3, Quat, f32)> {
    for (name, at, tilt) in PANELS {
        let [tx, ty, tz] = tilt.map(f32::to_radians);
        let q = Quat::from_euler(glam::EulerRot::XYZ, tx, ty, tz);
        if name == part {
            return Some((Vec3::from(at), q, if at[0] > 0.0 { 1.0 } else { 0.0 }));
        }
        if twin(name).as_deref() == Some(part) {
            return Some((Vec3::new(-at[0], at[1], at[2]), q, -1.0));
        }
    }
    None
}

/// How far out the side stands at height `y`: the sill's facet, the crease's, upright above the belt.
fn x_side(y: f32) -> f32 {
    if y <= Y_CREASE {
        X_SILL + (X_CREASE - X_SILL) * (y - Y_SILL) / (Y_CREASE - Y_SILL)
    } else if y <= Y_BELT {
        X_CREASE + (X_BELT - X_CREASE) * (y - Y_CREASE) / (Y_BELT - Y_CREASE)
    } else {
        X_BELT
    }
}

/// The bonnet's flat's height along the car (the frunk lid's and the nose's top, sloping 9°).
fn y_bonnet(z: f32) -> f32 {
    0.355 - (z - 1.29) * 0.1584
}

/// The fastback's flat from the canopy's back down to the tail.
fn y_fastback(z: f32) -> f32 {
    Y_ROOF + (z - Z_BACK) * (Y_ROOF - 0.447) / (Z_BACK - Z_TAIL)
}

/// The fastback's chamfer's drop to the side: the canopy's rails' at its front, `DROP` at the tail.
fn fastback_drop(z: f32) -> f32 {
    let k = ((z - Z_BACK) / (Z_TAIL - Z_BACK)).clamp(0.0, 1.0);
    (Y_ROOF - Y_EDGE) + (DROP - (Y_ROOF - Y_EDGE)) * k
}

/// The side's top, where the chamfers from the bonnet and the fastback come down to it and the
/// canopy's rails meet it.
fn y_side_top(z: f32) -> f32 {
    if z < Z_BACK {
        y_fastback(z) - fastback_drop(z)
    } else {
        Y_EDGE
    }
}

/// The windscreen's edge along the side (its outer face).
fn y_screen(z: f32) -> f32 {
    0.425 + (1.05 - z) * 0.6824
}

/// The side's band's top: the belt, or lower in front where the bonnet's chamfer comes down.
fn y_band_top(z: f32) -> f32 {
    Y_BELT.min(y_bonnet(z) - DROP)
}

/// The side's foot: the sill, or a wheel's arch.
fn y_foot(z: f32) -> f32 {
    let d = (z.abs() - WHEEL_Z).abs();
    if d < ARCH {
        Y_SILL.max(WHEEL_Y + (ARCH * ARCH - d * d).sqrt())
    } else {
        Y_SILL
    }
}

/// The places along the car a strip from `za` to `zb` is cut at: its ends, the arches' facets'
/// corners, where its top bends, and every `every` m.
fn cuts(za: f32, zb: f32, every: f32) -> Vec<f32> {
    let mut z = vec![za, zb];
    for w in [WHEEL_Z, -WHEEL_Z] {
        for k in 0..=8 {
            z.push(w + ARCH * (std::f32::consts::PI * k as f32 / 8.0).cos());
        }
    }
    z.extend([0.911, 1.043, 1.29, Z_BACK, -1.05]);
    let mut t = za;
    while t < zb {
        z.push(t);
        t += every;
    }
    z.retain(|&v| v >= za && v <= zb);
    z.sort_by(f32::total_cmp);
    z.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
    z
}

/// A point on the side (`s` 1 left, -1 right) at `z` along and `y` up.
fn side(s: f32, z: f32, y: f32) -> Vec3 {
    Vec3::new(s * x_side(y), y, z)
}

/// The side's band from its foot up to `top` (at most the belt) between `za` and `zb`: the facet
/// below the crease and the one above it.
fn band(f: &mut Faces, s: f32, za: f32, zb: f32, top: &dyn Fn(f32) -> f32) {
    let z = cuts(za, zb, 0.3);
    for w in z.windows(2) {
        let (z1, z2) = (w[0], w[1]);
        let (b1, b2) = (y_foot(z1), y_foot(z2));
        let (t1, t2) = (top(z1).min(Y_BELT), top(z2).min(Y_BELT));
        let (l1, l2) = (b1.min(Y_CREASE), b2.min(Y_CREASE));
        let (m1, m2) = (t1.min(Y_CREASE), t2.min(Y_CREASE));
        if (m1 - l1) + (m2 - l2) > 1e-4 {
            f.quad(
                side(s, z1, l1),
                side(s, z2, l2),
                side(s, z2, m2),
                side(s, z1, m1),
            );
        }
        let (u1, u2) = (b1.max(Y_CREASE).min(t1), b2.max(Y_CREASE).min(t2));
        if (t1 - u1) + (t2 - u2) > 1e-4 {
            f.quad(
                side(s, z1, u1),
                side(s, z2, u2),
                side(s, z2, t2),
                side(s, z1, t1),
            );
        }
    }
}

/// Upright side above the belt between `za` and `zb`, from `lo` up to `hi`.
fn upright(
    f: &mut Faces,
    s: f32,
    za: f32,
    zb: f32,
    lo: &dyn Fn(f32) -> f32,
    hi: &dyn Fn(f32) -> f32,
) {
    let z = cuts(za, zb, 0.05);
    let x = s * X_BELT;
    for w in z.windows(2) {
        let (z1, z2) = (w[0], w[1]);
        let (a1, a2) = (lo(z1), lo(z2));
        let (b1, b2) = (hi(z1).max(a1), hi(z2).max(a2));
        if (b1 - a1) + (b2 - a2) > 1e-4 {
            f.quad(
                Vec3::new(x, a1, z1),
                Vec3::new(x, a2, z2),
                Vec3::new(x, b2, z2),
                Vec3::new(x, b1, z1),
            );
        }
    }
}

/// A flat in the middle (`half` either side) and a chamfer down to each side between `za` and
/// `zb`: its flat's height `y`, its chamfer's outer edge (how far out, how high) `out`.
fn top(
    f: &mut Faces,
    za: f32,
    zb: f32,
    half: f32,
    y: &dyn Fn(f32) -> f32,
    out: &dyn Fn(f32) -> (f32, f32),
) {
    let z = cuts(za, zb, 0.25);
    for w in z.windows(2) {
        let (z1, z2) = (w[0], w[1]);
        f.quad(
            Vec3::new(-half, y(z1), z1),
            Vec3::new(half, y(z1), z1),
            Vec3::new(half, y(z2), z2),
            Vec3::new(-half, y(z2), z2),
        );
        for s in [1.0f32, -1.0] {
            let (o1, o2) = (out(z1), out(z2));
            let (a, b) = (
                Vec3::new(s * half, y(z1), z1),
                Vec3::new(s * half, y(z2), z2),
            );
            let (c, d) = (Vec3::new(s * o2.0, o2.1, z2), Vec3::new(s * o1.0, o1.1, z1));
            f.tri(a, b, c);
            f.tri(a, c, d);
        }
    }
}

/// A flat polygon round `pts` (convex, in order), fanned from its middle.
fn fan(f: &mut Faces, pts: &[Vec3]) {
    let mid = pts.iter().copied().sum::<Vec3>() / pts.len() as f32;
    for k in 0..pts.len() {
        f.tri(mid, pts[k], pts[(k + 1) % pts.len()]);
    }
}

/// A face across the car at `z`, up from `foot`, following the side's profile to `shoulder` and
/// over a chamfer to a flat `half` either side at `crown`.
fn face(f: &mut Faces, z: f32, foot: f32, shoulder: f32, half: f32, crown: f32) {
    let mut left = Vec::new();
    for y in [foot, Y_CREASE, Y_BELT.min(shoulder), shoulder] {
        if y >= foot && y <= shoulder && left.last().is_none_or(|p: &Vec3| (p.y - y).abs() > 1e-4) {
            left.push(Vec3::new(x_side(y), y, z));
        }
    }
    left.push(Vec3::new(half, crown, z));
    let mut pts = left.clone();
    pts.extend(left.iter().rev().map(|p| Vec3::new(-p.x, p.y, p.z)));
    pts.dedup_by(|a, b| a.distance(*b) < 1e-4);
    fan(f, &pts);
}

/// Panel `part`'s share of the shell, in the chassis's frame.
pub(crate) fn faces(part: &str) -> Faces {
    let mut f = Faces::default();
    let (base, s) = sided(part);
    match base {
        // the quarter: the band from the tail's face to the fixed side, under the sail
        "quarter_" => band(&mut f, s, Z_TAIL, Z_QUARTER - SEAM, &|_| Y_BELT - SEAM),
        // the sail: upright over the quarter, up to the fastback's chamfer
        "pillar_r" => upright(
            &mut f,
            s,
            Z_TAIL,
            Z_QUARTER - SEAM,
            &|_| Y_BELT + SEAM,
            &|z| y_side_top(z) - SEAM,
        ),
        // the fixed side: its band, and upright round its glass to the roof's edge
        "side_" => {
            band(&mut f, s, Z_QUARTER + SEAM, Z_DOOR - SEAM, &|_| Y_BELT);
            let top = |z: f32| y_side_top(z) - SEAM;
            upright(
                &mut f,
                s,
                Z_QUARTER + SEAM,
                BACK_GLASS[0],
                &|_| Y_BELT,
                &top,
            );
            upright(
                &mut f,
                s,
                BACK_GLASS[0],
                BACK_GLASS[1],
                &|_| Y_BELT,
                &|_| BACK_GLASS_Y[0],
            );
            upright(
                &mut f,
                s,
                BACK_GLASS[0],
                BACK_GLASS[1],
                &|_| BACK_GLASS_Y[1],
                &top,
            );
            upright(&mut f, s, BACK_GLASS[1], Z_DOOR - SEAM, &|_| Y_BELT, &top);
        }
        // the door: its band, and upright round its glass to the roof's edge and the windscreen's
        "door_" => {
            band(&mut f, s, Z_DOOR + SEAM, Z_WING - SEAM, &|_| Y_BELT);
            let top = |z: f32| (Y_EDGE - SEAM).min(y_screen(z) - SEAM);
            upright(&mut f, s, Z_DOOR + SEAM, DOOR_GLASS[0], &|_| Y_BELT, &top);
            upright(
                &mut f,
                s,
                DOOR_GLASS[0],
                DOOR_GLASS[1],
                &|_| DOOR_GLASS_TOP,
                &top,
            );
            upright(&mut f, s, DOOR_GLASS[1], Z_WING - SEAM, &|_| Y_BELT, &top);
        }
        // the wing: its band up to the bonnet's chamfer, and up to the windscreen's pillar behind it
        "wing_" => {
            band(&mut f, s, Z_WING + SEAM, Z_NOSE, &|z| y_band_top(z) - SEAM);
            upright(
                &mut f,
                s,
                Z_WING + SEAM,
                1.043,
                &|z| y_band_top(z) - SEAM,
                &|z| y_screen(z) - SEAM,
            );
        }
        // the windscreen's pillar: a chamfer from the screen's edge out to the side, up to the rails
        "pillar_f" => {
            let (z_in, z_out) = (0.219, 0.413);
            f.quad(
                Vec3::new(s * X_ROOF, y_screen(z_in) + 0.02, z_in),
                Vec3::new(s * X_ROOF, y_screen(1.05) + 0.02, 1.05),
                Vec3::new(s * X_BELT, y_screen(1.05) + SEAM, 1.05),
                Vec3::new(s * X_BELT, y_screen(z_out) + SEAM, z_out),
            );
        }
        // the bonnet's halves: the flat and its chamfers to the wings
        "bonnet_rear" | "bonnet_front" => {
            let (za, zb) = if part == "bonnet_rear" {
                (1.043, Z_BONNET - SEAM)
            } else {
                (Z_BONNET + SEAM, Z_NOSE)
            };
            top(&mut f, za, zb, X_FLAT, &y_bonnet, &|z| {
                let y = y_band_top(z) + SEAM;
                (x_side(y), y)
            });
        }
        // the fastback: the flat and its chamfers to the sails and the fixed sides
        "tailgate" => top(&mut f, Z_TAIL, Z_BACK - SEAM, X_ROOF, &y_fastback, &|z| {
            (X_BELT, y_side_top(z) + SEAM)
        }),
        // the canopy's rails: a chamfer each side from its glass out to the roof's edge, from the
        // fastback to the windscreen's pillars, and a header across over the screen's top
        "roof" => {
            let (z_in, z_out) = (0.219 - SEAM, 0.413 - SEAM);
            for s in [1.0f32, -1.0] {
                f.quad(
                    Vec3::new(s * X_ROOF, Y_ROOF, Z_BACK + SEAM),
                    Vec3::new(s * X_ROOF, Y_ROOF, z_in),
                    Vec3::new(s * X_BELT, Y_EDGE + SEAM, z_out),
                    Vec3::new(s * X_BELT, Y_EDGE + SEAM, Z_BACK + SEAM),
                );
            }
            f.quad(
                Vec3::new(-X_ROOF, Y_ROOF + 0.002, 0.15),
                Vec3::new(X_ROOF, Y_ROOF + 0.002, 0.15),
                Vec3::new(X_ROOF, Y_ROOF, z_in),
                Vec3::new(-X_ROOF, Y_ROOF, z_in),
            );
        }
        // the tail's face, under its lamp bar, up to the fastback's end
        "tail" => {
            let z = Z_TAIL - 0.003;
            face(
                &mut f,
                z,
                0.045,
                y_side_top(Z_TAIL) - SEAM,
                X_ROOF,
                y_fastback(Z_TAIL) - SEAM,
            );
        }
        // the nose's face behind its lamps and grille, up to the bonnet's front edge
        "grille" => {
            face(
                &mut f,
                Z_NOSE + 0.004,
                0.015,
                y_band_top(Z_NOSE),
                X_FLAT,
                y_bonnet(Z_NOSE),
            );
        }
        _ => {}
    }
    f
}

/// The glowing line along each side's crease, on panel `part` (in the chassis's frame: its middle,
/// its size), broken over the arches.
fn creases(part: &str) -> Vec<(Vec3, Vec3)> {
    let (base, s) = sided(part);
    let spans: &[[f32; 2]] = match base {
        "quarter_" => &[[Z_TAIL, -1.735]],
        "side_" => &[[-1.065, Z_DOOR - SEAM]],
        "door_" => &[[Z_DOOR + SEAM, Z_WING - SEAM]],
        "wing_" => &[[Z_WING + SEAM, 1.065], [1.735, Z_NOSE]],
        _ => &[],
    };
    spans
        .iter()
        .map(|[a, b]| {
            (
                Vec3::new(s * (X_CREASE + 0.002), Y_CREASE, (a + b) / 2.0),
                Vec3::new(0.008, 0.016, b - a),
            )
        })
        .collect()
}

/// What panel `part` of the cab draws as its share of the shell: its facets as one `poly` in its
/// own frame, in the car's paint (`retro::BODY`), metal; and the glowing crease along it.
pub(crate) fn dress(part: &str) -> Option<Vec<Vis>> {
    let (at, q, _) = frame(part)?;
    let inv = q.inverse();
    let local = |p: Vec3| inv * (p - at);
    let f = faces(part);
    let mut v = Vec::new();
    let mut own = Faces::default();
    for t in f.idx.chunks(3) {
        own.tri(
            local(f.pts[t[0] as usize]),
            local(f.pts[t[1] as usize]),
            local(f.pts[t[2] as usize]),
        );
    }
    if let Some(p) = own.vis(json!({ crate::retro::BODY: true, "metal": true, "fixed": true })) {
        v.push(p);
    }
    for (mid, size) in creases(part) {
        v.push(Vis {
            kind: "box",
            dims: (size / 2.0).to_array(),
            at: local(mid),
            rot: inv,
            colour: json!({"glow": "#19d3e0"}),
        });
    }
    Some(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether a ray from `o` along `d` meets triangle `a b c` (Möller and Trumbore).
    fn meets(o: Vec3, d: Vec3, a: Vec3, b: Vec3, c: Vec3) -> bool {
        let (e1, e2) = (b - a, c - a);
        let p = d.cross(e2);
        let det = e1.dot(p);
        if det.abs() < 1e-9 {
            return false;
        }
        let t = o - a;
        let u = t.dot(p) / det;
        let q = t.cross(e1);
        let v = d.dot(q) / det;
        u >= 0.0 && v >= 0.0 && u + v <= 1.0 && e2.dot(q) / det > 0.0
    }

    /// Every piece of the shell, both sides, in the chassis's frame.
    fn all() -> Vec<[Vec3; 3]> {
        let mut tris = Vec::new();
        for (name, _, _) in PANELS {
            for part in std::iter::once(name.to_string()).chain(twin(name)) {
                let f = faces(&part);
                assert!(!f.idx.is_empty(), "{part} has no faces");
                for t in f.idx.chunks(3) {
                    tris.push([0, 1, 2].map(|k| f.pts[t[k] as usize]));
                }
            }
        }
        tris
    }

    /// The owner: "i think the cybercabs need to look more like a one piece exoskeleton, even if
    /// it's just tight seams". Looked at square on, the side from its sill (or its arch) to its belt
    /// all along, and the bonnet and the fastback from above across their flats, are shell but for
    /// the seams: rays at every 13 mm meet a face at 97 in 100 or more; each piece's tilt and place
    /// are its panel's in the file.
    #[test]
    fn the_cab_is_one_shell_with_tight_seams() {
        let tris = all();
        // (a side's rays meet that side's faces only, not the far side's through a gap)
        let hit = |o: Vec3, d: Vec3| {
            tris.iter().any(|t| {
                let mid = (t[0] + t[1] + t[2]) / 3.0;
                (d.x == 0.0 || mid.x * o.x > 0.09) && meets(o, d, t[0], t[1], t[2])
            })
        };
        let (mut side, mut side_n) = (0, 0);
        let mut z = Z_TAIL + 0.004;
        while z < Z_NOSE - 0.004 {
            let mut y = y_foot(z) + 0.01;
            while y < y_band_top(z) - 0.01 {
                for s in [1.0f32, -1.0] {
                    side_n += 1;
                    side += hit(Vec3::new(s * 3.0, y, z), Vec3::new(-s, 0.0, 0.0)) as usize;
                }
                y += 0.013;
            }
            z += 0.013;
        }
        let (mut over, mut over_n) = (0, 0);
        for (za, zb) in [(1.06, Z_NOSE - 0.01), (Z_TAIL + 0.01, Z_BACK - 0.02)] {
            let mut z = za;
            while z < zb {
                let mut x = -0.65;
                while x < 0.65 {
                    over_n += 1;
                    over += hit(Vec3::new(x, 3.0, z), Vec3::NEG_Y) as usize;
                    x += 0.013;
                }
                z += 0.013;
            }
        }
        let (a, b) = (side as f32 / side_n as f32, over as f32 / over_n as f32);
        println!(
            "CAB SHELL: {} faces; the sides {side} of {side_n} rays met ({:.1}%), the bonnet and the fastback {over} of {over_n} ({:.1}%)",
            tris.len(),
            a * 100.0,
            b * 100.0
        );
        assert!(a > 0.97 && b > 0.97);
        let file = vehicle::load(&repo_root().join(vehicle::model_path(crate::cab::MODEL)))
            .expect("the file");
        for (name, at, tilt) in PANELS {
            let p = file
                .panels
                .iter()
                .find(|p| p.id == name)
                .expect("in the file");
            assert_eq!((p.at, p.tilt), (at, tilt), "{name} moved in the file");
            assert_eq!(
                hides(crate::cab::MODEL, name),
                !matches!(name, "roof" | "grille")
            );
            if let Some(r) = twin(name) {
                let q = file.panels.iter().find(|p| p.id == r).expect("its twin");
                assert_eq!(q.at, [-at[0], at[1], at[2]], "{r} not {name}'s twin");
            }
        }
    }
}
