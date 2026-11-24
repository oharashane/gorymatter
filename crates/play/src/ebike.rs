//! The city e-bikes (D-119). The owner, 2026-11-06: "also add some city ebikes"; then "let's
//! just say the ebike can go to 25mph slowly (unless downhill), lighter and quicker/easier to
//! steer / we don't need so many bikes, maybe two racks, one bike each, but they respawn when
//! taken".
//!
//! - **The bike** is `vehicles/ebike.toml`: the heavy step-through share kind, its battery the
//!   fat lower half of its down tube, a hub motor in the back wheel, a front basket, mudguards, a
//!   rack, lights and a small display on its bars (the page's `DASH`). It is a bike as the
//!   motorbike is (`kind = "bike"`): Jolt's motorcycle with nothing holding it up but its rider's
//!   steering and, at a stop, their feet (D-85); its rider three welded panels, thrown by a crash.
//! - **No key** (D-96 does not apply): E looking at it gets you on, Q gets you off (or E looking
//!   to either side, as the motorbike's). Its engine stays `Off` to the rest of the game, so
//!   nothing stalls, nothing hears an engine, and the page plays no engine for it.
//! - **W drives its motor** (`drive_ebike`): a weak one, geared straight to the back wheel, so
//!   it builds slowly to about 40 km/h on the flat, where the road and the air hold it, and goes
//!   faster downhill. Nothing caps it. Off the gas, and past `FREEWHEEL` of the motor's top, the
//!   wheel runs free of it (a freewheel). S brakes; at a crawl S walks it back (the motorbike's
//!   feet, D-96's addition). The keys ask its rider for a lean, as the motorbike's do
//!   (`LEAN_RATE` a second, quicker than the motorbike's 3).
//! - **The battery** (D-74's): it pays for the motor's share of what W gives, the rider's own
//!   `LEGS` W aside; flat, W gives the legs alone. Its size is the world's setting
//!   `ebike_battery`. It shows on the display on the bars, not on the screen.
//! - **The racks**: two, one bike in each (`RACKS`), on the sidewalks, each a post beside its
//!   bike's front wheel whose arm locks the bike's head tube (`LOCK_BREAKS`: a car through it
//!   tears the bike out). The bike in its rack sleeps in Jolt. One taken more than
//!   `comeback::AWAY` m from its rack, or wrecked, a fresh one is locked in the rack `RACK_AFTER`
//!   s later (D-113's rule, `comeback::Kind::Ebike`); the one taken stays where it is left, up to
//!   `RACK_MOST` of a rack's in the world.

use super::*;
use glam::Vec2;

/// Each rack as wanted: the middle of its bike on the sidewalk (x, z), the way it faces (degrees,
/// 0 along +Z, 90 along +X: toward the road), and the way along the sidewalk it may be moved to
/// find room. The first beside the fountain where players start, in the north district, on the
/// plaza's pavement by the hospital's car park (D-140: "one ebike";
/// it stood on the south sidewalk of the block north of the car lot's street); the second across
/// the main street east of the middle block, between two lamps.
pub(crate) const RACKS: [([f32; 2], f32, [f32; 2]); 2] = [
    ([-20.5, 156.0], -90.0, [0.0, 1.0]),
    ([50.6, -10.0], -90.0, [0.0, 1.0]),
];
/// The racks as they stand (D-180's stage 4): the second, across the street east of the middle
/// block, is on the middle block's own east sidewalk, facing its street, once the middle block's site
/// has moved it (where it stood would be some other ground).
pub(crate) fn racks(c: &city::City) -> [([f32; 2], f32, [f32; 2]); 2] {
    let mut r = RACKS;
    let site = c.sites.middle;
    if site.shift == Vec3::ZERO {
        // (the town turned with the block, D-180's stage 4b: the street and the sidewalk across it
        // turned with them, the rack as it stood there)
        let at = site.point(Vec3::new(RACKS[1].0[0], 0.0, RACKS[1].0[1]));
        let along = site.way(Vec3::new(RACKS[1].2[0], 0.0, RACKS[1].2[1]));
        r[1] = ([at.x, at.z], site.heading(RACKS[1].1), [along.x, along.z]);
    } else {
        let at = site.point(Vec3::new(31.6, 0.0, RACKS[1].0[1]));
        let along = site.way(Vec3::new(RACKS[1].2[0], 0.0, RACKS[1].2[1]));
        r[1] = ([at.x, at.z], site.heading(90.0), [along.x, along.z]);
    }
    // (the first, by the hospital's car park, with the hospital's block, D-180's stage 4b addition)
    let site = c.sites.hospital;
    let at = site.point(Vec3::new(RACKS[0].0[0], 0.0, RACKS[0].0[1]));
    let along = site.way(Vec3::new(RACKS[0].2[0], 0.0, RACKS[0].2[1]));
    r[0] = ([at.x, at.z], site.heading(RACKS[0].1), [along.x, along.z]);
    r
}

