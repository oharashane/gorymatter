//! The cargo van at work (D-118; the owner: "windowless cargo van"). Its body is
//! `vehicles/van.toml`: a cab with glass in its windscreen and doors, a bulkhead behind the seats,
//! and behind that a cargo box with no glass at all. Here: its doors, as E looks at them (D-115,
//! `usable`). The twin doors at the back open and shut together, the side door on the kerb side
//! by itself; each hangs on a hinge with no latch and is held where it is put by its hinge's motor,
//! as the bus's folding door's leaves are (`bus.rs`): a push harder than the motor still turns it,
//! and a crash past its hinge's rating tears it off. Players walk in by the back over its step
//! bumper or by the side door and ride standing in the box (`riding`); within it, their look never
//! puts them in a seat. And what the van is drawn with that its physics does not have: its tail
//! lamps, the floor's strips beside the wheels' wells, the wells over its back wheels, and the
//! doors' handles.

use super::*;
use oxijolt::{MotorSettings, MotorState};

/// The doors' panels (`vehicles/van.toml`).
pub(crate) const DOORS: [&str; 3] = ["side_door", "back_door_l", "back_door_r"];

/// Which of its doors: the side door, or the back pair together.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum VanDoor {
    Side = 0,
    Back = 1,
}

/// How fast a door's motor swings it (rad/s), open to its hinge's far stop (the side door's 100
/// degrees, the back pair's 170, swung round to stand out either side of its back) or shut to its
/// near one, and
/// the most it turns it with (N·m), with which it then holds it against its stop: shut, a zombie
/// leaning on a door does not open it. As the garage's door is driven (D-110).
const DOOR_SPEED: f32 = 2.0;
const DOOR_TORQUE: f32 = 1500.0;
/// The cargo box, in the van's frame: half across inside its walls, from its floor's top to under
/// its roof, and from its back doors to the bulkhead.
const BOX_X: f32 = 0.93;
const BOX_Y: [f32; 2] = [0.13, 2.01];
const BOX_Z: [f32; 2] = [-2.45, 0.28];
/// Where its cab begins (the bulkhead's z): looked at behind it, its sides and back are its
/// doors' and walls', never a seat's.
pub(crate) const CAB_FROM: f32 = 0.3;
/// A door looked at: its box this much thicker each way (m).
const DOOR_THICK: f32 = 0.03;
/// Each door's handle in its own frame (x across its face, y up, z along it, from its middle), on
/// the face toward whoever looks: near its free edge, at a hand's height.
fn handle_of(id: &str) -> Vec3 {
    match id {
        "side_door" => Vec3::new(0.0, 0.0, -0.5),
        "back_door_l" => Vec3::new(-0.4, 0.0, 0.0),
        _ => Vec3::new(0.4, 0.0, 0.0),
    }
}

impl Game {
    /// Van `slot`'s side door or back pair opened or shut: their hinges' motors swung to their
    /// far stops or their near ones.
    pub(crate) fn van_doors(&mut self, slot: usize, which: VanDoor, open: bool) {
        self.vehs[slot].van_open[which as usize] = open;
        let leaves: &[(&str, f32)] = match which {
            VanDoor::Side => &[("side_door", 1.0)],
            // (the left leaf opens one way about its hinge at the left corner, the right the other)
            VanDoor::Back => &[("back_door_l", -1.0), ("back_door_r", 1.0)],
        };
        for &(id, way) in leaves {
            let Some(p) = self.vehs[slot].built.panels.iter().find(|p| p.id == id) else {
                continue;
            };
            let (Some(vehicle::Mount::Hinge(h)), body) = (p.weld, p.body) else {
                continue;
            };
            if let Ok(mut c) = self.world.constraint_mut(h) {
                let _ = c.set_motor_settings(
                    MotorSettings::default().torque_limits(-DOOR_TORQUE, DOOR_TORQUE),
                );
                let _ = c.set_target_angular_velocity(if open { way } else { -way } * DOOR_SPEED);
                c.set_motor_state(MotorState::Velocity);
            }
            if let Ok(mut b) = self.world.body_mut(body) {
                b.activate();
            }
        }
    }

    /// Van `slot`'s door `id` while it still hangs, a box for E's look (middle, turn, half sizes).
    pub(crate) fn van_door_box(&self, slot: usize, id: &str) -> Option<(Vec3, Quat, Vec3)> {
        let v = &self.vehs[slot];
        let p = v
            .built
            .panels
            .iter()
            .find(|p| p.id == id && p.weld.is_some())?;
        let spec = v.file.panels.iter().find(|q| q.id == id)?;
        let (c, q) = pose(&self.world, p.body)?;
        Some((c, q, Vec3::from(spec.size) / 2.0 + Vec3::splat(DOOR_THICK)))
    }

    /// Whether `eye` is in van `slot`'s cargo box.
    pub(crate) fn in_van_back(&self, slot: usize, eye: Vec3) -> bool {
        pose(&self.world, self.vehs[slot].built.chassis).is_some_and(|(p, r)| {
            let l = r.inverse() * (eye - p);
            l.x.abs() < BOX_X
                && (BOX_Y[0]..BOX_Y[1]).contains(&l.y)
                && (BOX_Z[0]..BOX_Z[1]).contains(&l.z)
        })
    }

