//! Riding shotgun (D-82). E looking at the passenger side of a car someone else drives (D-115)
//! seats you in its other front seat: a Jolt car's as its driver's is, a body welded into the seat (so a
//! crash that tears the weld throws you as it throws a driver); a beam car's on the point of
//! its right seat, as its driver's is posed on its left. Seated, you ride with it, look where
//! you like, and use what you carry: the guns, the gravity wand, the sword. Your tools reach out
//! of the car you ride in and never meet it (its chassis, panels, glass and seats, and whoever
//! sits in them): the gun out of the window. E looking toward your door and you are out on your
//! side (D-115; looking elsewhere E does nothing). The driver
//! getting out leaves you seated; the car blowing up kills you as it kills its driver (a car's
//! death, D-72). The motorbike carries nobody behind its rider: it stays up by its rider's
//! steering alone (D-14), and a second body behind him is a balance nobody has measured.

use super::*;

/// Which vehicle: a Jolt car's slot, or a beam car's.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Car {
    Jolt(usize),
    Beam(usize),
}

/// Out on the passenger's side: this far from the car's middle (a Jolt car's driver gets out on
/// the other side at 1.6, a beam car's at 1.5).
const OUT_SIDE: f32 = 1.6;

/// A passenger: who, in which car, the object the camera rides (the seat body's, or the posed
/// seat's), and a Jolt car's seat body and its weld.
pub(crate) struct Rider {
    pub id: u32,
    pub car: Car,
    /// Which of the car's passenger seats (`passenger_seats`): 0 but in the tuk tuk's bench's
    /// other half (D-109).
    pub n: usize,
    pub obj: usize,
    pub seat: Option<Seat>,
}

/// Where your eyes are on the seat you ride in, per model: the page's `EYE` (the driver's; the
/// seats are alike), held equal to it by a test.
pub(crate) fn eye_on_seat(model: &str) -> Vec3 {
    match model {
        // (the 18-wheeler's tractor and the bus sit their drivers as the dually does, D-112,
        // D-111)
        "dually" | "semi" | "bus" => Vec3::new(0.0, 0.522, 0.081),
        "jeep" | "jeep2" => Vec3::new(0.0, 0.62, 0.06),
        "jeep3" | "jeep4" => Vec3::new(0.0, 0.45, 0.06),
        "cyber" | "cybercop" => Vec3::new(0.0, 0.408, 0.012),
        // (D-148: the cybercab's riders sit as the sedan's)
        // (carscale, the owner, 2026-11-27: "car size let's try them out": the closed cars' drivers
        // lean back 0.45 rad with straight knees, `sit`; their eyes 0.055 m over and 0.091 m ahead
        // of the head's middle as the saloon-seated roadster's are, which leaves them 0.159 m behind
        // the seat and 0.632 m over it less the drop)
        "sedan" | "police" | "wagon" => Vec3::new(0.0, 0.419, -0.159),
        "cab" => Vec3::new(0.0, 0.452, -0.159),
        "muscle" => Vec3::new(0.0, 0.427, -0.159),
        // (D-141: the lowrider's driver low under its long roof, as the muscle car's)
        "lowrider" => Vec3::new(0.0, 0.24, -0.04),
        "trackcar" => Vec3::new(0.0, 0.3, -0.04),
        // (D-109: the hatch's roof 5 cm lower than the sedan's, the mini's 3 cm higher; the tuk
        // tuk's driver upright under its canopy)
        "hatch" => Vec3::new(0.0, 0.419, -0.159),
        "mini" => Vec3::new(0.0, 0.425, -0.159),
        // (D-117: the saloon's roof 3 cm lower than the sedan's; the rally car's as the hatch's)
        "saloon" => Vec3::new(0.0, 0.422, -0.159),
        // (D-145: the roadster's seats and roof are the saloon's)
        "roadster" | "roadcop" => Vec3::new(0.0, 0.286, -0.035),
        "rally" => Vec3::new(0.0, 0.28, -0.035),
        "tuktuk" => Vec3::new(0.0, 0.58, 0.06),
        // (D-118: the pickup's bench a little reclined under its low roof; the van's driver
        // upright as the dually's)
        "pickup" => Vec3::new(0.0, 0.43, 0.02),
        "van" => Vec3::new(0.0, 0.522, 0.081),
        // (D-155: the stretch limo's driver upright high in its cab, as the pickup's)
        "limo" => Vec3::new(0.0, 0.43, 0.02),
        // (D-132: the monster truck's driver upright high in its cab)
        "monster" => Vec3::new(0.0, 0.43, 0.06),
        // (D-133: the dump truck's driver upright on its bench, as the dually's)
        "dump" => Vec3::new(0.0, 0.522, 0.081),
        // (D-143: the trash truck's cab is the dump truck's)
        "trash" | "loader" | "tow" => Vec3::new(0.0, 0.522, 0.081),
        // (D-134: the helicopter's pilot upright in a low seat under the bubble)
        "heli" => Vec3::new(0.0, 0.43, 0.06),
        // (D-205: the attack helicopter's pilot upright in the back seat under its canopy)
        "gunship" => Vec3::new(0.0, 0.43, 0.06),
        // (D-142: the machines' drivers upright on their seats, as the dump truck's)
        "dozer" | "roller" => Vec3::new(0.0, 0.522, 0.081),
        _ => Vec3::new(0.0, 0.38, 0.06),
    }
}

/// How a body sits in a car's seat (the owner: "let's fix the head sticking out of the
/// sedan"): how far the hips sit below where D-27 put them (it left them floating 0.21 m over
/// the cushion), how far the body leans back (rad), how far forward of the seat body's middle the
/// hips are (m), and how far the knees bend (rad, D-27's -1.5 hangs the shins straight down; a
/// low car's stretch forward under its dash).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sit {
    pub drop: f32,
    pub recline: f32,
    pub ahead: f32,
    pub knee: f32,
}

/// Each closed car's sitting: its head under its roof (`heads_sit_under_the_roofs`). The open
/// cars keep D-27's.
pub(crate) fn sit(model: &str) -> Sit {
    // (carscale, a measure for the owner's review, never on by default: `PLAY_SIT`,
    // `model=drop/recline/knee` pairs comma separated, the sitting tried in a scaled car)
    if let Ok(spec) = std::env::var("PLAY_SIT")
        && let Some(s) = spec.split(',').find_map(|kv| {
            let (k, v) = kv.split_once('=')?;
            (k.trim() == model).then_some(())?;
            let n: Vec<f32> = v.split('/').filter_map(|x| x.trim().parse().ok()).collect();
            (n.len() == 3).then(|| Sit {
                drop: n[0],
                recline: n[1],
                knee: n[2],
                ..sit_as_filed(model)
            })
        })
    {
        return s;
    }
    sit_as_filed(model)
}

fn sit_as_filed(model: &str) -> Sit {
    let d27 = Sit {
        drop: 0.0,
        recline: 0.0,
        ahead: 0.05,
        knee: -1.5,
    };
    // (leant back 0.45 rad with straight knees, sat `drop` down: feet over the floor's underside,
    // heads under the roof)
    let reclined = |drop: f32| Sit {
        drop,
        recline: 0.45,
        ahead: 0.14,
        knee: 0.0,
    };
    match model {
        // (D-148: the cybercab's riders sit as the sedan's)
        // (made 1.10 times their size, their drivers lean back 0.45 rad with straight knees: feet
        // over the floor's underside and heads under the roof; the owner, 2026-11-26: "the 1.10
        // sedan is fine, the 1.25 is too big")
        "sedan" | "police" | "wagon" => reclined(0.213),
        // (the rest of the closed cars made their own size at the same reclined pose, the cab at
        // its own; the owner, 2026-11-27, of the reclined sheet: "car size let's try them out")
        "cab" => reclined(0.18),
        "hatch" => reclined(0.213),
        "mini" => reclined(0.207),
        "saloon" => reclined(0.210),
        "muscle" => reclined(0.205),
        // (D-117: low in the saloon, as in the hatch; upright in the rally car's bucket)
        "roadster" | "roadcop" => Sit {
            drop: 0.38,
            recline: 0.31,
            ahead: 0.14,
            knee: -0.2,
        },
        "rally" => Sit {
            drop: 0.39,
            recline: 0.26,
            ahead: 0.14,
            knee: -0.2,
        },
        // (upright on a seat over the floor, the feet forward to it, D-109)
        "tuktuk" => Sit {
            drop: 0.08,
            recline: 0.0,
            ahead: 0.05,
            knee: -1.3,
        },
        // (D-118: the pickup's bench, upright but for a little lean back; the van's as the
        // dually's)
        "pickup" | "limo" => Sit {
            drop: 0.26,
            recline: 0.18,
            ahead: 0.10,
            knee: -0.25,
        },
        "dually" | "semi" | "bus" | "van" | "monster" => Sit {
            drop: 0.18,
            recline: 0.10,
            ahead: 0.08,
            knee: -0.5,
        },
        // (D-134: the helicopter's seats, as the dump truck's bench)
        "dump" | "heli" | "gunship" | "trash" | "loader" | "tow" | "dozer" | "roller" => Sit {
            drop: 0.18,
            recline: 0.10,
            ahead: 0.08,
            knee: -0.5,
        },
        "cyber" | "cybercop" => Sit {
            drop: 0.28,
            recline: 0.20,
            ahead: 0.10,
            knee: -0.4,
        },
        // (the muscle car's roof lower than the sedan's; the track car's seat low in its frame,
        // the legs out under the scuttle, D-110)
        "lowrider" => Sit {
            drop: 0.4,
            recline: 0.35,
            ahead: 0.14,
            knee: -0.2,
        },
        "trackcar" => Sit {
            drop: 0.32,
            recline: 0.35,
            ahead: 0.12,
            knee: -0.2,
        },
        _ => d27,
    }
}