/// How far along its sidewalk a rack may be moved from where it is wanted to find room, m, in
/// steps of `ROOM_STEP`.
const ROOM_REACH: f32 = 8.0;
const ROOM_STEP: f32 = 0.5;
/// Taken this long (s), a fresh one is locked in its rack (D-113's minute is the track car's;
/// a bike is the cheapest ride and two racks the only places to find one).
pub(crate) const RACK_AFTER: f32 = 30.0;
/// The most of one rack's bikes in the world: the one in it and two taken.
pub(crate) const RACK_MOST: usize = 3;
/// The rack's post stands this far to the bike's left of its middle and this far ahead (its head
/// tube), m; its arm locks the head tube this high over the ground.
const POST_OUT: f32 = 0.47;
const POST_AHEAD: f32 = 0.42;
const POST_HALF: [f32; 3] = [0.06, 0.45, 0.06];
const ARM_UP: f32 = 0.78;
/// The lock lets go when the force it carries, averaged over `LOCK_WINDOW` ticks, passes this,
/// N: a car through the rack tears the bike out; a zombie leaning on it does not.
pub(crate) const LOCK_BREAKS: f32 = 2500.0;
const LOCK_WINDOW: usize = 6;
/// A bike made in its rack stands this much lower than Jolt sets it down (its tyres resting on
/// the ground under the lock, not hanging over it), m.
const RACK_SINK: f32 = 0.035;
/// The rider's own pedalling while W is held, W: what the battery does not pay for, and all
/// that drives it once the battery is flat.
pub(crate) const LEGS: f32 = 150.0;
/// The battery's size as built, kWh (the world's setting `ebike_battery`, in Wh).
pub(crate) const BATTERY: f32 = 0.08;
/// Off the gas, or turned faster than this share of its top, the motor is let go of the wheel.
const FREEWHEEL: f32 = 0.95;
/// How fast the keys' lean comes and goes, of a whole lean a second (the motorbike's 3, D-85).
pub(crate) const LEAN_RATE: f32 = 4.0;
/// With nobody on it, its hubs' drag on a turning wheel, a share of its brakes: Jolt's wheel
/// spins on nearly free, and a bike left lying with a wheel turning never slept.
const HUB_DRAG: f32 = 0.05;
/// The share of its bars' lock its rider keeps in hand: it asks for no more lean than the rest
/// can hold at its speed (`lean_cap`).
const CAREFUL: f32 = 0.35;
/// Up to this speed (m/s) from a walk the keys may still ask for a share of its whole lean, less
/// and less: its rider's feet catch it there, and its bars turn tight.
const WALK_LEAN_TO: f32 = 2.5;

/// A rack: where its bike stands and the lock holding it.
pub(crate) struct Rack {
    /// Its bike's middle on the ground and the way it faces (degrees).
    pub(crate) at: Vec3,
    pub(crate) heading: f32,
    /// The post's body (static) and the bike locked to it.
    pub(crate) post: BodyId,
    pub(crate) lock: Option<Lock>,
}

