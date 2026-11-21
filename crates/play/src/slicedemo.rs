//! For pictures (the sword's plane), `PLAY_SLICE_DEMO=scene[,secs]`: `secs` s (20 unless given)
//! after the first player is in, the sun up so it reads, on the race track's main straight (flat,
//! open): a player ("swordsman") with the sword lit and a city zombie a metre in front of them,
//! facing them, held on its standing controller until it is cut; from `FIRST` s the
//! swordsman swings one unhurried stroke through it (`STROKE`), aimed at the scene's part, then
//! again every `AGAIN` s at a fresh zombie `STEP` m along (the last one's pieces lie on), the
//! strokes taking turns shallow and steep; after each, the piece it cut off is said for
//! `PIECE_SECS` s (`slice demo: piece at`, and the way its cut face looks), for the film to hold
//! on it, and the zombie cut is laid down (its brain taken away, the demo's doing) so it does not
//! crawl into the next stroke.
//!
//! - `forearm`: the stroke through its left forearm, on a slant.
//! - `head`: through its head, on a slant.
//! - `torso`: through its chest and waist, on a slant.
//! - `thigh`: through its right thigh, low, on a slant.
//! - `half`: through its waist, low and level, once, the blade put out as the trunk is cut; then
//!   the swordsman backs off 0.7 s and stands, and the top half crawls at them (`slice demo: half
//!   at`, D-199's addition, the top-half crawl).
//!
//! Each prints `slice demo:` lines with where things are, for the film's camera.

use super::*;

/// How long between strokes (s).
const AGAIN: f32 = 9.0;
/// How far along the swordsman's right each stroke's place is from the last (m): every stroke at
/// a fresh zombie on clear ground, the last one's pieces left lying.
const STEP: f32 = 3.0;
/// How long after a stroke the piece it cut off is said for the film (s).
const PIECE_SECS: f32 = 3.5;
/// How far in front of the swordsman the zombie stands (m).
const AHEAD: f32 = 1.0;
/// How long a stroke takes (s): an unhurried swing, at about half the speed of a quick one, so
/// the film sees the blade go through.
const STROKE: f32 = 0.6;
/// When the first stroke comes (s), the sky lit by then.
const FIRST: f32 = 3.0;
/// How long before a stroke the fresh zombie is set down, to settle (s).
const SETTLE: f32 = 2.5;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct SliceDemo {
    first_in: Option<u64>,
    made: bool,
    from: u64,
    scene: u8,
    /// Where the swordsman stands, the way they face, and who they are; the strokes made.
    at: Vec3,
    way: Vec3,
    who: Option<u32>,
    strokes: u32,
    said: u64,
    /// The look (yaw, pitch) at the stroke's spot.
    look: [f32; 2],
}

/// Each scene's stroke: the part it goes through and where along it (its own Y, a share of
/// its half length: + toward its top, or a left arm's hand), and where the stroke starts and ends
/// about it (yaw, pitch, radians off the look at it: + left and up). Strokes take turns: shallow
/// (mostly across), then steep (mostly down), so the cut is seen to follow the blade. The
/// forearm's and the thigh's come in from outside and stop short of the trunk; the torso's goes
/// on through whatever is in its way.
fn aim(scene: u8, stroke: u32) -> (usize, f32, [f32; 2], [f32; 2]) {
    let steep = stroke % 2 == 1;
    match (scene, steep) {
        // (its left forearm hangs on the swordsman's right)
        (0, false) => (h::FOREARM_L, 0.0, [-0.5, 0.08], [0.1, -0.01]),
        (0, true) => (h::FOREARM_L, 0.0, [-0.25, 0.55], [-0.02, -0.05]),
        (1, false) => (h::HEAD, 0.2, [-0.4, 0.12], [0.4, -0.04]),
        (1, true) => (h::HEAD, 0.2, [-0.3, 0.45], [0.25, -0.2]),
        (2, false) => (h::ABDOMEN, 0.0, [-0.5, 0.15], [0.5, -0.15]),
        // (`half`: low and level through the waist, so the top falls clear of the blade)
        (4, _) => (h::ABDOMEN, -0.3, [-0.5, 0.05], [0.5, -0.05]),
        (2, true) => (h::ABDOMEN, 0.0, [-0.4, 0.45], [0.4, -0.45]),
        // (its right thigh on their left)
        (_, false) => (h::THIGH_R, -0.4, [0.45, 0.08], [-0.08, -0.01]),
        (_, true) => (h::THIGH_R, -0.4, [0.3, 0.45], [-0.06, -0.1]),
    }
}