/// D-27's seated pose (`seated`) for a sitting `s`: the thighs level whatever the lean, the
/// knees as `s` bends them.
pub(crate) fn seated_as(stand: &[f32], s: Sit) -> Vec<f32> {
    use lab::motion::{slot, unspan};
    let mut pose = seated(stand);
    let mut set = |part: usize, axis: usize, radians: f32| {
        let (at, kind) = slot(part);
        let bounds = match kind {
            h::JointKind::Hinge { min, max, .. } => (min, max),
            h::JointKind::Free { bounds } => bounds[axis],
        };
        pose[at + axis] = unspan(radians, bounds);
    };
    for (thigh, shin) in [(h::THIGH_L, h::SHIN_L), (h::THIGH_R, h::SHIN_R)] {
        set(thigh, 0, -1.45 + s.recline);
        set(shin, 0, s.knee);
    }
    pose
}

/// A body seated on a seat body (or a posed seat) at `seat` in a `model`: its parts' poses.
pub(crate) fn seated_body(
    kit_spec: &h::Spec,
    stand: &[f32],
    seat: (Vec3, Quat),
    model: &str,
) -> Vec<(Vec3, Quat)> {
    seated_looking(kit_spec, stand, seat, model, (0.0, 0.0))
}

/// `seated_body` with the head turned to `look` (yaw left and pitch up against the car's nose,
/// rad; D-192).
pub(crate) fn seated_looking(
    kit_spec: &h::Spec,
    stand: &[f32],
    seat: (Vec3, Quat),
    model: &str,
    look: (f32, f32),
) -> Vec<(Vec3, Quat)> {
    seated_up(kit_spec, stand, seat, model, look, 0.0)
}

/// How far on along the seat one leant back (`sit`'s 0.45 rad) slides to punch, sat up (m): the
/// windscreen comes within `hands::PUNCH_REACH` of the eyes (carscale, the coordinator for the
/// owner: the seated driver moves to punch the windscreen). Measured (`sit_up_probe`, the line from
/// the eyes to the windscreen's middle): slid 0.3 m the sedan's is 0.935 m off, the hatch's 0.986,
/// the muscle car's 0.980, the mini's 0.938, the cab's 0.828 (the saloon's 1.076, still out of
/// reach), the head under the roof and the body over the floor pan as leant back; turned up from
/// the lean instead, any turn put the head through the roof (0.1 rad: 2 to 3 cm in every one).
pub(crate) const SIT_UP_SLIDE: f32 = 0.3;

/// Whether a `model`'s seat sits you leant back (and so slides you on to punch).
fn leant_back(model: &str) -> bool {
    sit(model).recline >= 0.45 - 1e-4
}

/// Your eyes on the seat (`eye_on_seat`) sat up `up` of the way (0 to 1, `hands::Bare::up`).
pub(crate) fn eye_up(model: &str, up: f32) -> Vec3 {
    eye_on_seat(model) + slid(model, up)
}

/// How far on a seated body is slid, sat up `up` of the way.
fn slid(model: &str, up: f32) -> Vec3 {
    if leant_back(model) {
        Vec3::Z * (SIT_UP_SLIDE * up.clamp(0.0, 1.0))
    } else {
        Vec3::ZERO
    }
}

/// `seated_looking`, sat up `up` of the way to punch (slid on along the seat, `SIT_UP_SLIDE`).
pub(crate) fn seated_up(
    kit_spec: &h::Spec,
    stand: &[f32],
    seat: (Vec3, Quat),
    model: &str,
    look: (f32, f32),
    up: f32,
) -> Vec<(Vec3, Quat)> {
    let (c, r) = seat;
    let s = sit(model);
    let hips = c + r * (Vec3::new(0.0, 0.12 - DRIVER_HALF[1] - s.drop, s.ahead) + slid(model, up));
    let facing = r * Quat::from_rotation_x(-s.recline);
    let mut posed = puppet_pose(kit_spec, hips, facing, &seated_as(stand, s), false);
    if look != (0.0, 0.0) {
        crate::astride::look_head(&mut posed, r, look.0, look.1);
    }
    posed
}

/// A body seated in a `model`'s seat, in the seat body's frame: its root, its turn and its joints, as
/// `seated_looking` poses it looking ahead (D-193's getting in ends here).
pub(crate) fn seated_key(stand: &[f32], model: &str) -> (Vec3, Quat, Vec<f32>) {
    let s = sit(model);
    (
        Vec3::new(0.0, 0.12 - DRIVER_HALF[1] - s.drop, s.ahead),
        Quat::from_rotation_x(-s.recline),
        seated_as(stand, s),
    )
}

/// What a ray of the tools of someone in a car meets: everything but `own`, the car's bodies
/// (`Game::own_bodies`; none on foot).
pub(crate) fn tool_filter(own: &[BodyId]) -> QueryFilter<'_> {
    if own.is_empty() {
        QueryFilter::new()
    } else {
        QueryFilter::new().exclude_bodies(own)
    }
}