/// A bike locked in its rack.
pub(crate) struct Lock {
    pub(crate) slot: usize,
    pub(crate) joint: ConstraintId<FixedConstraint>,
    /// The force it carried the last ticks, N.
    recent: VecDeque<f32>,
}

impl Game {
    /// The two racks and a bike locked in each, at the first step, after everything else (a solid
    /// made in a finished town moves every body made after it along).
    pub(crate) fn make_racks(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        // (`PLAY_RACKS=0`: none, for a comparison of the page's cost)
        if std::env::var("PLAY_RACKS").is_ok_and(|v| v == "0") {
            return Ok(());
        }
        for (want, heading, along) in racks(&self.city) {
            let at = self.rack_room(Vec2::from(want), heading, Vec2::from(along));
            let q = Quat::from_rotation_y(heading.to_radians());
            let floor = self.floor_at(at.x, at.y, 1.0);
            let base = Vec3::new(at.x, floor, at.y);
            // the post, its foot on a plate, its head in the bikes' teal, an arm to the head tube
            let post_at = base + q * Vec3::new(POST_OUT, POST_HALF[1], POST_AHEAD);
            let post = self.world.create_body(
                &Shape::new_box(Vec3::from(POST_HALF).into())?,
                &BodySettings::new_static()
                    .position(v3(post_at))
                    .rotation(q.into())
                    .friction(0.6),
            )?;
            let arm_len = POST_OUT - 0.05;
            let part = |at: [f32; 3], half: [f32; 3], colour: Value| Vis {
                kind: "box",
                dims: half,
                at: Vec3::from(at),
                rot: Quat::IDENTITY,
                colour,
            };
            let vis = vec![
                part([0.0, 0.0, 0.0], POST_HALF, json!({"hex": "#3b3f44"})),
                part(
                    [0.0, -POST_HALF[1] + 0.015, 0.0],
                    [0.16, 0.015, 0.16],
                    json!({"hex": "#2a2c30"}),
                ),
                part(
                    [0.0, POST_HALF[1] + 0.04, 0.0],
                    [0.08, 0.06, 0.1],
                    json!({"hex": BIKE_TEAL}),
                ),
                part(
                    [-arm_len / 2.0, ARM_UP - POST_HALF[1], 0.0],
                    [arm_len / 2.0, 0.025, 0.035],
                    json!({"hex": "#3b3f44"}),
                ),
                // (its little lamp: green while a bike is locked in it is the page's to say; here
                // a lens on the post's head toward the street)
                part(
                    [0.0, POST_HALF[1] + 0.06, 0.1],
                    [0.025, 0.02, 0.005],
                    json!({"hex": "#2fd17a"}),
                ),
            ];
            let obj = self.add_obj(Some(post), None, vis);
            self.objs[obj].mat = "metal";
            self.racks.push(Rack {
                at: base,
                heading,
                post,
                lock: None,
            });
            let i = self.racks.len() - 1;
            let slot = self.rack_bike(i, self.vehs.len())?;
            self.watch_home(comeback::Kind::Ebike, vec![slot], base, heading);
        }
        println!(
            "play: the e-bike racks at {}",
            self.racks
                .iter()
                .map(|r| format!("({:.1}, {:.1})", r.at.x, r.at.z))
                .collect::<Vec<_>>()
                .join(", ")
        );
        Ok(())
    }

    /// Where along its sidewalk a rack wanted at `want` (x, z) facing `heading` has room: the
    /// nearest spot, `ROOM_STEP` at a time either way along `along`, where its bike and post
    /// overlap nothing standing on the sidewalk (a lamp's post, a booth, a bench, a tree, a
    /// planter, a stoop, a bus stop, a car) and stand clear of the town's parts there.
    fn rack_room(&self, want: Vec2, heading: f32, along: Vec2) -> Vec2 {
        let q = Quat::from_rotation_y(heading.to_radians());
        let n = (ROOM_REACH / ROOM_STEP) as i32;
        for i in 0..=2 * n {
            let k = if i % 2 == 0 { i / 2 } else { -(i + 1) / 2 };
            let at = want + along * (k as f32 * ROOM_STEP);
            if self.rack_clear(at, q) {
                return at;
            }
        }
        eprintln!(
            "play: no room for an e-bike rack near ({:.1}, {:.1}); it stands there anyway",
            want.x, want.y
        );
        want
    }

