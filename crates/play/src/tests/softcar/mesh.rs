//! D-202's addition: the mesh sedan in the lab (`crate::meshcar`, the game's own, behind a switch
//! there): today's sedan as points and beams on its Jolt chassis, wrapped as a lab `Cage`.

use super::*;

/// How many points, beams, faces and held points it has.
pub(super) fn counts(c: &Cage) -> (usize, usize, usize, usize) {
    (
        c.body.nodes.len(),
        c.body.beams.len(),
        c.body.faces.len(),
        c.body.anchors.len(),
    )
}

/// The mesh of `file`'s panels on the Jolt car whose chassis is `chassis`, where it stands;
/// `scale` times every beam's yield and break.
pub(super) fn build(world: &PhysicsWorld, chassis: BodyId, file: &VehicleFile, scale: f32) -> Cage {
    let body = crate::meshcar::build(world, chassis, file, scale);
    let (cp, cr) = pose(world, chassis).expect("a chassis");
    let inv = cr.inverse();
    let built = body.nodes.iter().map(|nd| inv * (nd.x - cp)).collect();
    let carry = Some(crate::meshcar::Carry::new(&body, world, chassis));
    Cage {
        body,
        chassis,
        built,
        skins: Vec::new(),
        carry,
    }
}

/// The sedan for the mesh: today's file with its drawn panels taken off.
pub(super) fn stripped(f: VehicleFile) -> VehicleFile {
    crate::meshcar::stripped(f)
}

/// How far in its front went at each of `ACROSS` (m): the most any point of its front half within
/// 12 cm across went back against the chassis, built against now (a crumple pushes some points in
/// and some out; the deepest is the dent).
pub(super) fn front_depth(built: &[Vec3], now: &[Vec3]) -> Vec<(f32, f32)> {
    ACROSS
        .iter()
        .map(|&x| {
            let most = now
                .iter()
                .zip(built)
                .filter(|(_, b)| (b.x - x).abs() < 0.12 && b.y < 0.35 && b.z > 1.2)
                .map(|(p, b)| b.z - p.z)
                .fold(0.0f32, f32::max);
            (x, most)
        })
        .collect()
}