/// The nearest beam car a ray from `from` along `d` meets, but the one numbered `but`: which,
/// how far along (m), and where (`beamtools::nearest_beam`, less the car you ride in).
pub(crate) fn nearest_beam_but(
    beams: &[beamcar::BeamCar],
    but: Option<usize>,
    from: Vec3,
    d: Vec3,
) -> Option<(usize, f32, Vec3)> {
    let len = d.length();
    beams
        .iter()
        .enumerate()
        .filter(|(c, _)| Some(*c) != but)
        .filter_map(|(c, car)| car.body.ray(from, d).map(|(s, at)| (c, s * len, at)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

impl Game {
    /// The car player `k` rides in as a passenger.
    pub(crate) fn riding(&self, k: usize) -> Option<Car> {
        match self.players.get(k)?.mode {
            Mode::Ride { car } => Some(car),
            _ => None,
        }
    }

    /// The car player `k` is in, driving or riding.
    pub(crate) fn aboard(&self, k: usize) -> Option<Car> {
        match self.players.get(k)?.mode {
            Mode::Drive { veh } => Some(Car::Jolt(veh)),
            Mode::Beam { car } => Some(Car::Beam(car)),
            Mode::Ride { car } => Some(car),
            _ => None,
        }
    }

    /// Whether players `a` and `b` are in the same car (driving or riding).
    pub(crate) fn same_car(&self, a: usize, b: usize) -> bool {
        self.aboard(a).is_some_and(|c| self.aboard(b) == Some(c))
    }

    /// The vehicle's number as the page knows it (the snapshot's and the `vehicles` list's).
    pub(crate) fn car_index(&self, car: Car) -> usize {
        match car {
            Car::Jolt(slot) => slot,
            Car::Beam(c) => self.vehs.len() + c,
        }
    }

    pub(crate) fn car_model(&self, car: Car) -> &'static str {
        match car {
            Car::Jolt(slot) => self.vehs[slot].model,
            Car::Beam(c) => self.beams[c].model,
        }
    }

    /// Where a car is: its chassis's or its frame's pose.
    pub(crate) fn car_pose(&self, car: Car) -> Option<(Vec3, Quat)> {
        match car {
            Car::Jolt(slot) => pose(&self.world, self.vehs.get(slot)?.built.chassis),
            Car::Beam(c) => self.beams.get(c).map(|b| b.body.frame()),
        }
    }

    fn car_driven(&self, car: Car) -> bool {
        match car {
            Car::Jolt(slot) => self.vehs[slot].driver.is_some(),
            Car::Beam(c) => self.beams[c].driver.is_some(),
        }
    }

    /// Where a passenger's seat body stands in car `car` now (its middle, turned as the car):
    /// over a Jolt car's `seat_r` as the driver's stands over `seat_l`, or on a beam car's right
    /// seat's point as its driver's on its left. None for a car with no other seat.
    pub(crate) fn passenger_seat(&self, car: Car) -> Option<(Vec3, Quat)> {
        self.passenger_seat_n(car, 0)
    }

    /// The panels of a Jolt car's passenger seats: `seat_r`, then any `seat_r2`, `seat_r3`...
    /// (D-109: the tuk tuk's bench seats two), in the file's order.
    pub(crate) fn passenger_panels(file: &VehicleFile) -> Vec<&vehicle::Panel> {
        file.panels
            .iter()
            .filter(|p| {
                p.id.strip_prefix("seat_r")
                    .is_some_and(|n| n.is_empty() || n.parse::<u32>().is_ok())
            })
            .collect()
    }

    /// How many passenger seats car `car` has (a beam car one).
    pub(crate) fn passenger_seats(&self, car: Car) -> usize {
        match car {
            Car::Jolt(slot) => self
                .vehs
                .get(slot)
                .map_or(0, |v| Self::passenger_panels(&v.file).len()),
            Car::Beam(_) => 1,
        }
    }

    /// Where its passenger seat `n` stands now, as `passenger_seat`.
    pub(crate) fn passenger_seat_n(&self, car: Car, n: usize) -> Option<(Vec3, Quat)> {
        match car {
            Car::Jolt(slot) => {
                let v = self.vehs.get(slot)?;
                let p = *Self::passenger_panels(&v.file).get(n)?;
                let (cp, cr) = pose(&self.world, v.built.chassis)?;
                let at = Vec3::from(p.at) + Vec3::Y * (p.size[1] / 2.0 + DRIVER_HALF[1]);
                Some((cp + cr * at, cr))
            }
            Car::Beam(c) => {
                if n > 0 {
                    return None;
                }
                let b = &self.beams.get(c)?.body;
                let (_, r) = b.frame();
                let at = b.at("seatr");
                at.is_finite().then(|| (at + r * beamcar::ANCHOR, r))
            }
        }
    }

    /// Which side of their car passenger `k` sits on, its left 1, its right -1 (the tuk tuk's
    /// bench's left half on its left, D-109; a beam car's seat on its right): where their door is.
    pub(crate) fn rider_side(&self, k: usize) -> Option<f32> {
        let car = self.riding(k)?;
        let id = self.players[k].id;
        let n = self.riders.iter().find(|r| r.id == id).map_or(0, |r| r.n);
        Some(match car {
            Car::Jolt(slot) => Self::passenger_panels(&self.vehs[slot].file)
                .get(n)
                .map_or(-1.0, |p| if p.at[0] > 0.0 { 1.0 } else { -1.0 }),
            Car::Beam(_) => -1.0,
        })
    }

    /// Player `k` into passenger seat `n` of `car`.
    pub(crate) fn ride_shotgun_in(
        &mut self,
        k: usize,
        car: Car,
        n: usize,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let (at, rot) = self.passenger_seat_n(car, n).ok_or("no passenger seat")?;
        let at = at - rot * Vec3::Y * seat_drop();
        let id = self.players[k].id;
        let hidden = |p: u8| Vis {
            kind: "box",
            dims: DRIVER_HALF,
            at: Vec3::ZERO,
            rot: Quat::IDENTITY,
            // (not drawn: the camera rides it, your body sits on it)
            colour: json!({"p": p, "hidden": true}),
        };
        let rider = match car {
            Car::Jolt(slot) => {
                let chassis = self.vehs[slot].built.chassis;
                let collision = self.seated_group(slot)?;
                let body = self.world.create_body(
                    &Shape::new_box(Vec3::from(DRIVER_HALF).into())?,
                    &BodySettings::new_dynamic()
                        .position(v3(at))
                        .rotation(rot.into())
                        .mass(DRIVER_MASS)
                        .friction(0.6)
                        .allow_sleeping(false)
                        .collision_group(collision),
                )?;
                let weld = self.world.create_constraint(
                    chassis,
                    body,
                    &FixedConstraintSettings::new(
                        v3(at),
                        (rot * Vec3::X).into(),
                        (rot * Vec3::Y).into(),
                    ),
                )?;
                let obj = self.add_obj(Some(body), None, vec![hidden(11 + (id % 6) as u8)]);
                self.objs[obj].mat = "flesh";
                Rider {
                    id,
                    car,
                    n,
                    obj,
                    seat: Some(Seat {
                        body,
                        obj,
                        weld,
                        recent: VecDeque::new(),
                        age: 0,
                    }),
                }
            }
            Car::Beam(_) => {
                let obj = self.add_obj(None, None, vec![hidden(11)]);
                self.objs[obj].fixed = Some((at, rot));
                Rider {
                    id,
                    car,
                    n,
                    obj,
                    seat: None,
                }
            }
        };
        if let Some(c) = self.players[k].character.take() {
            let _ = self.world.remove_character(c);
        }
        let p = &mut self.players[k];
        // (what the hands or the wand held is let go as you sit; what you carry comes with you)
        p.held = None;
        p.grip = None;
        p.line = None;
        p.lean = 0.0;
        p.eye = Some(rider.obj);
        p.mode = Mode::Ride { car };
        println!(
            "play: player {id} rides shotgun in the {} ({} in)",
            self.car_model(car),
            self.riders.len() + 1
        );
        self.riders.push(rider);
        Ok(())
    }

    /// The seat's object and body out of the world, its weld first.
    fn drop_seat(&mut self, r: usize) {
        let rider = self.riders.remove(r);
        if let Some(seat) = rider.seat {
            let _ = self.world.remove_constraint(seat.weld);
        }
        self.remove_obj(rider.obj);
    }

    /// Player `k` out of the passenger seat, on their feet on its side (the car's right).
    pub(crate) fn leave_shotgun(&mut self, k: usize) {
        self.leave_shotgun_at(k, None);
    }

    /// Player `k` out of the passenger seat, on their feet at `feet` (where a path out stood them,
    /// D-193), or on its side.
    pub(crate) fn leave_shotgun_at(&mut self, k: usize, feet: Option<Vec3>) {
        let Some(car) = self.riding(k) else {
            return;
        };
        let id = self.players[k].id;
        // (beside the car, on the other side when zombies are at your window, D-101; where
        // the seat is if the car is gone)
        // (the tuk tuk's bench's left half out on its left, D-109)
        let side = self.rider_side(k).unwrap_or(-1.0);
        let out = match car {
            // (clear of its path while it moves, D-170)
            Car::Jolt(slot) => self.exit_side(slot, side * self.exit_out(slot, OUT_SIDE)),
            Car::Beam(_) => -OUT_SIDE,
        };
        let beside = feet.unwrap_or_else(|| {
            self.car_pose(car)
                .map(|(p, r)| p + r * Vec3::new(out, 0.0, 0.0))
                .or(self.rider_seat(k).map(|s| s.0))
                .map(|b| b.with_y(self.floor_at(b.x, b.z, b.y + 1.5) + 0.2))
                .unwrap_or(Vec3::from(self.city.spawn))
        });
        if let Some(r) = self.riders.iter().position(|r| r.id == id) {
            self.drop_seat(r);
        }
        self.players[k].character = self.make_character(beside);
        self.players[k].vel = Vec3::ZERO;
        self.players[k].ride_vel = Vec3::ZERO;
        self.players[k].aboard = None;
        self.players[k].floor = None;
        self.players[k].mode = Mode::Walk;
        self.players[k].eye = None;
        self.hold_hop(k);
    }

    /// Everyone riding in `car` out (it is about to go: made new, taken away).
    pub(crate) fn riders_out(&mut self, car: Car) {
        for k in 0..self.players.len() {
            if self.riding(k) == Some(car) {
                self.leave_shotgun(k);
            }
        }
    }

    /// Everyone riding in `car` dies with it (it blew up: a car's death, D-72), as its driver.
    pub(crate) fn riders_die(&mut self, car: Car) {
        for k in 0..self.players.len() {
            if self.riding(k) == Some(car) {
                // (out on your side, then dead there, as a driver beside the car, D-77)
                self.kill_aboard(k, crate::stats::Cause::Car);
            }
        }
    }

    /// A passenger's tick: their tools, from the seat (no leaning out: that is down the sights
    /// on foot), and no wand's line to swing on from a car.
    pub(crate) fn ride(&mut self, k: usize) {
        let id = self.players[k].id;
        if !self.riders.iter().any(|r| r.id == id) {
            // (no seat: on your feet where the car is, or at the start)
            let at = self
                .riding(k)
                .and_then(|car| self.car_pose(car))
                .map_or(Vec3::from(self.city.spawn), |p| p.0);
            let feet = at.with_y(self.floor_at(at.x, at.z, at.y + 1.0) + 0.2);
            self.players[k].character = self.make_character(feet);
            self.players[k].mode = Mode::Walk;
            self.players[k].eye = None;
            self.hold_hop(k);
            return;
        }
        self.players[k].input.lean = 0.0;
        // (in a turret's seat the left button is the turret's, not your hands', D-163)
        if !self.in_turret(k) {
            self.hands(k);
        }
        self.players[k].line = None;
    }

    /// Where a passenger's seat is, for their body's pose and their eyes.
    pub(crate) fn rider_seat(&self, k: usize) -> Option<(Vec3, Quat)> {
        let id = self.players.get(k)?.id;
        let r = self.riders.iter().find(|r| r.id == id)?;
        match &r.seat {
            Some(s) => pose(&self.world, s.body),
            None => self.objs.get(r.obj).and_then(|o| o.fixed),
        }
    }

    /// Where player `k`'s tools act from: on foot, over your feet; riding, your eyes on the seat.
    pub(crate) fn hand_eye(&self, k: usize) -> Option<Vec3> {
        // (stuck at the wheel, your eyes on the seat, D-196)
        if let Some(eye) = self.pry_eye(k) {
            return Some(eye);
        }
        if let Some(car) = self.riding(k) {
            let (c, r) = self.rider_seat(k)?;
            return Some(c + r * eye_up(self.car_model(car), self.players[k].bare.up));
        }
        let c = self.world.character(self.players[k].character?).ok()?;
        Some(Vec3::from(c.position()) + Vec3::Y * (HEIGHT - 0.18))
    }

    /// The bodies of the Jolt car player `k` rides in: its chassis, the panels still on it, and
    /// the seats in it (the driver's and the passengers'). None on foot or in a beam car.
    pub(crate) fn own_bodies(&self, k: usize) -> Vec<BodyId> {
        // (stuck in it, its glass, doors and roof are yours to pry at, D-196)
        if let Some(own) = self.pry_own(k) {
            return own;
        }
        let Some(Car::Jolt(slot)) = self.riding(k) else {
            return Vec::new();
        };
        let v = &self.vehs[slot];
        let mut out = vec![v.built.chassis];
        out.extend(
            v.built
                .panels
                .iter()
                .filter(|p| p.weld.is_some())
                .map(|p| p.body),
        );
        out.extend(v.seat.as_ref().map(|s| s.body));
        out.extend(
            self.riders
                .iter()
                .filter(|r| r.car == Car::Jolt(slot))
                .filter_map(|r| r.seat.as_ref().map(|s| s.body)),
        );
        out
    }

    /// A ray of player `k`'s tools: from a passenger's seat it passes out of the car they ride
    /// in and meets nothing of it.
    pub(crate) fn tool_ray(&self, k: usize, ray: &oxijolt::RayCast) -> Option<oxijolt::RayCastHit> {
        let own = self.own_bodies(k);
        self.world.cast_ray(ray, &tool_filter(&own)).ok().flatten()
    }

    /// The beam car player `k` rides in, which their wand and blade pass through.
    pub(crate) fn own_beam(&self, k: usize) -> Option<usize> {
        match self.riding(k) {
            Some(Car::Beam(c)) => Some(c),
            _ => None,
        }
    }

    /// The nearest beam car a ray of player `k`'s tools meets (not the one they ride in).
    pub(crate) fn beam_in_line(&self, k: usize, from: Vec3, d: Vec3) -> Option<(usize, f32, Vec3)> {
        match self.own_beam(k) {
            None => beamtools::nearest_beam(&self.beams, from, d),
            own => nearest_beam_but(&self.beams, own, from, d),
        }
    }

    /// For the snapshot: the speed (km/h), the engine (rpm), the gear and the wheel's turn of
    /// the car a passenger rides in, as its driver's record has them (its engine at rest with
    /// nobody at the wheel: a Jolt car's revs are its driver's).
    pub(crate) fn car_dials(&self, car: Car) -> (f32, f32, i32, f32) {
        match car {
            Car::Jolt(slot) => {
                let v = &self.vehs[slot];
                let kmh = self
                    .world
                    .body(v.built.chassis)
                    .map(|b| Vec3::from(b.linear_velocity()).length() * 3.6)
                    .unwrap_or(0.0);
                let steer = match &v.built.rider {
                    Some(r) => r.bars(),
                    None => v.steer,
                };
                // (the engine's, running with nobody at the wheel too; nothing when off, D-96)
                (kmh, v.revs, v.gear, steer)
            }
            Car::Beam(c) => self.beam_dials(c),
        }
    }

    /// For the snapshot: an electric motor's charge (D-74's byte), else 255.
    pub(crate) fn car_battery(&self, car: Car) -> u8 {
        match car {
            Car::Jolt(slot) if self.vehs[slot].file.engine.electric => {
                self.vehs[slot].battery.byte()
            }
            _ => 255,
        }
    }

    /// The heat of car `car`'s engine for its dash (D-188's fourth addition, `overheat::byte`): a
    /// petrol engine's, an electric motor's (fire3), each its share of the way to failing.
    pub(crate) fn car_heat(&self, car: Car) -> u8 {
        let share = match car {
            Car::Jolt(slot) => {
                let v = &self.vehs[slot];
                if v.file.engine.electric {
                    crate::overheat::share_of(v.battery.motor, crate::battery::MOTOR_FAILS)
                } else {
                    v.heat.share()
                }
            }
            Car::Beam(c) => self.beams[c].heat.share(),
        };
        crate::overheat::byte(share)
    }

    /// Each tick after the world's step: a beam car's passenger seat posed on its seat's point;
    /// a Jolt car's passenger thrown when the seat's weld carries more than a driver's holds
    /// (`SEAT_BREAKS`, `SEAT_TWIST`, as `check_seat`); anyone whose car is gone, out.
    pub(crate) fn tend_riders(&mut self) {
        let mut r = 0;
        while r < self.riders.len() {
            let car = self.riders[r].car;
            let gone = match car {
                Car::Jolt(slot) => slot >= self.vehs.len(),
                Car::Beam(c) => c >= self.beams.len(),
            };
            let k = self
                .players
                .iter()
                .position(|p| p.id == self.riders[r].id)
                .filter(|&k| self.riding(k) == Some(car));
            let Some(k) = k else {
                // (nobody riding it any more: the seat goes)
                self.drop_seat(r);
                continue;
            };
            if gone {
                self.leave_shotgun(k);
                continue;
            }
            if let Car::Beam(_) = car {
                if let Some(pose) = self.passenger_seat(car) {
                    let obj = self.riders[r].obj;
                    self.objs[obj].fixed = Some(pose);
                }
                r += 1;
                continue;
            }
            let up = self.car_pose(car).map_or(Vec3::Y, |p| p.1 * Vec3::Y);
            let Some(seat) = self.riders[r].seat.as_mut() else {
                r += 1;
                continue;
            };
            seat.age += 1;
            if seat.age < SEAT_SETTLE {
                r += 1;
                continue;
            }
            let Ok(c) = self.world.constraint(seat.weld) else {
                r += 1;
                continue;
            };
            let now = (
                seat_pull(Vec3::from(c.total_lambda_position()) / DT, up),
                Vec3::from(c.total_lambda_rotation()).length() / DT,
            );
            seat.recent.push_back(now);
            if seat.recent.len() > 3 {
                seat.recent.pop_front();
            }
            let n = seat.recent.len() as f32;
            let force = seat.recent.iter().map(|q| q.0).sum::<f32>() / n;
            let torque = seat.recent.iter().map(|q| q.1).sum::<f32>() / n;
            if force > seat_breaks() || torque > seat_twist() {
                let _ = self.world.remove_constraint(seat.weld);
                let (body, obj) = (seat.body, seat.obj);
                println!(
                    "play: passenger thrown from the {} ({:.1} kN, {:.1} kN·m)",
                    self.car_model(car),
                    force / 1000.0,
                    torque / 1000.0
                );
                let n = self.riders.remove(r).n;
                // (loose, their body meets the car, D-171)
                let body = match car {
                    Car::Jolt(slot) => self.loosen(body, slot),
                    Car::Beam(_) => body,
                };
                let at = self.body_at(body);
                self.event("thrown", at, json!({}));
                self.players[k].mode = Mode::Thrown {
                    obj,
                    body,
                    still: 0.0,
                    t: 0.0,
                };
                // (thrown about in the car, D-171: at rest in it, back in the seat)
                self.players[k].thrown_from = Some((car, Some(n)));
                self.players[k].bailed = false;
                continue;
            }
            r += 1;
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Player 1 put on their feet at `at` (on the floor there), still.
    pub(crate) fn put(g: &mut Game, k: usize, at: Vec3) {
        let cid = g.players[k].character.expect("on their feet");
        let y = g.floor_at(at.x, at.z, at.y + 1.5);
        g.world
            .character_mut(cid)
            .expect("a character")
            .set_position(RVec3::new(at.x, y + 0.05, at.z))
            .expect("moved");
        g.players[k].vel = Vec3::ZERO;
    }

    fn feet(g: &Game, k: usize) -> Vec3 {
        g.players[k]
            .character
            .and_then(|c| g.world.character(c).ok())
            .map_or(Vec3::NAN, |c| Vec3::from(c.position()))
    }

    /// E pressed by player `k`.
    pub(crate) fn press_e(g: &mut Game, k: usize) {
        g.players[k].input.act += 1;
        g.step();
        // (a way in or out along a path walked to its end, D-193)
        g.settle_transits();
    }

    /// E pressed by player `k` to get in where they look: a shut door there opened by it first
    /// (D-172), and E again a sixth of a second on.
    pub(crate) fn in_by_e(g: &mut Game, k: usize) {
        let door = matches!(g.usable(k), Some(crate::usable::Use::CarDoor { .. }));
        press_e(g, k);
        if door {
            for _ in 0..10 {
                g.step();
            }
            press_e(g, k);
        }
    }

    /// Two players: player 0 driving a fresh `model` facing +z at one end of a floor 3 km long
    /// (a beam car's made new there), player 1 on foot 1.2 m out from its passenger seat looking
    /// at its passenger door; its car.
    pub(crate) fn two_aboard(model: &'static str) -> (Game, Car) {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        for _ in 0..2 {
            let (tx, rx) = mpsc::channel();
            drop(rx);
            g.join(tx);
        }
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(60.0, 1.0, 1500.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(1000.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        let at = Vec3::new(1000.0, 0.0, -1450.0);
        // (a test's game makes the trash trucks only when asked, D-143)
        g.trash.on = crate::trash::is_truck(model);
        // (and a cybercab, D-148: made at its rank and let go, so it is the one set down here)
        g.cabs.on = model == crate::cab::MODEL;
        // (and the tow trucks, D-147)
        g.tow.on = crate::tow::is_tow(model);
        // (the muscle car and the track car are made at the first step, D-110)
        if !g.vehs.iter().any(|v| v.model == model) && !beamcar::BEAM_MODELS.contains(&model) {
            g.step();
        }
        g.cabs.cabs.clear();
        let car = if beamcar::BEAM_MODELS.contains(&model) {
            let c = g.beams.iter().position(|b| b.model == model).expect("one");
            g.reset_beam(c, at + Vec3::Y * 0.1, 0.0);
            Car::Beam(c)
        } else {
            let slot = g.vehs.iter().position(|v| v.model == model).expect("one");
            let group = g.vehs[slot].group;
            let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
            tune(&mut file);
            g.despawn_vehicle(slot);
            g.spawn_vehicle(model, file, group, at, 0.0, false, None)
                .unwrap();
            Car::Jolt(slot)
        };
        for _ in 0..60 {
            g.step();
        }
        match car {
            Car::Jolt(slot) => g.enter_running(0, slot).expect("in it"),
            Car::Beam(c) => g.enter_beam_running(0, c),
        }
        let (seat, rot) = g.passenger_seat(car).expect("a passenger seat");
        put(&mut g, 1, seat + rot * Vec3::new(-1.2, 0.0, 0.0));
        // (its passenger door open, D-172: E at a shut door opens it and E again seats you; the
        // tests' E is the second)
        if let Car::Jolt(slot) = car
            && let Some(i) = g.seat_door(slot, Some(0))
        {
            g.open_door(slot, i, None);
        }
        for _ in 0..30 {
            g.step();
        }
        // (looking at its passenger door, D-115)
        let door = g.door_at(car, Some(0));
        g.look_at(1, door);
        (g, car)
    }

    /// Player `k`'s record in a full snapshot: (mode, vehicle).
    fn record(g: &mut Game, k: usize) -> (u8, u16) {
        let s = g.snapshot(true);
        let n = u16::from_le_bytes([s[4], s[5]]) as usize;
        let mut o = 6 + n * 30;
        assert!(k < s[o] as usize, "player {k} in the snapshot");
        o += 1;
        let at = o + k * RECORD;
        (s[at + 2], u16::from_le_bytes([s[at + 3], s[at + 4]]))
    }

    /// A player's record in the snapshot: id 2, mode 1, vehicle 2, eye 2, feet, yaw and speed
    /// 20, tool 1, held 2, grabbed 1, rpm 2, gear 1, steer 1, room 2, battery 1, heat 1 (D-188's
    /// fourth addition), the hands 4 (D-104: pitch, act, phase; D-106: lean).
    const RECORD: usize = 43;

    /// D-82: E looking at the passenger side of the sedan someone drives seats you (D-115); the
    /// snapshot says who is in which seat; you ride with it; its driver getting out leaves you
    /// seated; E looking toward your door, out on your side.
    #[test]
    fn a_passenger_rides_and_gets_out_on_their_side() {
        let (mut g, car) = two_aboard("sedan");
        let Car::Jolt(slot) = car else { unreachable!() };
        // (a full snapshot: player 0 driving, player 1 on foot; then riding)
        let walking = g.snapshot(true).len();
        press_e(&mut g, 1);
        assert_eq!(g.riding(1), Some(car), "E by its passenger side seats you");
        let riding = g.snapshot(true).len();
        assert_eq!(
            record(&mut g, 0),
            (1, slot as u16),
            "the driver's record: mode 1"
        );
        assert_eq!(
            record(&mut g, 1),
            (4, slot as u16),
            "the passenger's record: mode 4"
        );
        // W 3 s: the seat goes where the car goes
        g.players[0].input.f = 1.0;
        let mut most = 0.0f32;
        for _ in 0..180 {
            g.step();
            let (seat, _) = g.passenger_seat(car).unwrap();
            let (body, _) = g.rider_seat(1).unwrap();
            most = most.max(seat.distance(body));
        }
        let kmh = g.car_dials(car).0;
        g.players[0].input.f = 0.0;
        g.players[0].input.hb = true;
        for _ in 0..120 {
            g.step();
        }
        // the driver out: you stay (the engine off, then out by the door, D-96)
        g.out_by_door(0);
        let driver_out = g.players[0].mode == Mode::Walk;
        for _ in 0..30 {
            g.step();
        }
        let stayed = g.riding(1) == Some(car);
        // (looking toward their door, D-115)
        g.leave_by_door(1);
        let (p, r) = g.car_pose(car).unwrap();
        let side = (r.inverse() * (feet(&g, 1) - p)).x;
        println!(
            "SHOTGUN sedan: a full snapshot {walking} bytes with the passenger on foot, {riding} riding; after 3 s of W ({kmh:.1} km/h) the seat body at most {most:.3} m from its place; the driver out, the passenger seated {stayed}; out at {side:.2} m across (its left +)",
        );
        // (the same record, and one more object's pose: the seat the camera rides, as the
        // driver's: its id and seven floats)
        assert_eq!(
            riding - walking,
            30,
            "a passenger costs the snapshot their seat's pose"
        );
        assert!(most < 0.05, "the seat rides with the car: {most:.3} m");
        assert!(
            driver_out && stayed,
            "the driver gets out, the passenger stays"
        );
        assert!(
            g.players[1].mode == Mode::Walk && side < -1.0,
            "out on the right: {side:.2}"
        );
    }

    /// D-82: the car blows up with you in it: you die as its driver does, a car's death (D-72).
    #[test]
    fn a_blown_car_kills_its_passenger() {
        let (mut g, car) = two_aboard("sedan");
        let Car::Jolt(slot) = car else { unreachable!() };
        press_e(&mut g, 1);
        assert_eq!(g.riding(1), Some(car));
        g.blow_up_vehicle(slot, None);
        let dead = [0, 1].map(|k| matches!(g.players[k].mode, Mode::Dead { .. }));
        let names: Vec<String> = g.players.iter().map(|p| p.name.clone()).collect();
        let cars: Vec<u32> = g
            .stats
            .board(&[])
            .into_iter()
            .filter(|(n, _)| names.contains(n))
            .map(|(_, d)| d.car)
            .collect();
        println!(
            "SHOTGUN blown: driver dead {}, passenger dead {}; car deaths on the board {cars:?}",
            dead[0], dead[1]
        );
        assert!(dead[0] && dead[1], "both dead: {dead:?}");
        assert_eq!(cars, vec![1, 1], "each a car's death");
        assert!(g.riders.is_empty(), "the seat is gone with it");
    }

    /// D-82: a round from the passenger seat straight ahead goes out through the windscreen
    /// without meeting it or anything of the car; across, the driver beside you takes it (D-84).
    #[test]
    fn a_passengers_round_leaves_the_car() {
        let (mut g, car) = two_aboard("sedan");
        let Car::Jolt(slot) = car else { unreachable!() };
        press_e(&mut g, 1);
        g.players[1].gun = Some(crate::guns::Gun::full(crate::guns::Kind::Pistol));
        g.players[1].slot = 1;
        g.players[1].input.slot = 1;
        for _ in 0..30 {
            g.step();
        }
        let eye = g.hand_eye(1).expect("eyes on the seat");
        let shoot = |g: &mut Game, at: Vec3| {
            let d = at - eye;
            let (yaw, pitch) = ((-d.x).atan2(-d.z), d.y.atan2(d.with_y(0.0).length()));
            let i = &mut g.players[1].input;
            i.aim = true;
            i.yaw = yaw;
            i.pitch = pitch;
            i.aimed = Some([yaw, pitch]);
            i.clicks += 1;
            g.events.clear();
            g.step();
            // (where its round ended, a few ticks on if it flies, D-198)
            crate::flight::tests::shot_end(g)
        };
        let (p, r) = g.car_pose(car).unwrap();
        // ahead through the windscreen, and across at the driver's head
        let ahead = shoot(&mut g, eye + r * Vec3::new(0.0, -0.05, 10.0)).expect("a shot");
        for _ in 0..40 {
            g.step();
        }
        let driver_head = g
            .hand_eye(0)
            .unwrap_or(p + r * Vec3::new(0.38, 0.76, -0.09));
        // (at the driver's chest as drawn: leant back 0.45 rad since carscale, a round aimed 0.3 m
        // over the seat flew on past the driver, 120 m)
        let chest = g.players[0].stride.pose.as_ref().expect("the driver drawn")[h::CHEST].0;
        let across = shoot(&mut g, chest).expect("a shot");
        let glass = g.vehs[slot]
            .built
            .panels
            .iter()
            .find(|p| p.id == "windscreen")
            .is_some_and(|p| p.weld.is_some());
        println!(
            "SHOTGUN shots from the sedan's passenger seat: ahead, the round stopped {:.1} m off; across at the driver, {:.1} m off; its windscreen on {glass}; (driver's eye {driver_head:?})",
            ahead.distance(eye),
            across.distance(eye)
        );
        assert!(ahead.distance(eye) > 3.0, "out of the car ahead");
        // (D-84, no one is safe: across, the driver takes it, killed or injured by where)
        let struck = matches!(g.players[0].mode, Mode::Dead { .. }) || g.injured(0);
        println!(
            "SHOTGUN (D-84) the driver across: dead {}, injured {}",
            matches!(g.players[0].mode, Mode::Dead { .. }),
            g.injured(0)
        );
        assert!(struck, "the driver struck across the car");
        assert!(glass, "its windscreen untouched");
    }

    /// Player `k` looking from their eyes at `at`.
    fn look(g: &mut Game, k: usize, at: Vec3) {
        let d = at - g.hand_eye(k).expect("eyes");
        let i = &mut g.players[k].input;
        i.yaw = (-d.x).atan2(-d.z);
        i.pitch = d.y.atan2(d.with_y(0.0).length());
    }

    /// D-82: the gravity wand's rigid beam (D-79) from the passenger seat takes hold of a crate
    /// 5 m ahead of the car through its windscreen, which it passes.
    #[test]
    fn the_wand_takes_hold_from_the_seat() {
        let (mut g, car) = two_aboard("sedan");
        let Car::Jolt(slot) = car else { unreachable!() };
        press_e(&mut g, 1);
        let (p, r) = g.car_pose(car).unwrap();
        let at = p + r * Vec3::new(-0.38, 0.0, 5.0);
        let at = at.with_y(g.floor_at(at.x, at.z, 2.0) + 0.3);
        let body = g
            .world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(0.3, 0.3, 0.3)).unwrap(),
                &BodySettings::new_dynamic().position(v3(at)).mass(20.0),
            )
            .unwrap();
        g.add_obj(
            Some(body),
            None,
            vec![Vis {
                kind: "box",
                dims: [0.3, 0.3, 0.3],
                at: Vec3::ZERO,
                rot: Quat::IDENTITY,
                colour: json!({"p": 1}),
            }],
        );
        // (riding, the wand works as on foot: they hold one, D-169)
        g.give_wand(1, crate::Tool::Beam);
        g.players[1].input.slot = 3;
        for _ in 0..30 {
            g.step();
        }
        let crate_at = g.body_at(body);
        look(&mut g, 1, crate_at);
        // (the left button held: the grab, D-79's rigid beam, D-95)
        g.players[1].input.grab = true;
        for _ in 0..40 {
            g.step();
        }
        let held = g.players[1].held == Some(body);
        let glass = g.vehs[slot]
            .built
            .panels
            .iter()
            .find(|p| p.id == "windscreen")
            .is_some_and(|p| p.weld.is_some());
        println!(
            "SHOTGUN wand: from the passenger seat, a crate 5 m ahead held {held}; the windscreen on {glass}"
        );
        assert!(held && glass);
    }

    /// D-82: the sword lit and swung across the car's inside from the passenger seat cuts
    /// nothing of it.
    #[test]
    fn the_blade_passes_through_your_own_car() {
        let (mut g, car) = two_aboard("sedan");
        let Car::Jolt(slot) = car else { unreachable!() };
        press_e(&mut g, 1);
        // (riding, the wand works as on foot: they hold one, D-169)
        g.give_wand(1, crate::Tool::Sword);
        g.players[1].input.slot = 2;
        for _ in 0..20 {
            g.step();
        }
        let on = |g: &Game| {
            g.vehs[slot]
                .built
                .panels
                .iter()
                .filter(|p| p.weld.is_some())
                .count()
        };
        let before = on(&g);
        let (p, r) = g.car_pose(car).unwrap();
        g.players[1].input.grab = true;
        // across the dash and the driver, there and back, twice
        let (mut struck, mut lit) = (0, 0);
        for i in 0..240 {
            let s = ((i as f32) / 30.0).sin();
            let target = p + r * Vec3::new(0.9 * s, 0.4, 0.8);
            look(&mut g, 1, target);
            g.events.clear();
            g.step();
            // (the car's: a stroke through the driver is D-84's, not the car's)
            struck += g
                .events
                .iter()
                .filter(|e| e["k"] == "strike" || e["k"] == "tear")
                .filter(|e| e["player"].is_null() && e["flesh"] != true)
                .count();
            lit += g.players[1].blade.is_some() as u32;
        }
        let after = on(&g);
        println!(
            "SHOTGUN blade: swung across the sedan's inside for 4 s, out {lit} of 240 ticks: panels on {before} then {after}; strikes and tears heard {struck}"
        );
        assert_eq!((before, struck), (after, 0));
        assert!(lit > 200, "the blade was out");
    }

    /// D-82 with D-84: from the passenger seat your rounds strike a player outside the car, and
    /// its driver beside you too (no one is safe).
    #[test]
    fn a_passenger_shoots_a_player_outside_and_the_driver() {
        let (mut g, car) = two_aboard("sedan");
        let Car::Jolt(slot) = car else { unreachable!() };
        let (tx, rx) = mpsc::channel();
        drop(rx);
        g.join(tx);
        press_e(&mut g, 1);
        assert_eq!(g.riding(1), Some(car));
        // (outside on the passenger's side: on the driver's, the driver is in the way, D-84)
        let (p, r) = g.car_pose(car).unwrap();
        let side = (g.rider_seat(1).unwrap().0 - p).dot(r * Vec3::X).signum();
        put(&mut g, 2, p + r * Vec3::new(7.0 * side, 0.0, 0.0));
        g.players[1].gun = Some(crate::guns::Gun::full(crate::guns::Kind::Rifle));
        g.players[1].slot = 1;
        g.players[1].input.slot = 1;
        for _ in 0..30 {
            g.step();
        }
        let shoot = |g: &mut Game, at: Vec3| {
            if let Some(gun) = g.players[1].gun.as_mut() {
                gun.ready = true;
                gun.mag = gun.mag.max(1);
            }
            g.players[1].fire_at = 0;
            g.players[1].reload_at = 0;
            g.players[1].arms.pump_at = 0;
            look(g, 1, at);
            let i = &mut g.players[1].input;
            i.aim = true;
            i.aimed = Some([i.yaw, i.pitch]);
            i.clicks += 1;
            for _ in 0..20 {
                g.step();
            }
        };
        // (D-84: no one is safe) at the player outside, at the head: one rifle round kills (from
        // their side, an arm would take one at the chest)
        let head = g.players[2].stride.pose.as_ref().expect("a pose")[h::HEAD].0;
        shoot(&mut g, head);
        let outside = matches!(g.players[2].mode, Mode::Dead { .. });
        // and at the driver's head, from beside him (where his seated body has it)
        let _ = slot;
        let head = g.players[0]
            .stride
            .pose
            .as_ref()
            .expect("the driver seated")[h::HEAD]
            .0;
        shoot(&mut g, head);
        let driver = matches!(g.players[0].mode, Mode::Dead { .. });
        let board = g.stats.board(&[]);
        println!(
            "SHOTGUN pvp: a rifle round from the passenger seat at the head of a player 7 m outside: dead {outside}; one at the driver's head beside: dead {driver}; deaths {:?}",
            board
                .iter()
                .map(|r| (r.0.clone(), r.1.gun))
                .collect::<Vec<_>>()
        );
        assert!(outside && driver, "both shot dead");
    }

    /// D-84 with D-82 (no one is safe): from the passenger seat, the lit blade swung across the
    /// driver cuts him (he dies), and nobody else is struck.
    #[test]
    fn a_rider_cuts_the_driver() {
        let (mut g, car) = two_aboard("sedan");
        press_e(&mut g, 1);
        assert_eq!(g.riding(1), Some(car));
        // (riding, the wand works as on foot: they hold one, D-169)
        g.give_wand(1, crate::Tool::Sword);
        g.players[1].input.slot = 2;
        for _ in 0..20 {
            g.step();
        }
        let (_, r) = g.car_pose(car).unwrap();
        let chest = g.players[0].stride.pose.as_ref().expect("seated")[h::CHEST].0;
        g.players[1].input.grab = true;
        let (mut hits, mut zone, mut at) = (0, None, None);
        for i in 0..240 {
            // (back and forth across the driver's chest, about 1.3 s each way)
            let s = ((i as f32) / 25.0).sin();
            look(&mut g, 1, chest + r * Vec3::new(0.8 * s, 0.0, 0.0));
            g.events.clear();
            g.step();
            if let Some(e) = g.events.iter().find(|e| e["k"] == "blade_hit") {
                hits += 1;
                zone = e["zone"].as_str().map(str::to_string);
                at.get_or_insert(i);
            }
            if matches!(g.players[0].mode, Mode::Dead { .. }) {
                break;
            }
        }
        let dead = matches!(g.players[0].mode, Mode::Dead { .. });
        println!(
            "SHOTGUN saber: the blade swung across the driver from the passenger seat: strokes {hits}, the first at tick {at:?} in his {zone:?}; dead {dead}; the rider alive {}",
            !matches!(g.players[1].mode, Mode::Dead { .. })
        );
        assert!(hits >= 1 && dead);
        assert!(
            !matches!(g.players[1].mode, Mode::Dead { .. }),
            "the rider untouched"
        );
    }

    /// D-82, D-115: standing where both the passenger door of a car someone drives and a lot
    /// bay's painted spot are within reach, E does what you look at: the spot's answer looking at
    /// the spot, the seat looking at the door.
    #[test]
    fn the_passenger_door_or_a_bays_spot_by_the_look() {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        for _ in 0..2 {
            let (tx, rx) = mpsc::channel();
            drop(rx);
            g.join(tx);
        }
        let lot = g.city.lot.clone().expect("the car lot");
        let slot = g
            .lot_slots()
            .into_iter()
            .find(|&s| g.vehs[s].model == "sedan")
            .unwrap();
        // (the sedan in the aisle before bay 0's painted spot, its passenger side toward it)
        let b = &lot.bays[0];
        let mark = Vec3::from(b.spot);
        let toward = if b.heading == 0.0 { 1.0 } else { -1.0 };
        let at = mark + Vec3::Z * toward * 2.6;
        let group = g.vehs[slot].group;
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path("sedan"))).unwrap();
        tune(&mut file);
        g.despawn_vehicle(slot);
        let floor = g.floor_at(at.x, at.z, 2.0);
        g.spawn_vehicle(
            "sedan",
            file,
            group,
            at.with_y(floor),
            -90.0 * toward,
            false,
            None,
        )
        .unwrap();
        for _ in 0..30 {
            g.step();
        }
        g.enter_running(0, slot).expect("in it");
        let car = Car::Jolt(slot);
        let door = g.door_at(car, Some(0));
        // a place between the spot and the passenger door, both in reach
        let floor = g.floor_at(door.x, door.z, door.y);
        let reach = crate::usable::USE_REACH - 0.1;
        let eye_at = |q: Vec3| q + Vec3::Y * (HEIGHT - 0.18);
        let spot = (0..=200)
            .map(|i| door.lerp(mark, i as f32 / 200.0).with_y(floor))
            .find(|q| eye_at(*q).distance(mark) < reach && eye_at(*q).distance(door) < reach);
        let Some(spot) = spot else {
            panic!(
                "no place within reach of both: the spot {:.2} m from the door",
                mark.distance(door)
            );
        };
        put(&mut g, 1, spot);
        for _ in 0..10 {
            g.step();
        }
        let at = feet(&g, 1);
        g.look_at(1, mark);
        let at_spot = g.usable(1);
        g.look_at(1, door);
        let at_door = g.usable(1);
        // (its door shut: E opens it, E again seats you, D-172)
        in_by_e(&mut g, 1);
        println!(
            "SHOTGUN spot: standing {:.2} m from a bay's spot and {:.2} m from the passenger door: looking at the spot E would {at_spot:?}, at the door {at_door:?}; E at the door seated you {}",
            (mark - at).with_y(0.0).length(),
            (at + Vec3::Y * 0.9).distance(door),
            g.riding(1) == Some(car)
        );
        assert!(matches!(at_spot, Some(crate::usable::Use::Spot(_))));
        assert!(matches!(
            at_door,
            Some(crate::usable::Use::CarDoor { slot: s, .. }) if Car::Jolt(s) == car
        ));
        assert_eq!(g.riding(1), Some(car));
    }

    /// The top of player `k`'s drawn head (its mesh as the page draws it, low-poly) in car
    /// `car`'s frame, its middle across and along, and where their eyes are in that frame.
    fn head_in_car(g: &Game, k: usize, car: Car) -> (Vec3, Vec3) {
        let kit = g.pkit.as_ref().expect("the players' body");
        let posed = g.players[k].stride.pose.as_ref().expect("posed");
        let (c, r) = posed[h::HEAD];
        let mesh = kit.meshes[h::HEAD]
            .and_then(|m| g.zrec.mesh(m as usize))
            .expect("a head mesh");
        let (cp, cr) = g.car_pose(car).expect("the car");
        let inv = cr.inverse();
        let mut top = Vec3::splat(f32::MIN);
        for (v, _) in &mesh.vertices {
            let w = inv * (c + r * *v - cp);
            if w.y > top.y {
                top = w;
            }
        }
        let head = inv * (c - cp);
        let eye = match g.players[k].mode {
            Mode::Drive { veh } => {
                let s = g.vehs[veh].seat.as_ref().expect("a seat");
                let (sp, sr) = pose(&g.world, s.body).expect("the seat");
                inv * (sp + sr * eye_on_seat(g.vehs[veh].model) - cp)
            }
            _ => inv * (g.hand_eye(k).expect("eyes") - cp),
        };
        (top.with_x(head.x).with_z(head.z), eye)
    }

    /// The roof's inside over (x, z) in the frame of car `car`: the `roof` panel's underside
    /// (the cyber truck's drawn top, `cyber::top`).
    fn roof_over(g: &Game, car: Car, z: f32) -> f32 {
        let Car::Jolt(slot) = car else {
            return f32::NAN;
        };
        let v = &g.vehs[slot];
        if v.model == "cyber" || v.model == "cybercop" {
            return cyber::top(z);
        }
        v.file
            .panels
            .iter()
            .find(|p| p.id == "roof")
            .map_or(f32::NAN, |p| p.at[1] - p.size[1] / 2.0)
    }

    /// Carscale's probe for the punch at the windscreen: each car's seated driver slid `slide` m on
    /// along the seat and turned up `rot` rad from its lean (`SIT_MODELS`): the head's top against
    /// the roof, the lowest point against the pan, and how far the eyes are from the windscreen
    /// along the line to its middle.
    #[test]
    #[ignore]
    fn sit_up_probe() {
        let models = std::env::var("SIT_MODELS").unwrap_or("sedan".into());
        for model in models.split(',') {
            let model: &'static str = Box::leak(model.to_string().into_boxed_str());
            let (mut g, car) = two_aboard(model);
            for _ in 0..30 {
                g.step();
            }
            let Car::Jolt(slot) = car else { continue };
            let kit = g.pkit.as_ref().unwrap();
            let (sp, sr) = pose(&g.world, g.vehs[slot].seat.as_ref().unwrap().body).unwrap();
            let (cp, cr) = g.car_pose(car).unwrap();
            let pan = -g.vehs[slot].file.chassis.size[1] / 2.0;
            let stand = lab::motion::Clip::Stand.pose(0.0, 0.0);
            let s0 = sit(model);
            let ws = g.vehs[slot]
                .built
                .panels
                .iter()
                .find(|p| p.id == "windscreen")
                .map(|p| p.body)
                .unwrap();
            let wat = pose(&g.world, ws).unwrap().0;
            let hips0 = sp + sr * Vec3::new(0.0, 0.12 - DRIVER_HALF[1] - s0.drop, s0.ahead);
            let eye0 = sp + sr * eye_on_seat(model);
            let mut line = String::new();
            for slide in [0.0f32, 0.1, 0.15, 0.2, 0.25, 0.3] {
                for rot in [0.0f32, 0.1, 0.2, 0.3, 0.45] {
                    let s = Sit {
                        recline: s0.recline - rot,
                        ..s0
                    };
                    let hips = hips0 + sr * Vec3::new(0.0, 0.0, slide);
                    let facing = sr * Quat::from_rotation_x(-s.recline);
                    let posed = puppet_pose(&kit.spec, hips, facing, &seated_as(&stand, s), false);
                    let (mut low, mut top, mut tz) = (f32::MAX, f32::MIN, 0.0);
                    for (i, (c, r)) in posed.iter().enumerate() {
                        if let Some(m) = kit.meshes[i].and_then(|m| g.zrec.mesh(m as usize)) {
                            for (v, _) in &m.vertices {
                                let w = cr.inverse() * (*c + *r * *v - cp);
                                low = low.min(w.y);
                                if i == h::HEAD && w.y > top {
                                    (top, tz) = (w.y, w.z);
                                }
                            }
                        }
                    }
                    let roof = roof_over(&g, car, tz);
                    let turn = sr * Quat::from_rotation_x(rot) * sr.inverse();
                    let eye = hips + turn * (eye0 - hips0);
                    let d = (wat - eye).normalize();
                    let reach = g
                        .world
                        .cast_ray(
                            &oxijolt::RayCast::new(crate::v3(eye), (d * 3.0).into()),
                            &QueryFilter::new(),
                        )
                        .ok()
                        .flatten()
                        .filter(|h| h.body == ws)
                        .map_or(f32::NAN, |h| h.fraction * 3.0);
                    line += &format!(
                        "\n  slide {slide:.2} up {rot:.2}: head {:+.3} under the roof, low {:+.3} over the pan, the windscreen {reach:.3} m from the eyes",
                        roof - top,
                        low - pan
                    );
                }
            }
            println!("SITUP {model}:{line}");
        }
    }

    /// Round eleven's probe: how low each car's seated driver's drawn body reaches against its
    /// floor pan's underside, at its own knee and bent further (`SIT_MODELS`, comma separated).
    #[test]
    #[ignore]
    fn sit_feet_probe() {
        let models = std::env::var("SIT_MODELS").unwrap_or("sedan,hatch".into());
        for model in models.split(',') {
            let model: &'static str = Box::leak(model.to_string().into_boxed_str());
            let (mut g, car) = two_aboard(model);
            for _ in 0..30 {
                g.step();
            }
            let Car::Jolt(slot) = car else { continue };
            let kit = g.pkit.as_ref().unwrap();
            let (sp, sr) = pose(&g.world, g.vehs[slot].seat.as_ref().unwrap().body).unwrap();
            let (cp, cr) = g.car_pose(car).unwrap();
            let pan = -g.vehs[slot].file.chassis.size[1] / 2.0;
            let stand = lab::motion::Clip::Stand.pose(0.0, 0.0);
            let s0 = sit(model);
            let mut line = String::new();
            let roof = roof_over(&g, car, sp.z);
            let mut tries = vec![s0];
            // (`SIT_TRY`: leans and knees to try, `recline/knee` comma separated)
            if let Ok(t) = std::env::var("SIT_TRY") {
                for rk in t.split(',') {
                    let n: Vec<f32> = rk
                        .split('/')
                        .filter_map(|x| x.trim().parse().ok())
                        .collect();
                    if n.len() == 2 {
                        tries.push(Sit {
                            recline: n[0],
                            knee: n[1],
                            ..s0
                        });
                    }
                }
            }
            if std::env::var_os("SIT_SWEEP").is_some() {
                for recline in [0.3f32, 0.45, 0.6, 0.75, 0.9] {
                    for drop in [0.35f32, 0.25, 0.15, 0.05] {
                        for knee in [-0.2f32, 0.0, -0.5] {
                            tries.push(Sit {
                                recline,
                                drop,
                                knee,
                                ..s0
                            });
                        }
                    }
                }
            }
            for s in tries {
                let knee = s.knee;
                let hips = sp + sr * Vec3::new(0.0, 0.12 - DRIVER_HALF[1] - s.drop, s.ahead);
                let facing = sr * Quat::from_rotation_x(-s.recline);
                let posed = puppet_pose(&kit.spec, hips, facing, &seated_as(&stand, s), false);
                let mut low = f32::MAX;
                let mut ahead = f32::MIN;
                let mut top = f32::MIN;
                for (i, (c, r)) in posed.iter().enumerate() {
                    if let Some(m) = kit.meshes[i].and_then(|m| g.zrec.mesh(m as usize)) {
                        for (v, _) in &m.vertices {
                            let w = cr.inverse() * (*c + *r * *v - cp);
                            low = low.min(w.y);
                            ahead = ahead.max(w.z);
                            if i == h::HEAD {
                                top = top.max(w.y);
                            }
                        }
                    }
                }
                let fits = top <= roof && low >= pan;
                // (the drops that fit this lean and knee: each the body's height moves by one for
                // one)
                let (most, least) = (s.drop + low - pan, s.drop + top - roof);
                line += &format!(
                    "\n  recline {:.2} drop {:.2} knee {knee:.1}: low {low:.3} head top {top:.3} (roof {:.3}) ahead {ahead:.2}{} | fits at drops {least:.3} to {most:.3}{}",
                    s.recline,
                    s.drop,
                    roof,
                    if fits { " FITS" } else { "" },
                    if least <= most { "" } else { " (none)" }
                );
            }
            println!("SITFEET {model}: pan underside {pan:.3};{line}");
        }
    }

    /// D-81, D-82: a seated driver's and passenger's drawn heads under the roof of every closed
    /// car (the owner: "let's fix the head sticking out of the sedan").
    #[test]
    fn heads_sit_under_the_roofs() {
        let mut worst = f32::MAX;
        for model in [
            "sedan", "police", "dually", "cyber", "muscle", "wagon", "hatch", "mini", "tuktuk",
            "saloon", "rally", "pickup", "van", "monster", "dump", "lowrider", "limo", "trash",
            "loader", "tow", "cab", "roadster",
        ] {
            let (mut g, car) = two_aboard(model);
            press_e(&mut g, 1);
            assert_eq!(g.riding(1), Some(car), "{model}: seated");
            for _ in 0..30 {
                g.step();
            }
            for (k, who) in [(0, "driver"), (1, "passenger")] {
                let (top, eye) = head_in_car(&g, k, car);
                let roof = roof_over(&g, car, top.z);
                let clear = roof - top.y;
                worst = worst.min(clear);
                // (the body's reach in the car's frame: lowest point, widest, furthest back)
                let kit = g.pkit.as_ref().unwrap();
                let posed = g.players[k].stride.pose.as_ref().unwrap();
                let (cp, cr) = g.car_pose(car).unwrap();
                let (mut low, mut wide, mut back) = (f32::MAX, 0.0f32, f32::MAX);
                for (i, (c, r)) in posed.iter().enumerate() {
                    if let Some(m) = kit.meshes[i].and_then(|m| g.zrec.mesh(m as usize)) {
                        for (v, _) in &m.vertices {
                            let w = cr.inverse() * (*c + *r * *v - cp);
                            low = low.min(w.y);
                            wide = wide.max(w.x.abs());
                            back = back.min(w.z);
                        }
                    }
                }
                let head = cr.inverse() * (posed[h::HEAD].0 - cp);
                println!(
                    "HEADROOM {model} {who}: head top {:.3}, the roof's inside {:.3}: clear {:.3} m; eyes ({:.3}, {:.3}, {:.3}), the head's middle ({:.3}, {:.3}, {:.3}); lowest {low:.3}, widest {wide:.3}, furthest back {back:.3}",
                    top.y, roof, clear, eye.x, eye.y, eye.z, head.x, head.y, head.z
                );
            }
        }
        assert!(worst >= 0.0, "a head through a roof by {:.3} m", -worst);
    }

    /// D-82: into the crash yard's wall at 50 km/h, a passenger beside the driver: thrown as the
    /// driver is (or not), by the seat's weld.
    #[test]
    fn a_passenger_in_a_crash() {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        for _ in 0..2 {
            let (tx, rx) = mpsc::channel();
            drop(rx);
            g.join(tx);
        }
        let lot = g.city.lot.clone().expect("the car lot");
        let slot = g
            .lot_slots()
            .into_iter()
            .find(|&s| g.vehs[s].model == "sedan")
            .unwrap();
        let w = lot.wall;
        let start = Vec3::new(w[0] - 2.24 - 1.2, 0.0, (w[1] + w[3]) / 2.0);
        let floor = g.floor_at(start.x, start.z, 2.0);
        let group = g.vehs[slot].group;
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path("sedan"))).unwrap();
        tune(&mut file);
        g.despawn_vehicle(slot);
        g.spawn_vehicle("sedan", file, group, start.with_y(floor), 90.0, false, None)
            .unwrap();
        for _ in 0..60 {
            g.step();
        }
        g.enter_running(0, slot).expect("in it");
        let car = Car::Jolt(slot);
        let (seat, rot) = g.passenger_seat(car).unwrap();
        put(&mut g, 1, seat + rot * Vec3::new(-1.2, 0.0, 0.0));
        for _ in 0..20 {
            g.step();
        }
        let door = g.door_at(car, Some(0));
        g.look_at(1, door);
        // (its door opened by E, E again seats you, D-172)
        in_by_e(&mut g, 1);
        assert_eq!(g.riding(1), Some(car));
        for _ in 0..40 {
            g.step();
        }
        let mut bodies: Vec<BodyId> = g.own_bodies(1);
        bodies.dedup();
        for &b in &bodies {
            if let Ok(mut b) = g.world.body_mut(b) {
                b.activate();
                let _ = b.set_linear_velocity((Vec3::X * 50.0 / 3.6).into());
            }
        }
        let mut thrown = [None, None];
        for t in 0..180 {
            g.step();
            for k in 0..2 {
                if thrown[k].is_none() && matches!(g.players[k].mode, Mode::Thrown { .. }) {
                    thrown[k] = Some(t);
                }
            }
        }
        let dead = [0, 1].map(|k| matches!(g.players[k].mode, Mode::Dead { .. }));
        println!(
            "SHOTGUN wall at 50 km/h: driver thrown at tick {:?}, passenger at tick {:?}; dead {dead:?}",
            thrown[0], thrown[1]
        );
        assert_eq!(
            thrown[0].is_some(),
            thrown[1].is_some(),
            "thrown as the driver is"
        );
        // (D-77's crash rule: the car losing `CRASH_KILLS` in a quarter second kills its
        // passenger as it kills its driver)
        assert_eq!(dead[0], dead[1], "dead as the driver is");
    }

    /// D-82: the v4 jeep (a beam car) carries a passenger on its right seat, posed on it as it
    /// goes; E looking right, out on the right (D-115).
    #[test]
    fn the_v4_jeep_carries_a_passenger() {
        let (mut g, car) = two_aboard("jeep4");
        press_e(&mut g, 1);
        assert_eq!(g.riding(1), Some(car), "E by its passenger side seats you");
        g.players[0].input.f = 1.0;
        let mut most = 0.0f32;
        for _ in 0..180 {
            g.step();
            let (seat, _) = g.passenger_seat(car).unwrap();
            let (posed, _) = g.rider_seat(1).unwrap();
            most = most.max(seat.distance(posed));
        }
        let kmh = g.car_dials(car).0;
        let (mode, veh) = record(&mut g, 1);
        g.leave_by_door(1);
        let (p, r) = g.car_pose(car).unwrap();
        let side = (r.inverse() * (feet(&g, 1) - p)).x;
        println!(
            "SHOTGUN v4 jeep: after 3 s of W ({kmh:.1} km/h) the seat at most {most:.3} m from its point; record mode {mode} vehicle {veh}; out at {side:.2} m across"
        );
        assert_eq!((mode, veh as usize), (4, g.car_index(car)));
        assert!(most < 0.05 && side < -1.0);
    }

    /// The motorbike carries nobody behind its rider (D-82).
    #[test]
    fn the_motorbike_has_no_passenger_seat() {
        let g = Game::new(1987, &repo_root()).expect("a game");
        let slot = g.vehs.iter().position(|v| v.model == "motorbike").unwrap();
        assert!(g.passenger_seat(Car::Jolt(slot)).is_none());
    }

    /// Your eyes on the passenger seat are where the page puts them (`EYE`, the driver's).
    #[test]
    fn the_eyes_on_the_seat_are_the_pages() {
        let page = std::fs::read_to_string(repo_root().join("crates/play/web/index.html"))
            .expect("the page");
        let line = page
            .lines()
            .find(|l| l.starts_with("const EYE = {"))
            .expect("the page's EYE");
        for model in [
            "dually", "jeep", "jeep2", "jeep3", "jeep4", "sedan", "police", "cyber", "muscle",
            "trackcar", "wagon", "hatch", "mini", "tuktuk", "semi", "saloon", "rally", "pickup",
            "van", "monster", "dump", "lowrider", "limo", "trash", "loader", "tow", "dozer",
            "roller", "cab", "roadster", "roadcop",
        ] {
            let key = format!(" {model}: [");
            let at = line.find(&key).expect("an eye for the model") + key.len();
            let n: Vec<f32> = line[at..]
                .split(']')
                .next()
                .unwrap()
                .split(',')
                .map(|s| s.trim().parse().unwrap())
                .collect();
            assert_eq!(eye_on_seat(model), Vec3::new(n[0], n[1], n[2]), "{model}");
        }
    }

    /// D-86: a sedan driven up into the hospital's ambulance bay heals everyone in it, its
    /// driver and its passenger, injured both (the car made there, as one driven in stands).
    #[test]
    fn driving_up_to_the_hospital_heals() {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        for _ in 0..2 {
            let (tx, rx) = mpsc::channel();
            drop(rx);
            g.join(tx);
        }
        let bay = g.city.hospital.as_ref().unwrap().bay;
        let mid = Vec3::new((bay[0] + bay[2]) / 2.0, 0.0, (bay[1] + bay[3]) / 2.0);
        let y = g.floor_at(mid.x, mid.z, 2.5);
        let slot = g.vehs.iter().position(|v| v.model == "sedan").expect("one");
        let group = g.vehs[slot].group;
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path("sedan"))).unwrap();
        tune(&mut file);
        g.despawn_vehicle(slot);
        g.spawn_vehicle("sedan", file, group, mid.with_y(y), 0.0, false, None)
            .unwrap();
        let car = Car::Jolt(slot);
        for _ in 0..60 {
            g.step();
        }
        g.enter_running(0, slot).expect("in it");
        let (seat, rot) = g.passenger_seat(car).expect("a passenger seat");
        put(&mut g, 1, seat + rot * Vec3::new(-1.2, 0.0, 0.0));
        // (its passenger door open, D-172: E at a shut door opens it and E again seats you; the
        // tests' E is the second)
        if let Car::Jolt(slot) = car
            && let Some(i) = g.seat_door(slot, Some(0))
        {
            g.open_door(slot, i, None);
        }
        for _ in 0..30 {
            g.step();
        }
        let door = g.door_at(car, Some(0));
        g.look_at(1, door);
        press_e(&mut g, 1);
        assert_eq!(g.riding(1), Some(car));
        g.injure(0, Cause::Gun, false);
        g.injure(1, Cause::Creature, true);
        let (driver, rider) = (g.injured(0), g.injured(1));
        let mut healed = None;
        for t in 0..60 {
            g.step();
            if healed.is_none() && !g.injured(0) && !g.injured(1) {
                healed = Some(t);
            }
        }
        println!(
            "HOSPITAL a sedan in the ambulance bay (its middle at {:?}), driver injured {driver}, passenger bitten {rider}: both healed {healed:?} ticks on, still aboard {} {}",
            g.car_pose(car).map(|p| p.0),
            g.aboard(0).is_some(),
            g.aboard(1).is_some()
        );
        assert!(driver && rider && healed.is_some());
    }
}