    /// Whether a rack at `at` turned `q` has room: its bike's box (a little over) and its post,
    /// from 0.25 m over the sidewalk to 1.6 m, meet no body but the ground and no part of the town.
    pub(crate) fn rack_clear(&self, at: Vec2, q: Quat) -> bool {
        let floor = self.floor_at(at.x, at.y, 1.0);
        let base = Vec3::new(at.x, floor, at.y);
        // (the bike's length, its width with the bars, and the post beside its front wheel)
        let boxes = [
            (Vec3::new(0.0, 0.9, 0.0), Vec3::new(0.4, 0.65, 1.0)),
            (
                Vec3::new(POST_OUT, 0.9, POST_AHEAD),
                Vec3::new(0.15, 0.65, 0.15),
            ),
        ];
        for (mid, half) in boxes {
            let centre = base + q * mid;
            let Ok(shape) = Shape::new_box(half.into()) else {
                return false;
            };
            let probe = oxijolt::CollideShape::new(&shape, v3(centre), q.into());
            let hits = self
                .world
                .collide_shape(&probe, &QueryFilter::new())
                .unwrap_or_default();
            if hits.iter().any(|h| h.body != self.ground) {
                return false;
            }
            // (and the town's parts, solid or not yet made solid, by their boxes)
            let (lo, hi) = {
                let mut lo = Vec3::splat(f32::MAX);
                let mut hi = Vec3::splat(f32::MIN);
                for sx in [-1.0, 1.0] {
                    for sy in [-1.0, 1.0] {
                        for sz in [-1.0, 1.0] {
                            let p = centre + q * (half * Vec3::new(sx, sy, sz));
                            lo = lo.min(p);
                            hi = hi.max(p);
                        }
                    }
                }
                (lo, hi)
            };
            for p in &self.city.parts {
                if let Some(b) = part_box(p)
                    && b[4] > floor + 0.06
                    && b[0] < hi.x
                    && b[3] > lo.x
                    && b[1] < hi.y
                    && b[4] > lo.y
                    && b[2] < hi.z
                    && b[5] > lo.z
                {
                    return false;
                }
            }
        }
        true
    }

    /// A fresh bike locked in rack `i`, in vehicle slot `slot` (a new one at the end, or one used
    /// again); its slot.
    pub(crate) fn rack_bike(
        &mut self,
        i: usize,
        slot: usize,
    ) -> Result<usize, Box<dyn std::error::Error>> {
        let (at, heading, post) = {
            let r = &self.racks[i];
            (r.at, r.heading, r.post)
        };
        let mut file = vehicle::load(&self.root.join(vehicle::model_path("ebike")))
            .map_err(|e| e.join("; "))?;
        tune(&mut file);
        // (sticky tyres, as every bike standing at its place has, D-156's second addition)
        let spec = crate::ready::standing_spec("ebike");
        if let Some(s) = spec {
            s.apply(&mut file);
        }
        let slot = self.spawn_vehicle(
            "ebike",
            file,
            slot as u32 + 1,
            at - Vec3::Y * RACK_SINK,
            heading,
            false,
            None,
        )?;
        self.vehs[slot].spec = spec;
        // (no key, nothing to start: its motor is W, D-119; nobody's hand brake)
        self.vehs[slot].ign.parked = false;
        self.vehs[slot].gear = 1;
        self.vehs[slot].want = 1;
        let chassis = self.vehs[slot].built.chassis;
        let q = Quat::from_rotation_y(heading.to_radians());
        let point = self.body_at(chassis) + q * Vec3::new(0.0, 0.25, POST_AHEAD);
        let joint = self.world.create_constraint(
            post,
            chassis,
            &FixedConstraintSettings::new(v3(point), (q * Vec3::X).into(), (q * Vec3::Y).into()),
        )?;
        self.racks[i].lock = Some(Lock {
            slot,
            joint,
            recent: VecDeque::new(),
        });
        Ok(slot)
    }