impl Game {
    pub(crate) fn slice_demo(&mut self) {
        static ASKED: std::sync::OnceLock<Option<(u8, f32)>> = std::sync::OnceLock::new();
        let Some((scene, secs)) = *ASKED.get_or_init(|| {
            let v = std::env::var("PLAY_SLICE_DEMO").ok()?;
            let mut it = v.split(',');
            let scene = match it.next()?.trim() {
                "forearm" => 0,
                "head" => 1,
                "torso" => 2,
                "thigh" => 3,
                "half" => 4,
                _ => return None,
            };
            let secs = it
                .next()
                .and_then(|s| s.trim().parse().ok())
                .unwrap_or(20.0);
            Some((scene, secs))
        }) else {
            return;
        };
        if self.players.is_empty() {
            return;
        }
        let first = *self.slice_demo.first_in.get_or_insert(self.tick);
        if !self.slice_demo.made {
            if ((self.tick - first) as f32) < secs / DT {
                return;
            }
            self.slice_demo.made = true;
            self.slice_demo.scene = scene;
            self.slice_demo.from = self.tick;
            self.slice_demo_set();
            return;
        }
        let d = self.slice_demo;
        let t = (self.tick - d.from) as f32 * DT;
        let Some(k) = d
            .who
            .and_then(|id| self.players.iter().position(|p| p.id == id))
        else {
            return;
        };
        // a stroke from 2 s, and every `AGAIN` s after
        let n = ((t - FIRST) / AGAIN).floor();
        let q = t - FIRST - n * AGAIN;
        if n >= 0.0 && n as u32 >= d.strokes && q > AGAIN - SETTLE && d.scene != 4 {
            // (a fresh zombie `SETTLE` s before the next stroke)
            self.slice_demo.strokes = n as u32 + 1;
            self.slice_demo_zombie();
        }
        let (part, along, from, to) = aim(d.scene, n.max(0.0) as u32);
        // (the look at the spot, taken until the stroke starts)
        if n < 0.0 || q < 0.0 || q > AGAIN - SETTLE || d.look == [0.0; 2] {
            if let (Some(z), Some(c)) = (
                self.zombies.last(),
                self.players[k]
                    .character
                    .and_then(|c| self.world.character(c).ok())
                    .map(|c| Vec3::from(c.position())),
            ) && let Some((p, r)) = pose(&self.world, z.body.parts[part])
            {
                let half = z.body.spec.parts[part].full_span().1;
                let spot = p + r * Vec3::Y * (half * along);
                let to = spot - (c + Vec3::Y * (HEIGHT - 0.18));
                self.slice_demo.look = [(-to.x).atan2(-to.z), to.y.atan2(to.with_y(0.0).length())];
                // (for the film's camera, now and then)
                if self.tick.is_multiple_of(15) {
                    println!(
                        "slice demo: aim spot ({:.2}, {:.2}, {:.2})",
                        spot.x, spot.y, spot.z
                    );
                }
            }
        }
        let [yaw0, pitch0] = self.slice_demo.look;
        let s = (q / STROKE).clamp(0.0, 1.0);
        let s = s * s * (3.0 - 2.0 * s);
        let i = &mut self.players[k].input;
        i.grab = n >= 0.0 && q < STROKE + 0.4;
        i.yaw = yaw0 + from[0] + (to[0] - from[0]) * s;
        i.pitch = pitch0 + from[1] + (to[1] - from[1]) * s;
        // (`half`: one stroke, then the swordsman backs off and stands, looking at it, for
        // the top half to crawl at; its chest said for the camera)
        if d.scene == 4 {
            // (the blade put out the moment the trunk is cut through, so the falling top does
            // not drop through it; then 0.7 s backing off)
            let cut = self.zombies.last().is_some_and(|z| {
                [h::PELVIS, h::ABDOMEN, h::CHEST]
                    .iter()
                    .any(|&p| !z.body.spec.parts[p].trim.is_empty())
            });
            let i = &mut self.players[k].input;
            if cut {
                i.grab = false;
            }
            i.f = if n >= 0.0 && q > STROKE + 0.6 && q < STROKE + 1.3 {
                -1.0
            } else {
                0.0
            };
            if n >= 0.0
                && q > STROKE + 0.3
                && self.tick.is_multiple_of(15)
                && let Some(z) = self.zombies.last()
                && let Some((p, _)) = pose(&self.world, z.body.parts[h::CHEST])
            {
                let me = self.players[k]
                    .character
                    .and_then(|c| self.world.character(c).ok())
                    .map_or(Vec3::ZERO, |c| Vec3::from(c.position()));
                println!(
                    "slice demo: half at ({:.2}, {:.2}, {:.2}), {:.2} m from the swordsman, {}",
                    p.x,
                    p.y,
                    p.z,
                    (p - me).with_y(0.0).length(),
                    if z.brain.is_some() { "alive" } else { "dead" }
                );
            }
            return;
        }
        // (the piece the stroke cut off, for the film's camera to hold on as it lies: where its
        // cut part is and the way its cut face looks)
        if n >= 0.0
            && q > STROKE + 0.3
            && q < STROKE + 0.3 + PIECE_SECS
            && self.tick.is_multiple_of(15)
            && let Some((p, out)) = self.pieces.iter().rev().find_map(|b| {
                // (the torso's: whichever part of the trunk the stroke cut through)
                let parts: &[usize] = if d.scene == 2 {
                    &[h::ABDOMEN, h::CHEST, h::PELVIS]
                } else {
                    std::slice::from_ref(&part)
                };
                let &i = parts
                    .iter()
                    .find(|&&i| !b.spec.parts[i].cut && !b.spec.parts[i].trim.is_empty())?;
                let (p, r) = self.part_pose(b, i)?;
                let t = b.spec.parts[i].trim.last()?;
                Some((p, r * Vec3::new(t[0], t[1], t[2])))
            })
        {
            println!(
                "slice demo: piece at ({:.2}, {:.2}, {:.2}) facing ({:.2}, {:.2}, {:.2})",
                p.x, p.y, p.z, out.x, out.y, out.z
            );
        }
        // (the zombie cut lies down once the film has seen it, so it does not crawl into the
        // next stroke's way: the demo's, not the game's)
        if n >= 0.0
            && (q - STROKE - 0.3 - PIECE_SECS).abs() < DT / 2.0
            && let Some(z) = self.zombies.last_mut()
        {
            z.brain = None;
        }
        if self.tick >= d.said + 30 {
            self.slice_demo.said = self.tick;
            self.slice_demo_say(t);
        }
    }