    /// E looking at van `slot`'s side door or one of its back pair: shut, it opens; open, it shuts.
    pub(crate) fn van_door(&mut self, k: usize, slot: usize, which: VanDoor) {
        let open = !self.vehs[slot].van_open[which as usize];
        self.van_doors(slot, which, open);
        println!(
            "play: player {} {} a van's {}",
            self.players[k].id,
            if open { "opened" } else { "shut" },
            match which {
                VanDoor::Side => "side door",
                VanDoor::Back => "back doors",
            }
        );
    }

    /// The glow for E on van `slot`'s `which` (the page draws it on the door's own object, so it
    /// swings with it): the nearer leaf's handle, on the face toward `eye`.
    pub(crate) fn van_handle(&self, slot: usize, which: VanDoor, eye: Vec3) -> Value {
        let v = &self.vehs[slot];
        let ids: &[&str] = match which {
            VanDoor::Side => &["side_door"],
            VanDoor::Back => &["back_door_l", "back_door_r"],
        };
        let best = ids
            .iter()
            .filter_map(|&id| {
                let p = v.built.panels.iter().find(|p| p.id == id)?;
                let obj = *v.by_body.get(&p.body)?;
                let (c, q) = pose(&self.world, p.body)?;
                let h = handle_of(id);
                let local = q.inverse() * (eye - c);
                // (its thin way: across the side door, along the back pair)
                let at = if id == "side_door" {
                    h + Vec3::X * 0.04 * local.x.signum()
                } else {
                    h + Vec3::Z * 0.04 * local.z.signum()
                };
                Some(((c + q * at).distance(eye), obj, at))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        best.map_or(
            Value::Null,
            |(_, obj, at)| json!({"k": "part", "obj": obj, "at": [at.x, at.y, at.z]}),
        )
    }

    /// For pictures, `PLAY_VAN_BOARD=z;z;...`: the second player to join and those after start
    /// standing in the lot's van's cargo box, that far along it from its middle (m, + its nose),
    /// the last for the rest; `PLAY_VAN_OPEN=1` opens its back doors first.
    pub(crate) fn van_board(&mut self) -> Option<Vec3> {
        let all = std::env::var("PLAY_VAN_BOARD").ok()?;
        let n = self.players.len().checked_sub(1)?;
        let spots: Vec<f32> = all
            .split(';')
            .filter_map(|v| v.trim().parse().ok())
            .collect();
        let z = *spots.get(n.min(spots.len().checked_sub(1)?))?;
        let slot = self.vehs.iter().position(|v| v.model == "van")?;
        if std::env::var("PLAY_VAN_OPEN").is_ok_and(|v| v == "1") {
            self.van_doors(slot, VanDoor::Back, true);
        }
        let (p, r) = pose(&self.world, self.vehs[slot].built.chassis)?;
        Some(p + r * Vec3::new(0.0, 0.25, z))
    }
}

/// What the van is drawn with that its physics does not have (`dress`): its tail lamps up its back
/// corners, the floor's strips beside its wheels' wells and the wells over its back wheels, inside
/// (the floor's one strip runs between them), and a handle on each door.
pub(crate) fn dress(model: &str, part: &str, centre: Vec3, veh: usize) -> Option<Vec<Vis>> {
    if model != "van" {
        return None;
    }
    let boxed = |at: [f32; 3], size: [f32; 3], colour: Value| Vis {
        kind: "box",
        dims: [size[0] / 2.0, size[1] / 2.0, size[2] / 2.0],
        at: Vec3::from(at) - centre,
        rot: Quat::IDENTITY,
        colour,
    };
    let lamp = |kind: &str| json!({"lamp": kind, "veh": veh});
    let dark = json!({"p": 5});
    Some(match part {
        "wall_l" | "wall_r" => {
            let x = if part == "wall_l" { 0.97 } else { -0.97 };
            vec![
                boxed([x, 0.42, -2.463], [0.07, 0.36, 0.02], lamp("tail")),
                boxed([x, 1.85, -2.463], [0.07, 0.12, 0.02], lamp("tail")),
            ]
        }
        "floor" => {
            let mut v = Vec::new();
            for s in [1.0f32, -1.0] {
                // (between the floor's edge and the wall: ahead of the back wheels' wells and
                // behind them; the wells over the back wheels)
                v.push(boxed(
                    [s * 0.805, 0.1, -0.435],
                    [0.25, 0.06, 1.43],
                    dark.clone(),
                ));
                v.push(boxed(
                    [s * 0.805, 0.1, -2.2],
                    [0.25, 0.06, 0.5],
                    dark.clone(),
                ));
                v.push(boxed(
                    [s * 0.805, 0.25, -1.55],
                    [0.25, 0.36, 0.8],
                    dark.clone(),
                ));
            }
            v
        }
        "side_door" => vec![boxed(
            [-0.995, 1.0, -0.84],
            [0.02, 0.05, 0.16],
            json!({"p": 6}),
        )],
        "back_door_l" | "back_door_r" => {
            let x = if part == "back_door_l" { 0.075 } else { -0.075 };
            vec![boxed([x, 1.0, -2.505], [0.03, 0.18, 0.02], json!({"p": 6}))]
        }
        _ => return None,
    })
}