    /// The rack of the home at `at` (the ground point its bike was made at), if one is.
    pub(crate) fn rack_at(&self, at: Vec3) -> Option<usize> {
        self.racks
            .iter()
            .position(|r| r.at.with_y(0.0).distance(at.with_y(0.0)) < 0.01)
    }

    /// Vehicle `slot` let out of its rack's lock, if it is in one.
    pub(crate) fn unlock(&mut self, slot: usize) {
        for r in &mut self.racks {
            if r.lock.as_ref().is_some_and(|l| l.slot == slot) {
                let l = r.lock.take().expect("a lock");
                let _ = self.world.remove_constraint(l.joint);
            }
        }
    }

    /// Whether vehicle `slot` is locked in a rack.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn locked(&self, slot: usize) -> bool {
        self.racks
            .iter()
            .any(|r| r.lock.as_ref().is_some_and(|l| l.slot == slot))
    }

    /// Each tick: a lock that carried more than `LOCK_BREAKS` (averaged over `LOCK_WINDOW` ticks)
    /// lets its bike go. A sleeping bike's lock carries nothing new.
    pub(crate) fn racks_tick(&mut self) {
        let mut torn = Vec::new();
        for (i, r) in self.racks.iter_mut().enumerate() {
            let Some(l) = r.lock.as_mut() else {
                continue;
            };
            let Some(v) = self.vehs.get(l.slot) else {
                continue;
            };
            let awake = self
                .world
                .body(v.built.chassis)
                .is_ok_and(|b| b.is_active());
            if !awake {
                l.recent.clear();
                continue;
            }
            let f = self
                .world
                .constraint(l.joint)
                .map_or(0.0, |c| Vec3::from(c.total_lambda_position()).length() / DT);
            l.recent.push_back(f);
            if l.recent.len() > LOCK_WINDOW {
                l.recent.pop_front();
            }
            let mean = l.recent.iter().sum::<f32>() / LOCK_WINDOW as f32;
            if mean > LOCK_BREAKS {
                torn.push((i, mean));
            }
        }
        for (i, f) in torn {
            if let Some(l) = self.racks[i].lock.take() {
                let _ = self.world.remove_constraint(l.joint);
                println!("play: an e-bike torn out of its rack ({f:.0} N)");
                let at = self.body_at(self.racks[i].post);
                self.event("crash", at, json!({"s": 0.4}));
            }
        }
    }

    /// One tick of an e-bike (D-119): W its motor through a freewheel, S its brakes, the keys
    /// its rider's lean. No key, no gears, nothing to stall. Nobody on it, nothing drives it and
    /// its bars are let go.
    pub(crate) fn drive_ebike(&mut self, k: Option<usize>, slot: usize, input: Input) {
        let capacity = self.settings.get(settings::K::EbikeBattery) / 1000.0;
        let v = &mut self.vehs[slot];
        let id = match v.built.vehicle {
            Ride::Bike(id) => id,
            Ride::Car(_) | Ride::Tracked(_) => return,
        };
        let speed = pose(&self.world, v.built.chassis)
            .zip(
                self.world
                    .body(v.built.chassis)
                    .ok()
                    .map(|b| Vec3::from(b.linear_velocity())),
            )
            .map(|((_, r), vel)| vel.dot(r * Vec3::Z))
            .unwrap_or(0.0);
        v.gear = 1;
        v.want = 1;
        if k.is_none() || !v.built.ridden() {
            // (nobody pedals: the freewheel lets the wheel go, the motor stands still, the bars
            // are let go, and its hubs' drag stops a wheel left spinning, so a bike left lying
            // comes to rest and sleeps)
            v.revs = 0.0;
            v.built.cruise = None;
            let _ = self.world.vehicle_mut(id).map(|mut c| {
                let _ = c.set_gear(1, 0.0);
                c.engine_torque(-1.0e4, DT)
            });
            v.built.set_input(
                &mut self.world,
                DriverInput {
                    brake: HUB_DRAG,
                    ..DriverInput::default()
                },
            );
            return;
        }
        // (its file lets it sleep in its rack: whoever rides it keeps it awake)
        let bodies: Vec<BodyId> = std::iter::once(v.built.chassis)
            .chain(v.built.panels.iter().map(|p| p.body))
            .collect();
        for b in bodies {
            if let Ok(mut b) = self.world.body_mut(b) {
                b.activate();
            }
        }
        let v = &mut self.vehs[slot];
        let f = input.f.clamp(-1.0, 1.0);
        let (gas, pedal) = (f.max(0.0), (-f).max(0.0));
        let top = v.file.engine.rpm[1];
        let motor = self.world.vehicle(id).map_or(0.0, |c| c.engine_rpm());
        let road = speed.max(0.0) / v.file.wheels.radius * v.file.gearbox.final_ratio * 60.0
            / std::f32::consts::TAU;
        let clutch = if gas > 0.0 && road < FREEWHEEL * top {
            1.0
        } else {
            0.0
        };
        let _ = self
            .world
            .vehicle_mut(id)
            .map(|mut c| c.set_gear(1, clutch));
        // the battery pays for the motor's share; flat, W gives the rider's legs alone
        let turns = motor.max(road);
        let full = battery::motor_power(&v.file, 1.0, turns);
        let forward = if clutch == 0.0 {
            0.0
        } else if v.battery.charge <= 0.0 && full > LEGS {
            gas * LEGS / full
        } else {
            gas
        };
        let out = battery::motor_power(&v.file, forward, turns);
        v.battery
            .tick((out - LEGS * forward).max(0.0), 0.0, capacity);
        // (the page hears and shows what it gives, W, in the dials' place)
        v.revs = out;
        v.built.cruise = None;
        // the keys ask the rider for a lean, no more than its bars can hold at this speed (at a
        // walk, its feet down, they turn the bars as the keys ask)
        let target = input.s.clamp(-1.0, 1.0) * BIKE_LEAN * lean_cap(&v.file, speed);
        let most = LEAN_RATE * DT;
        v.lean += (target - v.lean).clamp(-most, most);
        let walk = self.walk_bike_back(slot, pedal, speed, false);
        let v = &mut self.vehs[slot];
        let ride = DriverInput {
            forward,
            right: v.lean,
            brake: walk.unwrap_or(pedal),
            hand_brake: 0.0,
        };
        v.built.set_input(&mut self.world, ride);
    }
}