    /// The scene set: the sun up, the swordsman on the straight with the sword, the zombie.
    fn slice_demo_set(&mut self) {
        self.flip_sun(0);
        let Some(tr) = self.city.track.as_ref() else {
            println!("slice demo: no track");
            return;
        };
        let mid = (tr.line[0] + tr.line[1]) / 2.0;
        let way = tr.forward.with_y(0.0).normalize_or_zero();
        let at = mid.with_y(self.floor_at(mid.x, mid.z, 3.0));
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        let id = self.join(tx);
        self.set_name(id, "swordsman", None);
        let Some(k) = self.players.iter().position(|p| p.id == id) else {
            return;
        };
        self.give_wand(k, Tool::Sword);
        if let Some(cid) = self.players[k].character
            && let Ok(mut ch) = self.world.character_mut(cid)
        {
            let _ = ch.set_position(v3(at.with_y(at.y + 0.05)));
        }
        self.slice_demo.who = Some(id);
        self.slice_demo.at = at;
        self.slice_demo.way = way;
        self.slice_demo_zombie();
        let (part, along, _, _) = aim(self.slice_demo.scene, 0);
        let spot = self
            .zombies
            .last()
            .and_then(|z| {
                let (p, r) = pose(&self.world, z.body.parts[part])?;
                Some(p + r * Vec3::Y * (z.body.spec.parts[part].full_span().1 * along))
            })
            .unwrap_or(at);
        println!(
            "slice demo: {}: swordsman at ({:.2}, {:.2}, {:.2}) facing ({:.3}, {:.3}); zombie at ({:.2}, {:.2}, {:.2}); spot ({:.2}, {:.2}, {:.2})",
            ["forearm", "head", "torso", "thigh", "half"][self.slice_demo.scene as usize],
            at.x,
            at.y,
            at.z,
            way.x,
            way.z,
            at.x + way.x * AHEAD,
            at.y,
            at.z + way.z * AHEAD,
            spot.x,
            spot.y,
            spot.z,
        );
    }

    /// A city zombie `AHEAD` m in front of the swordsman facing them, held standing.
    fn slice_demo_zombie(&mut self) {
        let d = self.slice_demo;
        // (each stroke's place `STEP` m further along the swordsman's right)
        let at =
            d.at + Vec3::new(-d.way.z, 0.0, d.way.x) * STEP * d.strokes.saturating_sub(1) as f32;
        let at = at.with_y(self.floor_at(at.x, at.z, at.y + 3.0));
        if let Some(cid) = d
            .who
            .and_then(|id| self.players.iter().find(|p| p.id == id))
            .and_then(|p| p.character)
            && let Ok(mut ch) = self.world.character_mut(cid)
        {
            let _ = ch.set_position(v3(at.with_y(at.y + 0.05)));
        }
        let feet = at + d.way * AHEAD;
        let kind = self
            .kits
            .iter()
            .position(|k| k.model == "city-zombie")
            .unwrap_or(0);
        let var = Variant {
            size: 1.0,
            ..self.variant_draw(kind, 0)
        };
        let yaw = (-d.way.x).atan2(-d.way.z);
        if let Err(e) = self.spawn_zombie_as(kind, 0, var, false, feet, yaw) {
            println!("slice demo: no zombie: {e}");
            return;
        }
        if let Some(z) = self.zombies.last_mut() {
            z.settle = u32::MAX / 2;
        }
    }

    fn slice_demo_say(&self, t: f32) {
        let Some(z) = self.zombies.last() else {
            return;
        };
        let through: Vec<&str> = z
            .body
            .spec
            .parts
            .iter()
            .enumerate()
            .filter(|(_, p)| !p.trim.is_empty())
            .map(|(i, _)| h::PARTS[i].name)
            .collect();
        println!(
            "slice demo: {t:.1} s: strokes {}, the last zombie cut through at {through:?}, {} pieces",
            self.slice_demo.strokes,
            self.pieces.len()
        );
    }
}