/// The share of its rider's most lean the keys may ask for at `speed` (m/s): what its bars at
/// `CAREFUL` of their lock can hold in a steady turn at that speed (a turn of radius R takes
/// v²/R = g·tan lean, and R is about the wheelbase over the tangent of the steer), or all of it
/// at a walk, where its rider's feet are down and the keys turn the bars (D-85), less and less
/// to `WALK_LEAN_TO`.
pub(crate) fn lean_cap(file: &VehicleFile, speed: f32) -> f32 {
    let w = &file.wheels;
    let most = file
        .rider
        .as_ref()
        .map_or(40.0, |r| r.max_lean)
        .to_radians();
    let steer = (CAREFUL * w.steer * w.rake.to_radians().cos()).to_radians();
    let held = (speed * speed * steer.tan() / (9.81 * w.wheelbase.max(0.1))).atan();
    // (at a walk all of it, less and less to `WALK_LEAN_TO`, where the feet's push is gone and
    // its bars must hold what it asks)
    let walk = 1.0 - (speed.abs() - vehicle::FEET_DOWN) / (WALK_LEAN_TO - vehicle::FEET_DOWN);
    (held / most.max(0.01)).max(walk).clamp(0.0, 1.0)
}

/// A part of the town's box over the ground (x0, y0, z0, x1, y1, z1), for the solid ones that
/// stand up (boxes, turned boxes, cylinders); none for what is flat or drawn only.
fn part_box(p: &city::Part) -> Option<[f32; 6]> {
    match p {
        city::Part::Box { b, .. } => Some(*b),
        city::Part::Rbox { c, h, q, .. } => {
            let m = glam::Mat3::from_quat(Quat::from_xyzw(q[0], q[1], q[2], q[3]));
            let h = Vec3::from(*h);
            let e = Vec3::new(
                m.x_axis.x.abs() * h.x + m.y_axis.x.abs() * h.y + m.z_axis.x.abs() * h.z,
                m.x_axis.y.abs() * h.x + m.y_axis.y.abs() * h.y + m.z_axis.y.abs() * h.z,
                m.x_axis.z.abs() * h.x + m.y_axis.z.abs() * h.y + m.z_axis.z.abs() * h.z,
            );
            let c = Vec3::from(*c);
            Some([
                c.x - e.x,
                c.y - e.y,
                c.z - e.z,
                c.x + e.x,
                c.y + e.y,
                c.z + e.z,
            ])
        }
        city::Part::Cyl { x, y, z, r, h, .. } => Some([x - r, *y, z - r, x + r, y + h, z + r]),
        _ => None,
    }
}

/// The bikes' teal.
pub(crate) const BIKE_TEAL: &str = "#1f9e8f";

/// What the e-bike is drawn with that its physics does not have (D-119), on its body `part`
/// ("chassis", "wheel" or a panel's id, whose centre is `centre` against the chassis's). Since
/// D-151 (the owner: "lets simplify the ebike design, its too elaborate compared to the other
/// models, and needs a retro futurism push as well") a few plain shapes, as the other vehicles
/// are drawn, in D-144's retro-future look: a mono-beam frame in pearl white with a magenta stripe
/// on its (hidden) frame box, plain fork legs and stays, no crank or pedals (the owner: "ebike:
/// yeah let's drop the crank and pedals, and keep the wheels empty/spoked"); each wheel open, a
/// black tyre, a thin rim and six spokes; the basket a smooth pearl pod with a lamp bar
/// across its front; the rack's tail lamp a bar. Every piece a plain box or cylinder, so the page
/// draws them all in its batches, no draw of their own (D-67).
pub(crate) fn dress(part: &str, centre: Vec3, veh: usize) -> Vec<Vis> {
    let paint = |hex: &str| json!({"hex": hex});
    let tube = |a: [f32; 3], b: [f32; 3], r: f32, hex: &str| {
        let (a, b) = (Vec3::from(a), Vec3::from(b));
        let d = b - a;
        Vis {
            kind: "cyl",
            dims: [d.length() / 2.0, r, 0.0],
            at: (a + b) / 2.0 - centre,
            rot: Quat::from_rotation_arc(Vec3::Y, d.normalize()),
            colour: paint(hex),
        }
    };
    // a flat strip from `a` to `b`, `w` wide across the bike and `t` thick
    let strip = |a: [f32; 3], b: [f32; 3], w: f32, t: f32, hex: &str| {
        let (a, b) = (Vec3::from(a), Vec3::from(b));
        let d = b - a;
        Vis {
            kind: "box",
            dims: [w / 2.0, t / 2.0, d.length() / 2.0],
            at: (a + b) / 2.0 - centre,
            rot: Quat::from_rotation_arc(Vec3::Z, d.normalize()),
            colour: paint(hex),
        }
    };
    let boxed = |at: [f32; 3], size: [f32; 3], colour: Value| Vis {
        kind: "box",
        dims: [size[0] / 2.0, size[1] / 2.0, size[2] / 2.0],
        at: Vec3::from(at) - centre,
        rot: Quat::IDENTITY,
        colour,
    };
    const PEARL: &str = crate::retro::PEARL;
    const DARK: &str = "#2b2d31";
    const MAGENTA: &str = "#e0218a";
    // the axles where they ride, loaded (against the chassis's centre)
    let (ay, az) = (-0.035, 0.56);
    match part {
        "chassis" => {
            let (head, bb, seat) = ([0.0, 0.4, 0.43], [0.0, -0.06, -0.09], [0.0, 0.46, -0.3]);
            let mut v = vec![
                // the head tube, then one deep beam down to the bottom bracket and one up to the saddle
                tube([0.0, 0.25, 0.47], [0.0, 0.49, 0.395], 0.03, PEARL),
                strip(head, bb, 0.06, 0.1, PEARL),
                strip(bb, seat, 0.05, 0.06, PEARL),
                // the stripe along the deep beam, each side
                strip(
                    [0.031, 0.36, 0.38],
                    [0.031, -0.02, -0.05],
                    0.004,
                    0.02,
                    MAGENTA,
                ),
                strip(
                    [-0.031, 0.36, 0.38],
                    [-0.031, -0.02, -0.05],
                    0.004,
                    0.02,
                    MAGENTA,
                ),
                // the stem up to the bars
                tube([0.0, 0.49, 0.395], [0.0, 0.7, 0.36], 0.016, DARK),
            ];
            for s in [1.0f32, -1.0] {
                // a fork leg down to the front axle, a stay back to the rear's
                v.push(strip(
                    [s * 0.045, 0.25, 0.47],
                    [s * 0.05, ay, az],
                    0.02,
                    0.035,
                    DARK,
                ));
                v.push(strip(
                    [s * 0.03, -0.06, -0.12],
                    [s * 0.06, ay, -az],
                    0.02,
                    0.03,
                    PEARL,
                ));
            }
            v
        }
        "wheel" => {
            // its local y is the axle: an open wheel, a black tyre and a thin rim each a ring of
            // ten boxes, six spokes and the hub
            let mut v = Vec::new();
            let n = 10;
            for i in 0..n {
                let (a0, a1) = (
                    i as f32 / n as f32 * std::f32::consts::TAU,
                    (i + 1) as f32 / n as f32 * std::f32::consts::TAU,
                );
                let turn = Quat::from_rotation_y(-(a0 + a1) / 2.0);
                let chord = |r: f32| 2.0 * r * ((a1 - a0) / 2.0).sin() + 0.01;
                for (r, dims, hex) in [
                    (0.305, [0.025, 0.026], "#16161a"),
                    (0.27, [0.01, 0.016], "#a9afb6"),
                ] {
                    v.push(Vis {
                        kind: "box",
                        dims: [dims[0], dims[1], chord(r) / 2.0],
                        at: turn * Vec3::new(r, 0.0, 0.0),
                        rot: turn,
                        colour: paint(hex),
                    });
                }
            }
            for i in 0..6 {
                let turn = Quat::from_rotation_y(-(i as f32) / 6.0 * std::f32::consts::TAU);
                v.push(Vis {
                    kind: "box",
                    dims: [0.2 / 2.0, 0.003, 0.003],
                    at: turn * Vec3::new(0.06 + 0.2 / 2.0, 0.0, 0.0),
                    rot: turn,
                    colour: paint("#8e949b"),
                });
            }
            v.push(Vis {
                kind: "cyl",
                dims: [0.04, 0.06, 0.0],
                at: Vec3::ZERO,
                rot: Quat::IDENTITY,
                colour: paint(DARK),
            });
            v
        }
        "basket" => vec![
            // a smooth pod, a lamp bar across its front, its stay to the head tube
            boxed([0.0, 0.47, 0.66], [0.36, 0.22, 0.3], paint(PEARL)),
            boxed(
                [0.0, 0.52, 0.812],
                [0.3, 0.035, 0.008],
                json!({"lamp": "head", "veh": veh}),
            ),
            tube([0.0, 0.36, 0.51], [0.0, 0.42, 0.42], 0.012, DARK),
        ],
        "rack" => {
            let mut v = vec![boxed(
                [0.0, 0.385, -0.725],
                [0.16, 0.03, 0.015],
                json!({"lamp": "tail", "veh": veh}),
            )];
            for s in [1.0f32, -1.0] {
                v.push(tube(
                    [s * 0.07, 0.4, -0.68],
                    [s * 0.065, ay, -az],
                    0.008,
                    DARK,
                ));
            }
            v
        }
        _ => Vec::new(),
    }
}
