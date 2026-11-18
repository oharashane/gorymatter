//! The trash trucks (D-143; the owner: "automated trash trucks that clean the roads of gibs and
//! debris"; the sandbox plan's: "A rear hopper; a blade sweeps what's in it inside, bins and bodies
//! included, slapstick. A slider with a motor and a zone in the hopper; what's crushed is removed
//! after a while"). Their body is `vehicles/trash.toml`; their driver is `autodrive.rs`'s.
//!
//! - **Its rounds, and until it is needed** (D-168; the owner: "tire trucks and trash trucks should
//!   sleep until needed", and then: "lets keep a trash truck making its rounds"). The first truck,
//!   the front loader (`ROUNDS`), drives itself round the town's streets as every truck did
//!   (`autodrive::Goal::Patrol`) on the inputs a player gives, keeping right, slowing for corners,
//!   stopping for vehicles in its way and passing what stays; at a junction it turns toward a
//!   street with the dead lying in it, if one is on. The other, with nothing to pick up, stands in
//!   its bay at the depot, its engine off, its hand brake on, its robot at its wheel, asleep in
//!   Jolt as every parked vehicle (`sleep`). Once a second it looks for work (`trash_work`: what
//!   `mess` holds that lies on a road where a truck can line up on it); with some, its key is
//!   turned and it drives there by road (`autodrive::Goal::To`). With none left it comes home: by
//!   road to its drive, round over the open ground north of the pad (`LOOPS`) and into its bay
//!   from behind, facing the gate (`trash_errand`, `trash_park`). `Trash::roam` is every truck on
//!   its rounds, as before, for a comparison.
//! - **Picking up.** The dead lying on the road ahead of it (a zombie's remains, a severed part, a
//!   gib, a dead player's body: what `tidy.rs` clears) it drives past a lane's width to one side,
//!   stops beyond, lowers its scoop onto the road and backs up along the line the dead lie on,
//!   until they are on the scoop's plate or it has gone past where they lay; then it swings the
//!   scoop up and over the hopper's sill and packs: the hopper's floor tips up and pushes what fell
//!   in into the body. Nothing moves them but the scoop's plate, its arm and the packer (D-03).
//! - **Removed after a while.** The dead in its body or its hopper `KEEP` s fade as D-130's do, but
//!   in place, unseen in the closed body (no sinking through the floor), and their blood fades with
//!   them on every page (D-130's addition: a pool is its body's). A zombie still moving in there
//!   that long is crushed: it dies, and goes as the dead do.
//! - **A player at the wheel** drives it as any truck (the key, the gears); L lowers the scoop, and
//!   L again swings it up and packs. Out again, its driver takes over from where it stands.
//! - **Wrecked**, or stuck `STUCK` s, with nobody within `comeback::NEAR` m, a fresh one stands at
//!   its home `AGAIN` s on (the wreck goes, as the homes' do, D-113); erased, it comes back home as
//!   every erased vehicle does.
//! - **How many**: the world's `trash_trucks` (0 to 2; 0 none). They live at a depot on the open
//!   ground in the south-west outskirts, west of the first street's run south to the highway and
//!   across it from Dock Road's west end (`DEPOT`), made at the first step after everything else.
//!   A test's game makes none unless it sets `trash.on`.

use super::*;
use crate::autodrive::{Command, Driver, Goal, Roads};

/// The models' names, as their files and the game call them: the rear loader (the first, D-143)
/// and the front loader (D-143's addition).
pub(crate) const MODEL: &str = "trash";
pub(crate) const LOADER: &str = "loader";
/// The scoop's panel (its hinge has the scoop's motor) and the packer's.
pub(crate) const SCOOP: &str = "scoop";
pub(crate) const PACKER: &str = "packer";
/// The front loader's arms' hinged panel, the cross shaft (its hinge has their motor), the bucket on
/// its slide along them (D-143's second addition: drawn in as the arms lift), and the broom's core.
pub(crate) const ARMS: &str = "arm_shaft";
pub(crate) const SLIDE: &str = "bucket_back";
pub(crate) const BROOM: &str = "broom";
/// The front loader's arms (degrees): the bucket on the road, carried before it (its bucket off the
/// road in front of the bumper), and tipped over the body; the motor's torque while the bucket lies
/// on the road (N·m), and its own (`vehicles/loader.toml`).
pub(crate) const ARMS_CARRY: f32 = 20.0;
pub(crate) const ARMS_TIP: f32 = 145.0;
/// Past this (degrees) the arms swing at `ARMS_SLOW` (degrees a second), so what is in the bucket
/// slides out over its back wall into the body instead of being thrown: at 35 degrees a second all
/// the way to 125, a dead zombie flew over the body and landed 7.7 m behind the frame's middle; and
/// the bucket holds there `ARMS_HOLD` s.
const ARMS_EASE: f32 = 90.0;
const ARMS_SLOW: f32 = 20.0;
const ARMS_HOLD: f32 = 1.5;
const ARMS_SHAKE: f32 = 0.8;
const ARMS_LIGHT: f32 = 10000.0;
const ARMS_TORQUE: f32 = 90000.0;
const ARMS_SPEED: f32 = 35.0;
/// The inner arms drawn in as the arms lift (D-143's second addition): out all the way up to
/// `DRAW_FROM` degrees, in by `DRAW` m at `DRAW_TO` and over (along the slides, linearly between).
/// What is in the bucket starts to slide out at about 93 degrees (`loader_probe`: the dead at 8.4 m
/// up at 93 degrees, in the body by 105), so the arms are short before then; and not before 40,
/// where the bucket is still in front of the cab and clear of its roof.
const DRAW_FROM: f32 = 40.0;
const DRAW_TO: f32 = 88.0;
const DRAW: f32 = 4.6;
/// The slides this far (m) from where the arms' angle has them, the arms wait for them: they swing
/// at `ARMS_WAIT` degrees a second at most until the slides catch up (so the bucket is never swung
/// over the cab drawn in, nor tipped out from high up).
const DRAW_LAG: f32 = 0.3;
const ARMS_WAIT: f32 = 2.0;
/// The broom's spin with the bucket down (rad/s; its bristles' tips 0.45 m out, so 6.75 m/s, faster
/// than it is driven into what lies there at `PUSH`) and its motor's torque (N·m); the bucket
/// lifting, it turns free. Spun with the arms within `BROOM_DOWN` degrees of the road.
const BROOM_SPIN: f32 = 15.0;
const BROOM_TORQUE: f32 = 2500.0;
const BROOM_DOWN: f32 = 4.0;
/// The front loader's bucket in the chassis's frame, its arms down: its back wall's face and its
/// lip's edge along z, its half width; and how far its lip's edge is ahead of the frame's middle.
const BUCKET: [f32; 3] = [3.95, 5.25, 1.15];
pub(crate) const LIP: f32 = 5.28;
/// The front loader's panels that carry what is put in them (`carries`).
pub(crate) const LOADER_CARRIES: [&str; 26] = [
    "arm_shaft",
    "arm_l",
    "arm_r",
    "arm_l_in",
    "arm_r_in",
    "broom",
    "bristles_up",
    "bristles_down",
    "bristles_front",
    "bristles_back",
    "broom_l",
    "broom_r",
    "broom_hood",
    "broom_post_l",
    "broom_post_r",
    "arm_tube",
    "bucket_floor",
    "bucket_lip",
    "bucket_back",
    "bucket_l",
    "bucket_r",
    "body_floor",
    "body_l",
    "body_r",
    "body_front",
    "body_back",
];
/// The panels that carry what is put in: they meet flesh as any body does, not as D-93 has a
/// vehicle meet it (`dump::carries`).
pub(crate) const CARRIES: [&str; 14] = [
    "scoop",
    "scoop_plate",
    "scoop_lip",
    "scoop_l",
    "scoop_r",
    "packer",
    "hopper_pan",
    "hopper_l",
    "hopper_r",
    "body_floor",
    "body_l",
    "body_r",
    "body_front",
    "body_header",
];
/// Its paint: a municipal green.
pub(crate) const PAINT: &str = "#3f7a3c";
/// The scoop's angles (degrees): down on the road, up and shut; the packer's, up and over.
pub(crate) const SCOOP_UP: f32 = 175.0;
pub(crate) const PACK_UP: f32 = 115.0;
/// The scoop's motor while it lies on the road (N·m): enough to hold it down on its stop against
/// what it backs into, little enough that the road lifts it over a bump.
pub(crate) const SCOOP_LIGHT: f32 = 4000.0;
/// What lies in the body or the hopper this long (s) is removed.
pub(crate) const KEEP: f32 = 20.0;
/// The body and the hopper inside, in the chassis's frame (its low and high corners).
pub(crate) const ZONE: (Vec3, Vec3) = (Vec3::new(-1.15, 0.2, -4.42), Vec3::new(1.15, 2.25, -0.2));
/// The front loader's open-topped body inside (its contents may lie above its sides' tops).
pub(crate) const LOADER_ZONE: (Vec3, Vec3) =
    (Vec3::new(-1.15, 0.2, -3.6), Vec3::new(1.15, 3.0, -0.2));
/// Its speed in town (m/s) and how far right of a street's middle it keeps (m).
pub(crate) const CRUISE: f32 = 25.0 / 3.6;
pub(crate) const KEEP_RIGHT: f32 = 4.0;
/// The dead it goes for: on the road ahead of it along its way, this far at most and this far at
/// least (m), and no nearer a player than this.
pub(crate) const SEEK: f32 = 70.0;
const SEEK_LEAST: f32 = 26.0;
const LOADER_LEAST: f32 = 10.0;
const NOT_NEAR: f32 = 2.0;
/// What lies nearer a kerb than this (m) it leaves: its body cannot line up on it there (a front
/// loader sat a minute trying to reach a panel 1.5 m from the kerb).
const KERB_KEEP: f32 = 2.0;
/// What it goes for has moved this far from where it lay (m), it is lost: a piece still rolling from
/// the last go moved 2 m and the next go gave up on it in a second or two.
const LOST: f32 = 4.0;
/// Passing them, its side this far from where they lie (m); it stops with its rear axle this far
/// beyond them, and backs up to this far past them.
const PASS_BY: f32 = 3.4;
const STOP_PAST: f32 = 18.0;
const BACK_PAST: f32 = 4.0;
/// Backing up (m/s): briskly, so what lies on the road rides up the scoop's lip onto its plate
/// (backed into at 0.5 and 1.5 m/s, the dead were pushed along at its edge; at 3 m/s they went
/// onto it, `trash_lift_probe`); it stops when they have been pushed this far (m) or its edge is
/// this far past where they lay.
const BACK: f32 = 2.5;
const PUSHED: f32 = 3.0;
/// The dead lying within this of the one it goes for go with it (m).
const WITH: f32 = 2.5;
/// The spotting rule for debris (D-143's addition): still under this (m/s), this long (s), no
/// heavier than this (kg), and left alone within this of its vehicle while that is in use or
/// moving (m); moved further than `MOVED` (m) between looks, its clock starts again.
const DEBRIS_STILL: f32 = 0.3;
pub(crate) const DEBRIS_LIES: f32 = 20.0;
const DEBRIS_MOST: f32 = 700.0;
const DEBRIS_CLEAR: f32 = 10.0;
const MOVED: f32 = 0.3;
/// The most goes at the same dead (the front loader two more), and how far about where it went
/// the front loader looks for more to go at (m), on along its way (not behind it).
const TRIES: u32 = 4;
const NEAR_MORE: f32 = 15.0;
const PAST: f32 = 2.5;
/// The front loader stops this far short of them (m, its lip's edge) for its run at them, and runs
/// at them at this speed (m/s): a torn bonnet laid flat was pushed along 6.5 m at 1 m/s and went
/// into the bucket at 2.5 and 4; a bumper, 18 cm high, was pushed along at 2.5 and went in at 4
/// (`panel_push_probe`).
const RUN_UP: f32 = 9.0;
const PUSH: f32 = 4.0;
/// The front loader sweeps (D-143's second addition): its bucket down and its broom turning, it
/// drives on at `SWEEP` m/s along the line of what lies there, through everything lying within
/// `SWEEP_ACROSS` m of that line up to `SWEEP_AHEAD` m beyond the first, and lifts once `FULL`
/// pieces are in the bucket, or nothing is left ahead of it on the line, or after `SWEEP_MOST` s.
/// Lifting for each piece, a go took about 35 s: backing off, the run, the lift and back down.
const SWEEP: f32 = 2.5;
const SWEEP_AHEAD: f32 = 30.0;
const SWEEP_ACROSS: f32 = 3.0;
const FULL: usize = 4;
const SWEEP_MOST: f32 = 60.0;
/// What it goes for is on the bucket or the plate once it is this near their back (m): lifted
/// with a panel just inside the lip's edge, the front loader and the rear loader each dropped it.
const DEEP: f32 = 0.7;
/// The scoop's plate from the chassis's middle (its far edge and its near one, along z) and half
/// its width (m).
const PLATE: [f32; 3] = [-5.85, -4.5, 1.05];
/// A wrecked or stuck one is replaced at home this long after (s); stuck means this long (s).
pub(crate) const AGAIN: f32 = 60.0;
pub(crate) const STUCK: f32 = 30.0;
/// One it gave up on is left this long (s).
const LEAVE: f32 = 120.0;
/// The truck that keeps its rounds of the streets with nothing to pick up (D-168; the owner,
/// 2026-11-14: "well, i still want some activity in the city, not just a stagnant abandoned town,
/// so lets keep a trash truck making its rounds"): the first, the front loader. It is the one a
/// world with `trash_trucks` at 1 has, so any town with a trash truck has one going round; and it
/// picks up driving forward along its way, as a round goes, where the rear loader has to pass
/// what it finds, stop and back in, which is the work of a truck sent for it.
pub(crate) const ROUNDS: usize = 0;
/// On its way to a mess by road longer than this (s), it leaves that one a while (D-168).
const BOUND_MOST: f32 = 240.0;
/// A mess given up a second time is no work for any truck for twice `LEAVE`, a third time four
/// times, and so on up to this (s): a piece no truck can get (it lies against a kerb, or is
/// dragged about by its own cut parts) does not keep the trucks out of their beds. D-130's half
/// hour clears it in the end.
const FAIL_MOST: f32 = 960.0;
/// Coming home (D-168): parked once within this (m) of its bay's middle and this (the cosine) of
/// its heading; the loop round the yard into its bay taking longer than this (s), or held this
/// long on it (s), it parks where it stands.
/// Its loop home begins this far short of the gate on its drive (m), and goes by these places
/// from its bay's middle (m along the bay's facing, m across to the north, each bay's own): off
/// the drive to the north, round over the open ground north of the pad 22 to 23 m across, a turn
/// of 10 m and more, and into the bay from behind. Not the south side: lamp posts stand along it
/// 14 m south of the pad's middle.
pub(crate) const LOOP_FROM: f32 = 14.0;
pub(crate) const LOOPS: [[[f32; 2]; 7]; 2] = [
    [
        [24.0, 2.0],
        [13.0, 14.0],
        [-2.0, 22.0],
        [-16.0, 18.0],
        [-22.0, 8.0],
        [-17.0, 1.5],
        [-9.0, 0.0],
    ],
    [
        [24.0, 8.0],
        [12.0, 18.0],
        [-2.0, 23.0],
        [-15.0, 19.0],
        [-21.0, 9.0],
        [-17.0, 2.0],
        [-9.0, 0.0],
    ],
];
const HOME_NEAR: f32 = 2.5;
const HOME_FACING: f32 = 0.96;
const PARK_MOST: f32 = 90.0;
const PARK_HELD: f32 = 12.0;
/// The depot (D-143): its pad's middle (x, z), the bays' places along its west side, each truck
/// facing east to the gate, and the gate where its drive meets the first street's run south.
pub(crate) const DEPOT: [f32; 2] = [-166.0, -178.0];
pub(crate) const BAYS: [[f32; 2]; 2] = [[-170.0, -174.0], [-170.0, -182.0]];
pub(crate) const BAY_HEADING: f32 = 90.0;
const GATE_X: f32 = -148.0;

/// What a truck is doing.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Job {
    /// Round the streets, looking for the dead on the road ahead.
    Patrol,
    /// Driving past the dead to stop beyond them.
    Pass(Target),
    /// The scoop going down.
    Lower(Target),
    /// Backing up onto them.
    Back(Target),
    /// The scoop up, then the packer: the dead in (or not).
    Cycle(Option<Target>),
    /// Driving to its driver's goal as told (a scene's, a test's): no looking for the dead.
    #[cfg_attr(not(test), allow(dead_code))]
    Told,
    /// Nothing to pick up (D-168): from the depot's gate round the yard into its bay.
    Park,
    /// At home in its bay, off, its hand brake on, until there is something to pick up.
    Wait,
}

/// The dead it goes for: the body (its reference part), where it lay, the street's way the truck
/// goes, and the bodies lying with it (they fit on the scoop too).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Target {
    pub(crate) body: BodyId,
    pub(crate) at: Vec3,
    pub(crate) way: Vec3,
    pub(crate) with: Vec<BodyId>,
    pub(crate) since: u64,
    /// Goes at it so far (it goes again, up to `TRIES`, while some of them still lie there).
    pub(crate) tries: u32,
}

/// The scoop and the packer between them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Arm {
    /// Up and shut, the packer down.
    Stowed,
    /// Going down, or down on the road.
    Down,
    /// Swinging up (since the tick), then the packer up, then down.
    Lifting(u64),
    PackUp(u64),
    PackDown(u64),
}

pub(crate) struct Truck {
    /// Its home (an index into the town's homes) and its vehicle's slot (none until made).
    pub(crate) home: usize,
    pub(crate) slot: Option<usize>,
    pub(crate) driver: Driver,
    pub(crate) job: Job,
    pub(crate) arm: Arm,
    /// Someone at its wheel last tick.
    pub(crate) manned: bool,
    /// The tick it was first found wrecked or stuck.
    pub(crate) bad: Option<u64>,
    /// The dead it gave up on, and when.
    pub(crate) left: Vec<(BodyId, u64)>,
    /// What it has taken in, and fresh ones made at home.
    pub(crate) taken: u32,
    pub(crate) fresh: u32,
    /// The mess it is on its way to by road (D-168): its body, where it lay, since when.
    pub(crate) bound: Option<(BodyId, Vec3, u64)>,
    /// Whether it keeps its rounds of the streets with nothing to pick up, as every truck did
    /// before D-168 (the owner: "lets keep a trash truck making its rounds"): the first truck, the
    /// front loader. The others wait in their bays.
    pub(crate) rounds: bool,
}

/// A piece of debris on the road as the spotting rule found it: its body, where it lay still and
/// since when, and whether a truck may take it now.
pub(crate) struct Debris {
    pub(crate) body: BodyId,
    pub(crate) at: Vec3,
    pub(crate) since: u64,
    pub(crate) ready: bool,
}

/// What a truck has taken in, for `trash_dispose`.
pub(crate) enum Contents {
    Dead(h::Body),
    Debris(BodyId),
}

/// What the trash trucks keep.
#[derive(Default)]
pub(crate) struct Trash {
    /// Whether the game makes them at all: a server does; a test's game only if it sets this.
    pub(crate) on: bool,
    pub(crate) trucks: Vec<Truck>,
    pub(crate) roads: Roads,
    /// The dead inside a truck and how long they have lain there (s), by their reference part.
    pub(crate) inside: Vec<(BodyId, f32)>,
    /// The debris on the roads (`spot_debris`), and debris fading out: its object and the tick it
    /// goes.
    pub(crate) debris: Vec<Debris>,
    pub(crate) leaving: Vec<(usize, u64)>,
    /// Removed so far, and zombies crushed.
    pub(crate) removed: u32,
    pub(crate) crushed: u32,
    /// As before D-168 (for a comparison): with nothing to pick up every truck goes round the
    /// streets looking, and none goes home.
    pub(crate) roam: bool,
    /// The mess the trucks could not get (D-168), by its body: how many times one gave it up, and
    /// the tick until which none goes out for it again (`trash_failed`).
    pub(crate) fails: std::collections::HashMap<BodyId, (u32, u64)>,
}

impl Trash {
    /// A severed piece made one solid body (`solid.rs`, D-168's additions): what the trucks keep of
    /// it by any of its old parts (the dead they go for or lie with, give up on or are bound for,
    /// those inside, those failed) kept by the new body, so a truck on its way to a piece, or with
    /// it in its hopper, goes on with it as it was.
    pub(crate) fn same_body(&mut self, old: &[BodyId], new: BodyId) {
        let swap = |b: &mut BodyId| {
            if old.contains(b) {
                *b = new;
            }
        };
        for t in self.trucks.iter_mut() {
            match &mut t.job {
                Job::Pass(x) | Job::Lower(x) | Job::Back(x) | Job::Cycle(Some(x)) => {
                    swap(&mut x.body);
                    x.with.iter_mut().for_each(swap);
                    x.with.dedup();
                }
                _ => {}
            }
            t.left.iter_mut().for_each(|l| swap(&mut l.0));
            if let Some(b) = t.bound.as_mut() {
                swap(&mut b.0);
            }
        }
        self.inside.iter_mut().for_each(|i| swap(&mut i.0));
        let failed: Vec<BodyId> = self
            .fails
            .keys()
            .copied()
            .filter(|b| old.contains(b))
            .collect();
        for b in failed {
            if let Some(f) = self.fails.remove(&b) {
                self.fails.insert(new, f);
            }
        }
    }
}

/// Whether panel `id` of `model` carries what is put in it: the trash truck's scoop, hopper and
/// body.
pub(crate) fn carries(model: &str, id: &str) -> bool {
    (model == MODEL && CARRIES.contains(&id)) || (model == LOADER && LOADER_CARRIES.contains(&id))
}

/// Whether `model` is a trash truck's, either kind.
pub(crate) fn is_truck(model: &str) -> bool {
    model == MODEL || model == LOADER
}

/// A body's first part that is not cut off (a cut part is a sensor, D-55): where it lies.
pub(crate) fn ref_part(b: &h::Body) -> BodyId {
    b.parts
        .iter()
        .zip(b.spec.parts.iter())
        .find(|(_, s)| !s.cut)
        .map_or(b.parts[0], |(&p, _)| p)
}

/// The roads the trucks know: the town's streets, and a spur from its south-west junction down the
/// first street's run south to the depot's drive, along it to the gate and into the depot.
pub(crate) fn roads(c: &city::City) -> Roads {
    let mut r = Roads::town(c);
    if c.streets.len() < 2 {
        return r;
    }
    let x0 = c.streets[0];
    let [dx, dz] = DEPOT;
    r.spur(
        0,
        &[
            Vec3::new(x0, 0.0, dz),
            Vec3::new(GATE_X, 0.0, dz),
            Vec3::new(dx, 0.0, dz),
        ],
        6.0,
    );
    // (the first street's own half, down to the drive)
    let e = r.edges.len() - 3;
    r.half[e] = city::STREET / 2.0;
    r
}

impl Game {
    /// The trash trucks' world setting: how many (D-143), none in a test's game that did not ask.
    pub(crate) fn trash_wanted(&self) -> usize {
        if !self.trash.on
            || self
                .city
                .homes
                .iter()
                .all(|h| h.kind != city::HomeKind::Trash)
        {
            return 0;
        }
        (self.settings.n(settings::K::TrashTrucks) as usize).min(BAYS.len())
    }

    /// The depot's paint (drawn, never a body) and the trucks the setting asks for, at the first
    /// step after everything else: every body made before is made as it was.
    pub(crate) fn make_trash(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if !self.trash.on {
            return Ok(());
        }
        self.trash.roads = roads(&self.city);
        let homes: Vec<usize> = (0..self.city.homes.len())
            .filter(|&i| self.city.homes[i].kind == city::HomeKind::Trash)
            .collect();
        if homes.is_empty() {
            return Ok(());
        }
        self.make_depot();
        for (n, &i) in homes.iter().enumerate() {
            self.trash.trucks.push(Truck {
                home: i,
                slot: None,
                driver: Driver::new(Goal::Patrol, CRUISE, KEEP_RIGHT, 7 + n as u32),
                job: Job::Patrol,
                arm: Arm::Stowed,
                manned: false,
                bad: None,
                left: Vec::new(),
                taken: 0,
                fresh: 0,
                bound: None,
                rounds: n == ROUNDS,
            });
        }
        for n in 0..self.trash_wanted() {
            self.make_truck(n)?;
        }
        Ok(())
    }

    /// Truck `n` made at its home (in its slot if it had one), running, in first, its scoop going
    /// up to shut the hopper; its home watched for an erased one.
    pub(crate) fn make_truck(&mut self, n: usize) -> Result<(), Box<dyn std::error::Error>> {
        let h = self.city.homes[self.trash.trucks[n].home].clone();
        let slot = self.trash.trucks[n].slot.unwrap_or(self.vehs.len());
        if slot < self.vehs.len() && self.standing(slot) {
            self.despawn_vehicle(slot);
        }
        let slot = self.lot_vehicle(&h.bay(), slot)?;
        let at = Vec3::from(h.at);
        let floor = self.floor_at(at.x, at.z, at.y + 1.5);
        if self.homes.len() <= slot {
            self.homes.resize(slot + 1, None);
        }
        self.homes[slot] = Some((at.with_y(floor), h.heading));
        self.truck_ready(n, slot);
        println!(
            "play: a trash truck at its depot at ({:.0}, {:.0}), slot {slot}",
            at.x, at.z
        );
        Ok(())
    }

    /// Truck `n` set down at `at` facing `heading` (degrees), running, its scoop going up, its
    /// driver planning afresh from there (for a scene or a test): its slot.
    pub(crate) fn place_truck(
        &mut self,
        n: usize,
        at: Vec3,
        heading: f32,
    ) -> Result<usize, Box<dyn std::error::Error>> {
        let slot = self.trash.trucks[n].slot.unwrap_or(self.vehs.len());
        if slot < self.vehs.len() && self.standing(slot) {
            self.despawn_vehicle(slot);
        }
        let model = self.city.homes[self.trash.trucks[n].home].model;
        let mut file =
            vehicle::load(&self.root.join(vehicle::model_path(model))).map_err(|e| e.join("; "))?;
        tune(&mut file);
        let floor = self.floor_at(at.x, at.z, at.y + 3.0);
        let slot = self.spawn_vehicle(
            model,
            file,
            slot as u32 + 1,
            at.with_y(floor),
            heading,
            false,
            crate::fastcars::paint_of(model),
        )?;
        self.truck_ready(n, slot);
        Ok(slot)
    }

    /// Truck `n` in `slot`: running, in first, its patrol planned from where it stands, its scoop
    /// going up (it is built down on the road).
    fn truck_ready(&mut self, n: usize, slot: usize) {
        let v = &mut self.vehs[slot];
        v.ign.run = ignition::Run::On;
        v.ign.parked = false;
        self.set_gear(slot, 1);
        self.rouse(slot);
        let t = &mut self.trash.trucks[n];
        t.slot = Some(slot);
        t.job = Job::Patrol;
        t.bad = None;
        t.manned = false;
        t.driver.set(Goal::Patrol);
        t.driver.replan();
        // (a robot at its wheel, D-154)
        self.give_robot(slot);
        // (the front loader's bucket up to carry; the rear loader's scoop up and shut, the packer
        // after)
        if self.vehs[slot].model == LOADER {
            self.loader_aim(slot, ARMS_CARRY, ARMS_TORQUE);
            self.trash.trucks[n].arm = Arm::PackDown(self.tick);
        } else {
            self.trash_arm(n, false);
        }
    }

    /// The depot's yard, drawn and never a body (as the helicopter's pad, D-134): a concrete pad,
    /// the bays' lines, a kerb's stripe round it, and its drive out to the first street's run south.
    fn make_depot(&mut self) {
        let [dx, dz] = DEPOT;
        let floor = self.floor_at(dx, dz, 2.0);
        let flat = |x: f32, z: f32, hx: f32, hz: f32, y: f32, colour: Value| Vis {
            kind: "box",
            dims: [hx, 0.01, hz],
            at: Vec3::new(x - dx, y, z - dz),
            rot: Quat::IDENTITY,
            colour,
        };
        let concrete = json!({"hex": "#6d6b66"});
        let white = json!({"hex": "#e4e2da"});
        let yellow = json!({"hex": "#d6b02a"});
        let x0 = self.city.streets.first().copied().unwrap_or(-123.0) - city::STREET / 2.0;
        let mut parts = vec![
            flat(dx, dz, 14.0, 10.0, 0.04, concrete.clone()),
            // (the drive to the street, 10 m wide)
            flat(
                (dx + 14.0 + x0) / 2.0,
                dz,
                (x0 - dx - 14.0) / 2.0,
                5.0,
                0.035,
                json!({"hex": "#45443f"}),
            ),
        ];
        for [bx, bz] in BAYS {
            for s in [-1.0, 1.0] {
                parts.push(flat(bx, bz + s * 1.9, 6.0, 0.08, 0.05, white.clone()));
            }
            parts.push(flat(bx - 6.0, bz, 0.08, 1.9, 0.05, white.clone()));
        }
        for s in [-1.0f32, 1.0] {
            parts.push(flat(dx, dz + s * 9.8, 14.0, 0.15, 0.05, yellow.clone()));
            parts.push(flat(
                dx - 13.8,
                dz + s * 5.0,
                0.15,
                5.0,
                0.05,
                yellow.clone(),
            ));
        }
        let id = self.add_obj(None, None, parts);
        self.objs[id].fixed = Some((Vec3::new(dx, floor, dz), Quat::IDENTITY));
        self.objs[id].mat = "concrete";
    }

    /// Truck `n`'s scoop down (`down`) onto the road, light, or up: up runs the packer after. The
    /// front loader's bucket down onto the road, or up and over to tip, and back to carry.
    pub(crate) fn trash_arm(&mut self, n: usize, down: bool) {
        let Some(slot) = self.trash.trucks[n].slot else {
            return;
        };
        let tick = self.tick;
        if self.vehs[slot].model == LOADER {
            if down {
                self.loader_aim(slot, 0.0, ARMS_LIGHT);
            } else {
                self.loader_aim(slot, ARMS_TIP, ARMS_TORQUE);
            }
            self.trash.trucks[n].arm = if down { Arm::Down } else { Arm::Lifting(tick) };
            self.wake_vehicle(slot);
            return;
        }
        if let Some(s) = self.vehs[slot].built.powered(SCOOP) {
            if down {
                s.motor.torque = SCOOP_LIGHT;
                s.aim(0.0);
            } else {
                s.motor.torque = scoop_torque();
                s.aim(SCOOP_UP.to_radians());
            }
        }
        if let Some(p) = self.vehs[slot].built.powered(PACKER) {
            p.aim(0.0);
        }
        self.trash.trucks[n].arm = if down { Arm::Down } else { Arm::Lifting(tick) };
        self.wake_vehicle(slot);
    }

    /// The front loader in `slot`'s arms aimed at `angle` (degrees) with `torque` (N·m).
    pub(crate) fn loader_aim(&mut self, slot: usize, angle: f32, torque: f32) {
        if let Some(a) = self.vehs[slot].built.powered(ARMS) {
            a.motor.torque = torque;
            a.aim(angle.to_radians());
        }
    }

    /// The front loader in `slot`'s arms' angle (degrees), if they still hang.
    pub(crate) fn loader_arms(&mut self, slot: usize) -> Option<f32> {
        self.trash_angle(slot, ARMS)
    }

    /// Where the arms' angle (degrees) has the bucket's slide (m along the arms, negative drawn in).
    pub(crate) fn drawn(angle: f32) -> f32 {
        -DRAW * ((angle - DRAW_FROM) / (DRAW_TO - DRAW_FROM)).clamp(0.0, 1.0)
    }

    /// Each tick, every front loader's (a patrol's or not): its slide aimed where its arms' angle
    /// has them, its arms' speed (up quickly, over slowly, and waiting for the slides), and its
    /// broom spun with the bucket down on the road, braked otherwise (D-143's second addition).
    pub(crate) fn loader_tend(&mut self) {
        for slot in 0..self.vehs.len() {
            if self.vehs[slot].model != LOADER || !self.standing(slot) {
                continue;
            }
            let Some(angle) = self.loader_arms(slot) else {
                continue;
            };
            let want = Game::drawn(angle);
            let world = &self.world;
            let mut lag = 0.0f32;
            if let Some(sl) = self.vehs[slot].built.slide(SLIDE) {
                sl.aim(want);
                if let Some(at) = sl.at(world) {
                    lag = (at - want).abs();
                }
            }
            let mut goal = angle;
            if let Some(a) = self.vehs[slot].built.powered(ARMS) {
                goal = a.target().map_or(angle, f32::to_degrees);
                let up = goal > angle;
                let speed = if up && angle > ARMS_EASE {
                    ARMS_SLOW
                } else {
                    ARMS_SPEED
                };
                a.motor.speed = if lag > DRAW_LAG {
                    speed.min(ARMS_WAIT)
                } else {
                    speed
                };
            }
            let down = goal < BROOM_DOWN && angle < BROOM_DOWN;
            // (lifting, it turns free: braked, its bristles held a dead zombie's legs against the
            // lip and it hung in the tipped bucket)
            if let Some(b) = self.vehs[slot].built.powered(BROOM) {
                if down && b.spinning() != Some((BROOM_SPIN, BROOM_TORQUE)) {
                    b.spin(BROOM_SPIN, BROOM_TORQUE);
                    self.wake_vehicle(slot);
                } else if !down && (b.spinning().is_some() || b.target().is_some()) {
                    b.free();
                    self.wake_vehicle(slot);
                }
            }
        }
    }

    /// The wrecks the front loader in `slot` shoves out of its way going at the mess (their chassis
    /// and the panels still on them): wrecked (a blown-up car is one for good), no one in them or
    /// on them, not a truck.
    fn pushable_wrecks(&self, slot: usize) -> Vec<BodyId> {
        (0..self.vehs.len())
            .filter(|&k| {
                k != slot
                    && !is_truck(self.vehs[k].model)
                    && self.standing(k)
                    && self.wrecked(k)
                    && !self.occupied(k)
            })
            .flat_map(|k| {
                let b = &self.vehs[k].built;
                std::iter::once(b.chassis).chain(
                    b.panels
                        .iter()
                        .filter(|p| p.weld.is_some())
                        .map(|p| p.body)
                        .collect::<Vec<_>>(),
                )
            })
            .collect()
    }

    /// Whether `b` lies in the front loader in `slot`'s bucket, its arms down (on its floor, its
    /// lip or under its broom).
    pub(crate) fn in_bucket(&self, slot: usize, b: BodyId) -> bool {
        let Some((pos, rot)) = pose(&self.world, self.vehs[slot].built.chassis) else {
            return false;
        };
        let q = rot.inverse() * (self.body_at(b) - pos);
        q.z > BUCKET[0] - 0.1 && q.z < LIP + 0.3 && q.x.abs() < BUCKET[2] + 0.1 && q.y < 0.3
    }

    /// How many of the mess lie in the front loader in `slot`'s bucket, wherever its arms are (in
    /// the frame of its back wall: in front of it, between its sides, within its floor's reach).
    pub(crate) fn bucket_holds(&self, slot: usize) -> usize {
        let Some(back) = self.vehs[slot]
            .built
            .panels
            .iter()
            .find(|p| p.id == SLIDE && p.weld.is_some())
        else {
            return 0;
        };
        let Some((bp, br)) = pose(&self.world, back.body) else {
            return 0;
        };
        let inv = br.inverse();
        self.mess()
            .into_iter()
            .filter(|&b| {
                let q = inv * (self.body_at(b) - bp);
                q.z > -0.1 && q.z < 1.6 && q.x.abs() < 1.3 && q.y > -0.8 && q.y < 0.9
            })
            .count()
    }

    /// The front loader's sweep for `t` (D-143's second addition): its rear axle's line onto `t`'s
    /// line short of it, then through each piece lying within `SWEEP_ACROSS` of that line up to
    /// `SWEEP_AHEAD` beyond it, in order along it, each passed with the bucket's lip over it, and
    /// on past the last; and those pieces.
    fn sweep_line(
        &self,
        n: usize,
        slot: usize,
        t: &Target,
        rear_axle: Vec3,
        lip_ahead: f32,
    ) -> (Vec<Vec3>, Vec<BodyId>) {
        let side = autodrive::right_of(t.way);
        let mut on: Vec<(f32, BodyId, Vec3)> = self
            .mess()
            .into_iter()
            .filter(|&b| b != t.body)
            .filter_map(|b| {
                let at = self.body_at(b);
                let rel = (at - t.at).with_y(0.0);
                let along = rel.dot(t.way);
                ((-1.0..SWEEP_AHEAD).contains(&along)
                    && rel.dot(side).abs() < SWEEP_ACROSS
                    && !self.in_any_truck(at)
                    && self.trash_reachable(at)
                    && !self.trash.trucks[n].left.iter().any(|(l, _)| *l == b))
                .then_some((along, b, at))
            })
            .collect();
        on.sort_by(|a, b| a.0.total_cmp(&b.0));
        let _ = slot;
        let mut points = vec![rear_axle, t.at - t.way * (lip_ahead + 6.0)];
        // (each piece's place across, eased: the rear axle's line a piece's, set back by the lip's
        // reach, the line no more than a metre across in 4 m along)
        let mut last = (0.0f32, 0.0f32);
        let mut put = f32::MIN;
        for &(along, _, at) in std::iter::once(&(0.0, t.body, t.at)).chain(on.iter()) {
            let across = (at - t.at).with_y(0.0).dot(side);
            let room = ((along - last.0) / 4.0).max(0.25);
            let across = last.1 + (across - last.1).clamp(-room, room);
            last = (along, across);
            // (pieces lying together, one point for them)
            if along - put >= 1.5 {
                points.push(t.at + t.way * (along - lip_ahead) + side * across);
                put = along;
            }
        }
        points.push(t.at + t.way * (last.0 - lip_ahead + PAST + 4.0) + side * last.1);
        (points, on.into_iter().map(|(_, b, _)| b).collect())
    }

    /// A hinge's angle on truck slot `slot` (degrees), if it still hangs.
    pub(crate) fn trash_angle(&mut self, slot: usize, panel: &str) -> Option<f32> {
        let world = &self.world;
        self.vehs[slot]
            .built
            .powered(panel)
            .and_then(|b| b.angle(world))
            .map(f32::to_degrees)
    }

    /// The scoop and the packer each tick: up, then the packer up and down again.
    fn arm_tick(&mut self, n: usize) {
        let Some(slot) = self.trash.trucks[n].slot else {
            return;
        };
        let tick = self.tick;
        let secs = |t0: u64| (tick - t0) as f32 * DT;
        if self.vehs[slot].model == LOADER {
            let arms = self.loader_arms(slot);
            match self.trash.trucks[n].arm {
                // (up quickly, over slowly, drawn in as they go, `loader_tend`; held while what is
                // in the bucket slides out)
                Arm::Lifting(t0) => {
                    let angle = arms.unwrap_or(ARMS_TIP);
                    if angle > ARMS_TIP - 2.0 || secs(t0) > 20.0 {
                        self.trash.trucks[n].arm = Arm::PackUp(tick);
                    }
                }
                // (held until the bucket is empty, at least `ARMS_HOLD` s, at most 6 s: drawn in
                // and tipped slowly, a dead zombie lay on the back wall a second or two before it
                // slid off)
                // (still holding something, it shakes the bucket: down 15 degrees and back up,
                // each `ARMS_SHAKE` s)
                Arm::PackUp(t0) => {
                    let held = self.bucket_holds(slot);
                    if secs(t0) > ARMS_HOLD && held > 0 && secs(t0) <= 7.0 {
                        let k = ((secs(t0) - ARMS_HOLD) / ARMS_SHAKE) as u32;
                        let to = if k % 2 == 0 {
                            ARMS_TIP - 15.0
                        } else {
                            ARMS_TIP
                        };
                        if let Some(a) = self.vehs[slot].built.powered(ARMS) {
                            a.aim(to.to_radians());
                        }
                    }
                    if (secs(t0) > ARMS_HOLD && held == 0) || secs(t0) > 7.0 {
                        self.loader_aim(slot, ARMS_CARRY, ARMS_TORQUE);
                        self.trash.trucks[n].arm = Arm::PackDown(tick);
                        self.wake_vehicle(slot);
                    }
                }
                // (back down to carry)
                Arm::PackDown(t0) => {
                    if arms.is_none_or(|a| (a - ARMS_CARRY).abs() < 3.0) || secs(t0) > 12.0 {
                        self.trash.trucks[n].arm = Arm::Stowed;
                    }
                }
                Arm::Stowed | Arm::Down => {}
            }
            return;
        }
        let scoop = self.trash_angle(slot, SCOOP);
        let pack = self.trash_angle(slot, PACKER);
        match self.trash.trucks[n].arm {
            Arm::Lifting(t0) => {
                // (up and a second for what is in it to slide off, or longer than it takes)
                let up = scoop.is_none_or(|a| a > SCOOP_UP - 5.0);
                if (up && secs(t0) > 1.0 && self.trash_settled(t0, slot)) || secs(t0) > 9.0 {
                    if let Some(p) = self.vehs[slot].built.powered(PACKER) {
                        p.aim(PACK_UP.to_radians());
                    }
                    self.trash.trucks[n].arm = Arm::PackUp(tick);
                    self.wake_vehicle(slot);
                }
            }
            Arm::PackUp(t0) => {
                if pack.is_none_or(|a| a > PACK_UP - 5.0) || secs(t0) > 4.0 {
                    if let Some(p) = self.vehs[slot].built.powered(PACKER) {
                        p.aim(0.0);
                    }
                    self.trash.trucks[n].arm = Arm::PackDown(tick);
                }
            }
            Arm::PackDown(t0) => {
                if pack.is_none_or(|a| a < 3.0) || secs(t0) > 4.0 {
                    self.trash.trucks[n].arm = Arm::Stowed;
                }
            }
            Arm::Stowed | Arm::Down => {}
        }
    }

    /// Whether the scoop has stood up long enough for what it lifted to slide off (1 s at the
    /// top).
    fn trash_settled(&self, t0: u64, _slot: usize) -> bool {
        // (it takes about 4 s to swing up at its 45 degrees a second)
        (self.tick - t0) as f32 * DT > SCOOP_UP / scoop_speed() + 1.0
    }

    /// L at the wheel of trash truck `slot` (player `k`): the scoop down, or up and packing.
    pub(crate) fn trash_key(&mut self, k: usize, slot: usize) {
        let Some(n) = self.trash.trucks.iter().position(|t| t.slot == Some(slot)) else {
            // (one not of the patrol's: a scene's)
            let down = self.vehs[slot]
                .built
                .powered(ARMS)
                .is_some_and(|a| a.target().is_some_and(|t| t > 0.1));
            if self.vehs[slot].model == LOADER {
                if down {
                    self.loader_aim(slot, 0.0, ARMS_LIGHT);
                } else {
                    self.loader_aim(slot, ARMS_CARRY, ARMS_TORQUE);
                }
            }
            if let Some(s) = self.vehs[slot].built.powered(SCOOP) {
                let down = s.target().is_some_and(|t| t > 1.0);
                s.motor.torque = if down { SCOOP_LIGHT } else { scoop_torque() };
                s.aim(if down { 0.0 } else { SCOOP_UP.to_radians() });
            }
            self.wake_vehicle(slot);
            return;
        };
        let down = !matches!(self.trash.trucks[n].arm, Arm::Down);
        self.trash_arm(n, down);
        println!(
            "play: player {} {} a trash truck's {}",
            self.players[k].id,
            if down { "lowered" } else { "raised" },
            if self.vehs[slot].model == LOADER {
                "bucket"
            } else {
                "scoop"
            }
        );
    }

    /// Each tick: the setting's trucks made or let go, each truck's arm, its job and its driver's
    /// inputs for `engines_before`, and the dead inside removed after a while.
    pub(crate) fn trash_tick(&mut self) {
        self.loader_tend();
        if !self.trash.on || self.trash.trucks.is_empty() {
            return;
        }
        if self.tick % 60 == 0 {
            self.trash_count();
        }
        for n in 0..self.trash.trucks.len() {
            let Some(slot) = self.trash.trucks[n].slot else {
                continue;
            };
            if !self.standing(slot) || !is_truck(self.vehs[slot].model) {
                self.trash_gone(n);
                continue;
            }
            self.arm_tick(n);
            // (taken over by a robot in termination, D-191: driven by `police.rs` meanwhile)
            if self.police.hijacked(slot) {
                continue;
            }
            if self.wrecked(slot) || self.vehs[slot].burning {
                self.trash_bad(n, slot);
                continue;
            }
            if self.vehs[slot].driver.is_some() {
                let t = &mut self.trash.trucks[n];
                t.manned = true;
                t.bad = None;
                if !matches!(t.job, Job::Patrol) {
                    t.job = Job::Patrol;
                }
                continue;
            }
            if self.trash.trucks[n].manned {
                // handed back: on from where it stands, its scoop up and packed first
                let t = &mut self.trash.trucks[n];
                t.manned = false;
                t.driver.set(Goal::Patrol);
                t.driver.replan();
                if t.arm == Arm::Down {
                    self.trash_arm(n, false);
                    self.trash.trucks[n].job = Job::Cycle(None);
                }
                // (left switched off: its key turned again, D-96)
                let v = &mut self.vehs[slot];
                v.ign.parked = false;
            }
            self.trash_job(n, slot);
            if self.trash.trucks[n].driver.stuck > STUCK {
                self.trash_bad(n, slot);
            } else {
                self.trash.trucks[n].bad = None;
            }
        }
        if self.tick % 60 == 0 {
            self.spot_debris();
        }
        if self.tick % 30 == 0 {
            self.trash_inside();
        }
        self.trash_leave();
    }

    /// The setting's number of trucks: one made at its home when wanted (its place clear), the
    /// last let go when not (nobody in it, nobody near it).
    fn trash_count(&mut self) {
        let want = self.trash_wanted();
        for n in 0..self.trash.trucks.len() {
            let out = self.trash.trucks[n].slot.is_some_and(|s| self.standing(s));
            if n < want && !out && self.trash.trucks[n].bad.is_none() {
                if self.bay_clear(n)
                    && let Err(e) = self.make_truck(n)
                {
                    eprintln!("play: a trash truck: {e}");
                }
            } else if n >= want
                && out
                && let Some(s) = self.trash.trucks[n].slot
                && !self.occupied(s)
                && !self.near_player(s, comeback::NEAR)
            {
                self.despawn_vehicle(s);
                println!("play: a trash truck taken off the streets (trash_trucks {want})");
            }
        }
    }

    /// Whether truck `n`'s bay is clear of vehicles and players.
    fn bay_clear(&self, n: usize) -> bool {
        let at = Vec3::from(self.city.homes[self.trash.trucks[n].home].at);
        let cars = self.vehs.iter().enumerate().all(|(k, v)| {
            Some(k) == self.trash.trucks[n].slot
                || pose(&self.world, v.built.chassis)
                    .is_none_or(|(p, _)| (p - at).with_y(0.0).length() > 6.0)
        });
        let people = self.players.iter().all(|p| {
            p.character
                .and_then(|c| self.world.character(c).ok())
                .is_none_or(|c| (Vec3::from(c.position()) - at).with_y(0.0).length() > 6.0)
        });
        cars && people
    }

    /// Whether a player is within `r` m of vehicle `slot`.
    fn near_player(&self, slot: usize, r: f32) -> bool {
        let at = self.body_at(self.vehs[slot].built.chassis);
        self.players.iter().any(|p| {
            p.character
                .and_then(|c| self.world.character(c).ok())
                .is_some_and(|c| Vec3::from(c.position()).distance(at) < r)
        })
    }

    /// Truck `n` wrecked or stuck: `AGAIN` s on, with nobody in it or near it, the wreck goes and a
    /// fresh one stands at home (its place clear).
    fn trash_bad(&mut self, n: usize, slot: usize) {
        let tick = self.tick;
        let since = *self.trash.trucks[n].bad.get_or_insert(tick);
        if (tick - since) as f32 * DT < AGAIN
            || self.occupied(slot)
            || self.near_player(slot, comeback::NEAR)
            || !self.bay_clear(n)
        {
            return;
        }
        println!("play: a trash truck wrecked or stuck: a fresh one at its depot");
        self.trash.trucks[n].fresh += 1;
        if let Err(e) = self.make_truck(n) {
            eprintln!("play: a fresh trash truck: {e}");
        }
    }

    /// Truck `n`'s vehicle gone (cleared as a wreck, D-130): a fresh one at home when its place is
    /// clear and the setting still wants it; erased, it comes back as every erased vehicle does.
    fn trash_gone(&mut self, n: usize) {
        let Some(slot) = self.trash.trucks[n].slot else {
            return;
        };
        if self.gone.iter().any(|g| g.slot == slot) || n >= self.trash_wanted() {
            return;
        }
        if self.bay_clear(n) {
            self.trash.trucks[n].fresh += 1;
            if let Err(e) = self.make_truck(n) {
                eprintln!("play: a fresh trash truck: {e}");
            }
        }
    }

    /// Truck `n`'s job this tick, and its driver's inputs.
    fn trash_job(&mut self, n: usize, slot: usize) {
        let tick = self.tick;
        let job = self.trash.trucks[n].job.clone();
        let (pos, rot) = pose(&self.world, self.vehs[slot].built.chassis).unwrap_or_default();
        let f = (rot * Vec3::Z).with_y(0.0).normalize_or_zero();
        let rear_z =
            -self.vehs[slot].file.wheels.wheelbase / 2.0 + self.vehs[slot].file.wheels.offset;
        let rear_axle = pos + f * rear_z;
        // (the front loader drives into what it picks up; its bucket's lip this far ahead of its
        // rear axle)
        let front = self.vehs[slot].model == LOADER;
        let lip_ahead = LIP - rear_z;
        match job {
            Job::Patrol => {
                self.trash.trucks[n].driver.ignore.clear();
                self.trash.trucks[n].driver.through_dead = false;
                if self.trash.roam || self.trash.trucks[n].rounds {
                    self.trash.trucks[n].driver.set(Goal::Patrol);
                } else if !self.trash_errand(n, slot) {
                    // (parked at home, or on the loop into its bay: no looking)
                    return self.trash_drive(n, slot);
                }
                if tick % 30 == (n as u64 * 7) % 30
                    && let Some(t) = self.trash_seek(n, slot)
                {
                    let side = autodrive::right_of(t.way);
                    // (past them on the side with more road: toward the street's middle)
                    let across = self.trash.roads.on_road(t.at).map_or(0.0, |(e, _, c)| {
                        let [a, b] = self.trash.roads.edges[e];
                        let u = (self.trash.roads.nodes[b] - self.trash.roads.nodes[a])
                            .with_y(0.0)
                            .normalize_or_zero();
                        if u.dot(t.way) > 0.0 { c } else { -c }
                    });
                    let off = if across > -2.0 { -PASS_BY } else { PASS_BY };
                    let stop = t.at - t.way * (lip_ahead + RUN_UP);
                    let behind = front && (stop - rear_axle).with_y(0.0).dot(f) < 2.0;
                    let points = if behind {
                        // (near: backing off along its way for a run at them)
                        vec![rear_axle, stop]
                    } else if front {
                        // (the front loader onto their line, stopping with its bucket's lip short
                        // of them)
                        vec![rear_axle, t.at - t.way * (lip_ahead + RUN_UP + 8.0), stop]
                    } else {
                        vec![
                            rear_axle,
                            t.at + t.way * -10.0 + side * off,
                            t.at + t.way * STOP_PAST + side * off,
                        ]
                    };
                    let d = &mut self.trash.trucks[n].driver;
                    d.ignore = std::iter::once(t.body)
                        .chain(t.with.iter().copied())
                        .collect();
                    d.set(Goal::Follow {
                        points,
                        reverse: behind,
                    });
                    println!(
                        "play: a {} going for the mess at ({:.1}, {:.1})",
                        self.vehs[slot].file.name, t.at.x, t.at.z
                    );
                    // (its look has it from here: no longer on its way to it by road)
                    self.trash.trucks[n].bound = None;
                    self.trash.trucks[n].job = Job::Pass(t);
                }
            }
            Job::Pass(t) => {
                // (its scoop down once it is there and its last packing done)
                if self.trash.trucks[n].driver.arrived && self.trash.trucks[n].arm == Arm::Stowed {
                    if std::env::var_os("TRASH_TRACE").is_some() {
                        let q = rot.inverse() * (t.at - pos);
                        println!(
                            "play: a trash truck lowers, {:.0} s on, what it goes for at ({:.2}, {:.2}) in its frame",
                            (tick - t.since) as f32 * DT,
                            q.x,
                            q.z
                        );
                    }
                    self.trash_arm(n, true);
                    self.trash.trucks[n].job = Job::Lower(Target { since: tick, ..t });
                } else if self.trash_lost(&t)
                    || (tick - t.since) as f32 * DT > if front { 15.0 } else { 30.0 }
                {
                    if std::env::var_os("TRASH_TRACE").is_some() {
                        let d = &self.trash.trucks[n].driver;
                        println!(
                            "play: a trash truck's approach ends: lost {}, {:.0} s, arrived {}, stuck {:.1} s, ahead {:?}",
                            self.trash_lost(&t),
                            (tick - t.since) as f32 * DT,
                            d.arrived,
                            d.stuck,
                            d.ahead.map(|a| (a.what, a.dist, a.at))
                        );
                    }
                    self.trash_give_up(n, &t);
                    // (the front loader on to what else lies about, if any)
                    if front && t.tries < TRIES + 2 {
                        self.trash.trucks[n].job = Job::Cycle(Some(t));
                    }
                }
            }
            Job::Lower(t) => {
                let a = if front {
                    self.loader_arms(slot)
                } else {
                    self.trash_angle(slot, SCOOP)
                }
                .unwrap_or(0.0);
                if a < 3.0 || (tick - t.since) as f32 * DT > 6.0 {
                    let (points, with) = if front {
                        // (onto their line short of them, then sweeping on through all that lies
                        // along it)
                        self.sweep_line(n, slot, &t, rear_axle, lip_ahead)
                    } else {
                        // (backing into the dead: those lying about where it goes are its work
                        // too)
                        let with: Vec<BodyId> = self
                            .mess()
                            .into_iter()
                            .filter(|&b| b != t.body && self.body_at(b).distance(t.at) < WITH)
                            .collect();
                        (
                            vec![rear_axle, t.at + t.way * 8.0, t.at - t.way * BACK_PAST],
                            with,
                        )
                    };
                    let d = &mut self.trash.trucks[n].driver;
                    d.through_dead = true;
                    d.ignore = std::iter::once(t.body)
                        .chain(with.iter().copied())
                        .collect();
                    if front {
                        d.cruise = SWEEP;
                    }
                    d.set(Goal::Follow {
                        points,
                        reverse: !front,
                    });
                    self.trash.trucks[n].job = Job::Back(Target {
                        since: tick,
                        with,
                        ..t
                    });
                }
            }
            Job::Back(t) => {
                // on the plate; or pushed along by its edge (it lay that far back), or the plate's
                // edge well past where it lay; or the line's end
                let inv = rot.inverse();
                let on = {
                    let q = inv * (self.body_at(t.body) - pos);
                    // (well on: lifted with it at the lip's edge, it fell off)
                    if front {
                        q.z > BUCKET[0] && q.z < BUCKET[0] + DEEP && q.x.abs() < BUCKET[2]
                    } else {
                        q.z > PLATE[1] - DEEP && q.z < PLATE[1] + 0.2 && q.x.abs() < PLATE[2]
                    }
                };
                let (tip, way) = if front {
                    (pos + rot * Vec3::new(0.0, 0.0, LIP), t.way)
                } else {
                    (pos + rot * Vec3::new(0.0, 0.0, PLATE[0]), -t.way)
                };
                let to_it = (tip - t.at).with_y(0.0).dot(way);
                // (the front loader pushes on further: a panel riding on its lip at speed slides in
                // after a few metres more)
                let (pushed_most, past_most) = if front {
                    (PUSHED + 3.0, PAST + 3.0)
                } else {
                    (PUSHED, PAST)
                };
                let pushed = (self.body_at(t.body) - t.at).with_y(0.0).length() > pushed_most;
                let past = to_it > past_most;
                self.trash.trucks[n].driver.back = BACK;
                // (the front loader sweeps on until its bucket is full or nothing is left ahead of
                // it on the line)
                let (on, pushed, past) = if front {
                    let all: Vec<BodyId> = std::iter::once(t.body)
                        .chain(t.with.iter().copied())
                        .filter(|&b| self.world.body(b).is_ok())
                        .collect();
                    let held = all.iter().filter(|&&b| self.in_bucket(slot, b)).count();
                    let ahead = all.iter().any(|&b| {
                        let q = inv * (self.body_at(b) - pos);
                        !self.in_bucket(slot, b)
                            && !self.in_truck(slot, self.body_at(b))
                            && q.z > BUCKET[0] - 0.5
                            && q.z < LIP + SWEEP_AHEAD + 10.0
                    });
                    // (nothing left ahead counts once it has swept a while: what lies under its
                    // nose is not ahead, and it lifted at once, again and again)
                    (
                        held >= FULL,
                        false,
                        !ahead && (tick - t.since) as f32 * DT > 4.0,
                    )
                } else {
                    (on, pushed, past)
                };
                let most = if front { SWEEP_MOST } else { 40.0 };
                let d = &self.trash.trucks[n].driver;
                let done = on || pushed || past || d.arrived || (tick - t.since) as f32 * DT > most;
                if done {
                    if std::env::var_os("TRASH_TRACE").is_some() {
                        let why = if on {
                            "on"
                        } else if pushed {
                            "pushed"
                        } else if past {
                            "past"
                        } else if d.arrived {
                            "end of its line"
                        } else {
                            "out of time"
                        };
                        let q = inv * (self.body_at(t.body) - pos);
                        println!(
                            "play: a trash truck's run ends: {why}; it lies at ({:.2}, {:.2}, {:.2}) in the truck's frame, {:.2} m from where it lay",
                            q.x,
                            q.y,
                            q.z,
                            (self.body_at(t.body) - t.at).with_y(0.0).length()
                        );
                    }
                    self.trash.trucks[n].driver.set(Goal::Halt);
                    self.trash.trucks[n].driver.cruise = CRUISE;
                    self.trash_arm(n, false);
                    // (the front loader goes on from where its sweep ended)
                    let at = if front {
                        let lip = pos + rot * Vec3::new(0.0, 0.0, LIP);
                        lip - t.way * (lip - t.at).with_y(0.0).dot(t.way).min(0.0)
                    } else {
                        t.at
                    };
                    self.trash.trucks[n].job = Job::Cycle(Some(Target {
                        since: tick,
                        at: if front { at.with_y(t.at.y) } else { at },
                        ..t
                    }));
                }
            }
            Job::Told => {}
            Job::Park => {
                // (something to pick up after all: out again from where it is)
                let tr = &self.trash.trucks[n];
                let d = &tr.driver;
                let held = d.stuck > PARK_HELD || d.blocked() > PARK_HELD;
                let done = d.arrived
                    || held
                    || (tick - tr.bound.map_or(tick, |b| b.2)) as f32 * DT > PARK_MOST;
                if tick % 60 == (n as u64 * 23) % 60 && self.trash_work(n, slot).is_some() {
                    let t = &mut self.trash.trucks[n];
                    t.job = Job::Patrol;
                    t.bound = None;
                    t.driver.replan();
                } else if done {
                    self.trash_park(n, slot);
                    return;
                }
            }
            Job::Wait => {
                if tick % 60 == (n as u64 * 23) % 60 && self.trash_work(n, slot).is_some() {
                    // needed: its key again (its driver's, in first), and out
                    println!(
                        "play: a {} leaves its depot: something to pick up",
                        self.vehs[slot].file.name
                    );
                    self.vehs[slot].ign.parked = false;
                    let t = &mut self.trash.trucks[n];
                    t.job = Job::Patrol;
                    t.driver.set(Goal::Patrol);
                    t.driver.replan();
                }
                return;
            }
            Job::Cycle(t) => {
                self.trash.trucks[n].driver.set(Goal::Halt);
                if self.trash.trucks[n].arm == Arm::Stowed {
                    let mut next = None;
                    if let Some(t) = t {
                        let inside = std::iter::once(t.body)
                            .chain(t.with.iter().copied())
                            .filter(|&b| self.in_truck(slot, self.body_at(b)))
                            .count();
                        self.trash.trucks[n].taken += inside as u32;
                        if inside > 0 {
                            println!(
                                "play: a {} took in {inside} of the mess",
                                self.vehs[slot].file.name
                            );
                        }
                        // some still lying there: pulled forward along their line and at them
                        // again
                        let left: Vec<BodyId> = self
                            .mess()
                            .into_iter()
                            .filter(|&b| {
                                let at = self.body_at(b);
                                // (the front loader, in front of what is left, takes what lies
                                // further about too: it backs off for a run at each)
                                let near = if front {
                                    let rel = (at - t.at).with_y(0.0);
                                    let along = rel.dot(t.way);
                                    (along > -8.0 && along < SWEEP_AHEAD + NEAR_MORE)
                                        && rel.dot(autodrive::right_of(t.way)).abs()
                                            < SWEEP_ACROSS + 2.0
                                } else {
                                    at.distance(t.at) < WITH + 1.0
                                };
                                near && !self.in_any_truck(at)
                                    && self.trash_reachable(at)
                                    && !self.trash.trucks[n].left.iter().any(|(l, _)| *l == b)
                            })
                            .collect();
                        let nearest = left.iter().copied().min_by(|&a, &b| {
                            let d = |x: BodyId| self.body_at(x).distance(rear_axle);
                            d(a).total_cmp(&d(b))
                        });
                        match nearest {
                            Some(b) if t.tries < if front { TRIES + 2 } else { TRIES } => {
                                let at = self.body_at(b);
                                next = Some(Target {
                                    body: b,
                                    at,
                                    way: t.way,
                                    with: left.iter().copied().filter(|&x| x != b).collect(),
                                    since: tick,
                                    tries: t.tries + 1,
                                });
                            }
                            Some(_) if inside == 0 => self.trash_give_up(n, &t),
                            _ => {}
                        }
                    }
                    match next {
                        Some(t) => {
                            // (the rear loader pulls forward along their line; the front loader
                            // backs off it for a run at them)
                            // (well ahead of its lip and near its line, the front loader lowers
                            // where it stands and sweeps on)
                            let lip = pos + rot * Vec3::new(0.0, 0.0, LIP);
                            let rel = (t.at - lip).with_y(0.0);
                            let ahead = front
                                && rel.dot(f) > 4.0
                                && rel.dot(autodrive::right_of(f)).abs() < 1.5;
                            let (to, reverse) = if ahead {
                                (rear_axle + f * 1.0, false)
                            } else if front {
                                (t.at - t.way * (lip_ahead + RUN_UP + 4.0), true)
                            } else {
                                (t.at + t.way * STOP_PAST, false)
                            };
                            let d = &mut self.trash.trucks[n].driver;
                            d.through_dead = true;
                            d.ignore = std::iter::once(t.body)
                                .chain(t.with.iter().copied())
                                .collect();
                            d.set(Goal::Follow {
                                points: vec![rear_axle, to],
                                reverse,
                            });
                            self.trash.trucks[n].job = Job::Pass(t);
                        }
                        None => {
                            self.trash.trucks[n].job = Job::Patrol;
                            self.trash.trucks[n].driver.set(Goal::Patrol);
                            self.trash.trucks[n].driver.replan();
                        }
                    }
                }
            }
        }
        // (the front loader going at the mess shoves a wreck no one is in out of its way, as a
        // loader does, rather than wait for it: a burnt-out sedan in its lane beside its debris
        // held it 30 s short of each piece, five times, `wreck_probe`)
        // (nor does it stop for the mess itself: an engine block blown out of a wreck is heavy
        // enough to count as a solid, and it waited 30 s short of one)
        if front && matches!(self.trash.trucks[n].job, Job::Pass(_) | Job::Back(_)) {
            let wrecks: Vec<BodyId> = self
                .pushable_wrecks(slot)
                .into_iter()
                .chain(self.mess())
                .collect();
            let d = &mut self.trash.trucks[n].driver;
            for w in wrecks {
                if !d.ignore.contains(&w) {
                    d.ignore.push(w);
                }
            }
        }
        self.trash_drive(n, slot);
    }

    /// Truck `n`'s driver's inputs this tick.
    fn trash_drive(&mut self, n: usize, slot: usize) {
        // its patrol turns toward a street with the dead lying in it
        let prefer = if self.trash.roam || self.trash.trucks[n].rounds {
            self.mess_edges()
        } else {
            Vec::new()
        };
        let roads = std::mem::take(&mut self.trash.roads);
        let mut d = std::mem::replace(
            &mut self.trash.trucks[n].driver,
            Driver::new(Goal::Halt, 0.0, 0.0, 1),
        );
        d.prefer = prefer;
        let c = self.auto_drive(slot, &mut d, &roads);
        self.trash.trucks[n].driver = d;
        self.trash.roads = roads;
        self.auto_command(slot, c);
    }

    /// The mess truck `n` would go for by road now (D-168; the owner: "tire trucks and trash trucks
    /// should sleep until needed"): the nearest of what a truck picks up (`mess`: the dead lying
    /// about and the debris that has lain long enough) that lies on a road where a truck can line
    /// up on it, on the ground, in no truck, not left alone for now and not another truck's; its
    /// body and where it lies. None: nothing to pick up.
    pub(crate) fn trash_work(&mut self, n: usize, slot: usize) -> Option<(BodyId, Vec3)> {
        let tick = self.tick;
        let leave = (LEAVE / DT) as u64;
        self.trash.trucks[n]
            .left
            .retain(|(_, at)| tick < at + leave);
        let from = self.body_at(self.vehs[slot].built.chassis);
        let theirs: Vec<(Option<BodyId>, Option<Vec3>)> = self
            .trash
            .trucks
            .iter()
            .enumerate()
            .filter(|&(k, _)| k != n)
            .map(|(_, o)| {
                (
                    o.bound.map(|b| b.0),
                    match &o.job {
                        Job::Pass(x) | Job::Lower(x) | Job::Back(x) | Job::Cycle(Some(x)) => {
                            Some(x.at)
                        }
                        _ => None,
                    },
                )
            })
            .collect();
        if tick % 3600 == 0 {
            let mut fails = std::mem::take(&mut self.trash.fails);
            fails.retain(|b, _| self.world.body(*b).is_ok());
            self.trash.fails = fails;
        }
        let t = &self.trash.trucks[n];
        let mut best: Option<(f32, BodyId, Vec3)> = None;
        for b in self.mess() {
            if t.left.iter().any(|(l, _)| *l == b)
                || theirs.iter().any(|o| o.0 == Some(b))
                || self.trash.fails.get(&b).is_some_and(|f| tick < f.1)
            {
                continue;
            }
            let at = self.body_at(b);
            let far = at.distance(from);
            if best.is_some_and(|(d, ..)| far >= d)
                || theirs
                    .iter()
                    .any(|o| o.1.is_some_and(|x| x.distance(at) < WITH + 2.0))
                || !self.trash_reachable(at)
                || self.in_any_truck(at)
            {
                continue;
            }
            let floor = self.floor_at(at.x, at.z, at.y + 0.5);
            if at.y - floor > 0.6 {
                continue;
            }
            best = Some((far, b, at));
        }
        best.map(|(_, b, at)| (b, at))
    }

    /// A truck gave mess `b` up: counted, and from the second time no truck's work for a while
    /// (`FAIL_MOST`'s note).
    fn trash_failed(&mut self, b: BodyId) {
        let tick = self.tick;
        let f = self.trash.fails.entry(b).or_insert((0, 0));
        f.0 += 1;
        if f.0 >= 2 {
            let secs = (LEAVE * 2f32.powi(f.0.min(8) as i32 - 1)).min(FAIL_MOST);
            f.1 = tick + (secs / DT) as u64;
        }
    }

    /// Whether truck `n` stands in its bay as it was made: within `HOME_NEAR` of it, facing as it.
    fn trash_at_home(&self, n: usize, slot: usize) -> bool {
        let h = &self.city.homes[self.trash.trucks[n].home];
        let Some((p, r)) = pose(&self.world, self.vehs[slot].built.chassis) else {
            return false;
        };
        let way = Quat::from_rotation_y(h.heading.to_radians()) * Vec3::Z;
        (p - Vec3::from(h.at)).with_y(0.0).length() < HOME_NEAR
            && (r * Vec3::Z).with_y(0.0).normalize_or_zero().dot(way) > HOME_FACING
    }

    /// Truck `n` parked where it stands (D-168): halted, its engine off, its hand brake on, not
    /// driven until there is something to pick up; at rest it sleeps as every parked vehicle does
    /// (`sleep`), its robot still at its wheel.
    fn trash_park(&mut self, n: usize, slot: usize) {
        let home = self.trash_at_home(n, slot);
        let t = &mut self.trash.trucks[n];
        t.job = Job::Wait;
        t.bound = None;
        t.bad = None;
        t.driver.set(Goal::Halt);
        t.driver.stuck = 0.0;
        if self.vehs[slot].ign.run != ignition::Run::Off {
            self.switch_off(seats::Car::Jolt(slot), None);
        }
        let v = &mut self.vehs[slot];
        v.ign.parked = true;
        v.built.set_input(
            &mut self.world,
            DriverInput {
                hand_brake: 1.0,
                ..DriverInput::default()
            },
        );
        self.park_gearbox(slot);
        self.robot_steer(slot, 0.0);
        let at = self.body_at(self.vehs[slot].built.chassis);
        let ahead = self.trash.trucks[n].driver.ahead;
        println!(
            "play: a {} parked at ({:.0}, {:.0}), {}: nothing to pick up",
            self.vehs[slot].file.name,
            at.x,
            at.z,
            if home {
                "in its bay".to_string()
            } else {
                format!(
                    "short of its bay{}",
                    ahead.map_or(String::new(), |a| format!(
                        " (held by {:?} {:.1} m ahead at ({:.1}, {:.1}))",
                        a.what, a.dist, a.at.x, a.at.z
                    ))
                )
            }
        );
    }

    /// Truck `n`'s errand with nothing in hand (D-168): to the mess it knows of by road (the look
    /// along its way takes it from there, `trash_seek`), or home when there is none: by road to its
    /// drive short of the depot's gate, round north of the pad and into its bay from behind, facing
    /// the gate, where it parks. Whether it
    /// is still out on the roads (not on the loop into its bay, not parked).
    fn trash_errand(&mut self, n: usize, slot: usize) -> bool {
        let tick = self.tick;
        if tick % 60 == (n as u64 * 23) % 60 || self.trash.trucks[n].bound.is_none() {
            let work = self.trash_work(n, slot);
            let t = &mut self.trash.trucks[n];
            t.bound = match (work, t.bound) {
                // (where it lay when it set off, unless it has been moved: a new place is a new
                // plan, and its driver's clocks start again)
                (Some((b, at)), Some(old)) if old.0 == b => {
                    Some((b, if at.distance(old.1) > 2.0 { at } else { old.1 }, old.2))
                }
                (Some((b, at)), _) => Some((b, at, tick)),
                (None, _) => None,
            };
        }
        let t = &mut self.trash.trucks[n];
        if let Some((b, at, since)) = t.bound {
            // (there without its look taking it, or too long on its way: left a while)
            let there = t.driver.arrived && t.driver.goal == Goal::To(at);
            if there || (tick - since) as f32 * DT > BOUND_MOST {
                t.left.push((b, tick));
                t.bound = None;
                println!(
                    "play: a trash truck leaves the mess at ({:.1}, {:.1}) for now",
                    at.x, at.z
                );
                self.trash_failed(b);
            } else {
                t.driver.set(Goal::To(at));
            }
            return true;
        }
        // nothing to pick up: home
        if self.trash_at_home(n, slot) {
            self.trash_park(n, slot);
            return false;
        }
        // (to its drive, a little short of the gate, so the loop begins straight)
        let gate = Vec3::new(GATE_X + LOOP_FROM, 0.0, DEPOT[1]);
        let t = &mut self.trash.trucks[n];
        if !(t.driver.arrived && t.driver.goal == Goal::To(gate)) {
            t.driver.set(Goal::To(gate));
            return true;
        }
        // there: round over the ground north of the pad and into its own bay from behind, facing
        // the gate
        let h = self.city.homes[self.trash.trucks[n].home].clone();
        let home = Vec3::from(h.at).with_y(0.0);
        let u = Quat::from_rotation_y(h.heading.to_radians()) * Vec3::Z;
        let w = Vec3::Z;
        let (pos, rot) = pose(&self.world, self.vehs[slot].built.chassis).unwrap_or_default();
        let f = (rot * Vec3::Z).with_y(0.0).normalize_or_zero();
        let rear_z =
            -self.vehs[slot].file.wheels.wheelbase / 2.0 + self.vehs[slot].file.wheels.offset;
        let points: Vec<Vec3> = std::iter::once((pos + f * rear_z).with_y(0.0))
            .chain(
                LOOPS[n.min(LOOPS.len() - 1)]
                    .iter()
                    .map(|&[along, across]| home + u * along + w * across),
            )
            .chain(std::iter::once(home + u * rear_z))
            .collect();
        let t = &mut self.trash.trucks[n];
        t.driver.set(Goal::Follow {
            points,
            reverse: false,
        });
        t.job = Job::Park;
        // (the loop's clock)
        t.bound = Some((self.vehs[slot].built.chassis, home, tick));
        false
    }

    /// A driver's command handed to vehicle `slot`: its gear and its key now, its pedals and its
    /// wheel to `engines_before`, which drives it with them as it would a player's keys.
    pub(crate) fn auto_command(&mut self, slot: usize, c: Command) {
        // (a flat: a robot's car pulls over and its robot fixes it, D-165)
        let c = self.limp(slot, c);
        // (the wheel for a robot at it to turn, D-154)
        self.robot_steer(slot, c.s);
        if let Some(g) = c.gear {
            self.set_gear(slot, g);
        }
        if c.crank && !matches!(self.vehs[slot].ign.run, ignition::Run::Cranking { .. }) {
            self.crank(seats::Car::Jolt(slot), None);
        }
        self.auto.insert(
            slot,
            Input {
                f: c.f,
                s: c.s,
                hb: c.hb,
                ..Input::default()
            },
        );
    }

    /// The edges with the mess lying on them.
    fn mess_edges(&self) -> Vec<usize> {
        let mut out = Vec::new();
        for b in self.mess() {
            if let Some((e, _, _)) = self.trash.roads.on_road(self.body_at(b))
                && !out.contains(&e)
            {
                out.push(e);
            }
        }
        out
    }

    /// The dead lying about: each body's reference part and its whole body's parts.
    fn lying_dead(&self) -> Vec<(BodyId, Vec<BodyId>)> {
        self.pieces
            .iter()
            .chain(self.corpses.iter())
            .chain(
                self.zombies
                    .iter()
                    .filter(|z| z.brain.is_none())
                    .map(|z| &z.body),
            )
            .map(|b| (ref_part(b), b.parts.clone()))
            .collect()
    }

    /// What a truck picks up: the dead lying about (each body by its reference part) and the debris
    /// that has lain long enough (`debris`).
    pub(crate) fn mess(&self) -> Vec<BodyId> {
        let mut out: Vec<BodyId> = self.lying_dead().into_iter().map(|(b, _)| b).collect();
        out.extend(self.trash.debris.iter().filter(|d| d.ready).map(|d| d.body));
        out
    }

    /// Every second, the debris on the roads looked over (the spotting rule, D-143's addition):
    /// a panel torn off a vehicle, or a thing knocked off its hold (D-102), lying still, light
    /// enough for a bucket (`DEBRIS_MOST`), and not one of the trucks' own; it is debris once it
    /// has lain still `DEBRIS_LIES` s, and while its vehicle is in use (someone in it or on it) or
    /// moving it is left alone within `DEBRIS_CLEAR` m of it, so a truck never strips a car
    /// someone is using. Crates and whole cars are not debris.
    fn spot_debris(&mut self) {
        let tick = self.tick;
        let mut seen: Vec<(BodyId, Option<usize>)> = Vec::new();
        for (k, v) in self.vehs.iter().enumerate() {
            if is_truck(v.model) || self.world.body(v.built.chassis).is_err() {
                continue;
            }
            for p in &v.built.panels {
                if p.weld.is_none() && p.latch.is_none() && self.world.body(p.body).is_ok() {
                    seen.push((p.body, Some(k)));
                }
            }
        }
        for t in &self.things {
            if t.hold.is_some() && t.weld.is_none() && self.world.body(t.body).is_ok() {
                seen.push((t.body, None));
            }
        }
        let was = std::mem::take(&mut self.trash.debris);
        let mut now = Vec::new();
        for (body, veh) in seen {
            let Ok(b) = self.world.body(body) else {
                continue;
            };
            let at = Vec3::from(b.position());
            let still = Vec3::from(b.linear_velocity()).length() < DEBRIS_STILL;
            let light = b.mass().is_some_and(|m| m <= DEBRIS_MOST);
            let floor = self.floor_at(at.x, at.z, at.y + 0.5);
            let lying = at.y - floor < 0.8;
            let prev = was.iter().find(|d| d.body == body);
            let since = match prev {
                Some(d) if still && (d.at - at).length() < MOVED => d.since,
                _ => tick,
            };
            // (left alone near its vehicle while someone uses it or it moves)
            let in_use = veh.is_some_and(|k| {
                let car = self.body_at(self.vehs[k].built.chassis);
                let moving = self
                    .world
                    .body(self.vehs[k].built.chassis)
                    .is_ok_and(|c| Vec3::from(c.linear_velocity()).length() > 0.5);
                (self.occupied(k) || moving) && car.distance(at) < DEBRIS_CLEAR
            });
            let ready = still
                && light
                && lying
                && !in_use
                && (tick - since) as f32 * DT >= DEBRIS_LIES
                && self.trash.roads.on_road(at).is_some();
            now.push(Debris {
                body,
                at,
                since,
                ready,
            });
        }
        self.trash.debris = now;
    }

    /// What happens to what a truck has taken in (the one place, D-143's addition: the junk yard,
    /// D-147, will take the debris later): the dead fade where they lie with their blood; debris
    /// fades from the pages (`fade`, as the dead's objects) and goes from the world after the same
    /// seconds.
    fn trash_dispose(&mut self, what: Contents) {
        self.trash.removed += 1;
        match what {
            Contents::Dead(body) => self.fade_body_where(body, false),
            Contents::Debris(body) => {
                let objs: Vec<usize> = (0..self.objs.len())
                    .filter(|&i| self.objs[i].alive && self.objs[i].body == Some(body))
                    .collect();
                let at = self.body_at(body);
                let secs = tidy::FADE_SECS;
                self.event(
                    "fade",
                    at,
                    json!({"objs": objs, "secs": secs, "left": secs}),
                );
                let until = self.tick + (secs / DT).round() as u64;
                for o in objs {
                    self.trash.leaving.push((o, until));
                }
                self.trash.debris.retain(|d| d.body != body);
            }
        }
    }

    /// Debris faded out: gone from the world.
    fn trash_leave(&mut self) {
        let tick = self.tick;
        let due: Vec<usize> = self
            .trash
            .leaving
            .iter()
            .filter(|(_, until)| tick >= *until)
            .map(|(o, _)| *o)
            .collect();
        self.trash.leaving.retain(|(_, until)| tick < *until);
        for o in due {
            self.remove_obj(o);
        }
    }

    /// Whether `p` is inside trash truck `slot`'s body or hopper (the front loader's body).
    pub(crate) fn in_truck(&self, slot: usize, p: Vec3) -> bool {
        let Some((pos, rot)) = pose(&self.world, self.vehs[slot].built.chassis) else {
            return false;
        };
        let q = rot.inverse() * (p - pos);
        let (lo, hi) = if self.vehs[slot].model == LOADER {
            LOADER_ZONE
        } else {
            ZONE
        };
        q.x > lo.x && q.x < hi.x && q.y > lo.y && q.y < hi.y && q.z > lo.z && q.z < hi.z
    }

    /// Whether `p` is inside any trash truck.
    fn in_any_truck(&self, p: Vec3) -> bool {
        self.trash
            .trucks
            .iter()
            .filter_map(|t| t.slot)
            .any(|s| self.standing(s) && is_truck(self.vehs[s].model) && self.in_truck(s, p))
    }

    /// The dead truck `n` goes for: on a road its line runs along, ahead of it between `SEEK_LEAST`
    /// and `SEEK` m, on the ground, no player near, not given up on, not in a truck; the nearest,
    /// with those lying within a metre of it.
    fn trash_seek(&self, n: usize, slot: usize) -> Option<Target> {
        let t = &self.trash.trucks[n];
        let path = t.driver.path();
        if path.len() < 2 {
            return None;
        }
        let (pos, rot) = pose(&self.world, self.vehs[slot].built.chassis)?;
        let f = (rot * Vec3::Z).with_y(0.0).normalize_or_zero();
        let people: Vec<Vec3> = self
            .players
            .iter()
            .filter_map(|p| p.character)
            .filter_map(|c| {
                self.world
                    .character(c)
                    .ok()
                    .map(|c| Vec3::from(c.position()))
            })
            .collect();
        let dead = self.mess();
        // (not what another truck is going for)
        let theirs: Vec<Vec3> = self
            .trash
            .trucks
            .iter()
            .enumerate()
            .filter(|&(k, _)| k != n)
            .filter_map(|(_, o)| match &o.job {
                Job::Pass(x) | Job::Lower(x) | Job::Back(x) | Job::Cycle(Some(x)) => Some(x.at),
                _ => None,
            })
            .collect();
        let mut best: Option<(f32, BodyId, Vec3, Vec3)> = None;
        // (the front loader backs off for a run at what lies near ahead of it, and shoves wrecks
        // out of its way)
        let front = self.vehs[slot].model == LOADER;
        let wrecks = if front {
            self.pushable_wrecks(slot)
        } else {
            Vec::new()
        };
        let least = if front { LOADER_LEAST } else { SEEK_LEAST };
        let (lo, hi) = self.vehs[slot].bounds;
        let half_w = lo.x.abs().max(hi.x.abs());
        for b in &dead {
            if t.left.iter().any(|(l, _)| l == b) {
                continue;
            }
            if theirs
                .iter()
                .any(|x| x.distance(self.body_at(*b)) < WITH + 2.0)
            {
                continue;
            }
            let at = self.body_at(*b);
            let floor = self.floor_at(at.x, at.z, at.y + 0.5);
            if at.y - floor > 0.6
                || !self.trash_reachable(at)
                || people
                    .iter()
                    .any(|p| p.with_y(0.0).distance(at.with_y(0.0)) < NOT_NEAR)
                || self.in_any_truck(at)
            {
                continue;
            }
            // on its line ahead: within its lane's reach of a straight stretch of it, ahead
            let rel = (at - pos).with_y(0.0);
            let ahead = rel.dot(f);
            if !(least..=SEEK).contains(&ahead) {
                continue;
            }
            let mut on = None;
            for w in path.windows(2) {
                let ab = (w[1] - w[0]).with_y(0.0);
                let len = ab.length();
                if len < 1.0 {
                    continue;
                }
                let u = ab / len;
                let s = (at - w[0]).with_y(0.0).dot(u);
                let across = (at - w[0]).with_y(0.0).dot(autodrive::right_of(u));
                // (a stretch of street: lies along it, and the truck goes its way)
                if s > -2.0 && s < len + 2.0 && across.abs() < city::STREET / 2.0 && u.dot(f) > 0.9
                {
                    on = Some(u);
                    break;
                }
            }
            let Some(way) = on else {
                continue;
            };
            // (its run at it clear of vehicles and solids: on a wreck's line, beyond the wreck, it
            // stopped short of the wreck until it gave up)
            let near: Vec<BodyId> = dead
                .iter()
                .copied()
                .filter(|&x| self.body_at(x).distance(at) < 3.0)
                .chain(wrecks.iter().copied())
                .collect();
            let (from, run_way, len) = if front {
                (at - way * (RUN_UP + 8.0), way, RUN_UP + 9.0)
            } else {
                (at + way * (STOP_PAST - 4.0), -way, STOP_PAST - 3.0)
            };
            // (from its frame's height, as its own look is)
            if self
                .look_ahead(
                    slot,
                    from.with_y(pos.y),
                    run_way,
                    len,
                    half_w + 0.3,
                    &near,
                    false,
                    None,
                )
                .is_some_and(|b| {
                    matches!(b.what, autodrive::What::Vehicle | autodrive::What::Thing)
                })
            {
                continue;
            }
            if best.is_none_or(|(d, ..)| ahead < d) {
                best = Some((ahead, *b, at, way));
            }
        }
        let (_, body, at, way) = best?;
        let with: Vec<BodyId> = dead
            .iter()
            .copied()
            .filter(|&b| b != body && self.body_at(b).distance(at) < WITH)
            .collect();
        Some(Target {
            body,
            at,
            way,
            with,
            since: self.tick,
            tries: 1,
        })
    }

    /// Whether `at` is on a road and far enough from its kerb for a truck's body to line up on it.
    fn trash_reachable(&self, at: Vec3) -> bool {
        self.trash
            .roads
            .on_road(at)
            .is_some_and(|(e, _, c)| c.abs() <= self.trash.roads.half[e] - KERB_KEEP)
    }

    /// Whether the target has moved off from where it lay (someone took it, it was blown away).
    fn trash_lost(&self, t: &Target) -> bool {
        self.body_at(t.body).with_y(0.0).distance(t.at.with_y(0.0)) > LOST
            || !self.mess().contains(&t.body)
    }

    /// Truck `n` gives up on `t` for a while, and patrols on.
    fn trash_give_up(&mut self, n: usize, t: &Target) {
        let tick = self.tick;
        let leave = (LEAVE / DT) as u64;
        self.trash_failed(t.body);
        let tr = &mut self.trash.trucks[n];
        tr.left.retain(|(_, at)| tick < at + leave);
        tr.left.push((t.body, tick));
        tr.job = Job::Patrol;
        tr.driver.set(Goal::Patrol);
        tr.driver.replan();
        if tr.arm == Arm::Down {
            self.trash_arm(n, false);
        }
        println!(
            "play: a trash truck gave up on the mess at ({:.1}, {:.1})",
            t.at.x, t.at.z
        );
    }

    /// The dead inside a truck's body or hopper timed; past `KEEP` s, faded in place with their
    /// blood; a zombie moving in there that long, crushed.
    fn trash_inside(&mut self) {
        let step = 30.0 * DT;
        let keep = KEEP;
        let mut was = std::mem::take(&mut self.trash.inside);
        let mut now: Vec<(BodyId, f32)> = Vec::new();
        let mut due: Vec<BodyId> = Vec::new();
        for (b, _) in self.lying_dead() {
            if self.in_any_truck(self.body_at(b)) {
                let t = was.iter().find(|(x, _)| *x == b).map_or(0.0, |w| w.1) + step;
                if t >= keep {
                    due.push(b);
                } else {
                    now.push((b, t));
                }
            }
        }
        // (the living crushed: dead, and gone as the dead go)
        for z in 0..self.zombies.len() {
            if self.zombies[z].brain.is_none() {
                continue;
            }
            let b = self.zombies[z].body.parts[h::PELVIS];
            if self.in_any_truck(self.body_at(b)) {
                let t = was.iter().find(|(x, _)| *x == b).map_or(0.0, |w| w.1) + step;
                if t >= keep {
                    self.zombies[z].brain = None;
                    if let Ok(mut r) = self.world.ragdoll_mut(self.zombies[z].body.id) {
                        r.stop_motors();
                    }
                    self.trash.crushed += 1;
                    println!("play: a zombie crushed in a trash truck");
                } else {
                    now.push((b, t));
                }
            }
        }
        // (and debris: what was spotted as debris, or any torn panel or knocked-down thing, in a
        // truck)
        let loose: Vec<BodyId> = self.trash.debris.iter().map(|d| d.body).collect();
        let mut due_debris = Vec::new();
        for b in loose {
            if self.in_any_truck(self.body_at(b)) {
                let t = was.iter().find(|(x, _)| *x == b).map_or(0.0, |w| w.1) + step;
                if t >= keep {
                    due_debris.push(b);
                } else {
                    now.push((b, t));
                }
            }
        }
        was.clear();
        self.trash.inside = now;
        for b in due_debris {
            self.trash_dispose(Contents::Debris(b));
        }
        for b in due {
            let body = if let Some(i) = self.pieces.iter().position(|x| ref_part(x) == b) {
                Some(self.pieces.remove(i))
            } else if let Some(i) = self.corpses.iter().position(|x| ref_part(x) == b) {
                Some(self.corpses.remove(i))
            } else if let Some(i) = self
                .zombies
                .iter()
                .position(|z| z.brain.is_none() && ref_part(&z.body) == b)
            {
                Some(self.zombies.remove(i).body)
            } else {
                None
            };
            if let Some(body) = body {
                self.trash_dispose(Contents::Dead(body));
            }
        }
    }
}

/// The scoop's motor's torque and speed as its file gives them (N·m, degrees a second).
fn scoop_torque() -> f32 {
    30000.0
}
fn scoop_speed() -> f32 {
    45.0
}

/// What the trash truck is drawn with that its physics does not have: tail lamps low on the
/// hopper's sides, amber lamps along the cab's roof and a beacon on the body's, its stack.
pub(crate) fn dress(model: &str, part: &str, centre: Vec3, veh: usize) -> Option<Vec<Vis>> {
    if !is_truck(model) {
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
    Some(match part {
        "hopper_l" => vec![boxed([1.215, 0.35, -4.2], [0.02, 0.2, 0.2], lamp("tail"))],
        "hopper_r" => vec![boxed([-1.215, 0.35, -4.2], [0.02, 0.2, 0.2], lamp("tail"))],
        "cab_back" => vec![Vis {
            kind: "cyl",
            dims: [0.75, 0.065, 0.0],
            at: Vec3::new(-0.92, 1.3, -0.06) - centre,
            rot: Quat::IDENTITY,
            colour: json!({"p": 9}),
        }],
        "roof" => (0..5)
            .map(|i| {
                let x = -0.5 + 0.25 * i as f32;
                boxed(
                    [x, 1.705, 1.4],
                    [0.09, 0.04, 0.05],
                    json!({"hex": "#e8a030"}),
                )
            })
            .collect(),
        // (the front loader's tail lamps on its body's back, its beacon on a post)
        "body_back" => vec![
            boxed([0.95, 0.5, -3.665], [0.22, 0.12, 0.02], lamp("tail")),
            boxed([-0.95, 0.5, -3.665], [0.22, 0.12, 0.02], lamp("tail")),
        ],
        "post_l" => vec![boxed(
            [1.3, 2.71, -1.6],
            [0.16, 0.1, 0.16],
            json!({"hex": "#f0a020"}),
        )],
        "body_roof" => vec![boxed(
            [0.0, 2.36, -0.6],
            [0.22, 0.1, 0.22],
            json!({"hex": "#f0a020"}),
        )],
        _ => return None,
    })
}

impl Game {
    /// For pictures, `PLAY_TRASH_DEMO=x,z,heading,secs[,again]` (seconds by the server's clock,
    /// `again` 0 for one round): at `secs` the first trash truck is set down at (x, z) facing
    /// `heading` (degrees) on patrol, the vehicles in the 90 m of street ahead of it are taken away,
    /// and 45 m on in its lane a zombie is dropped dead, and another beside it comes apart (the
    /// pickup test's scene); every `again` s the same, so a page that joins late sees a whole round.
    pub(crate) fn trash_demo(&mut self) {
        static DEMO: std::sync::OnceLock<Option<[f32; 7]>> = std::sync::OnceLock::new();
        let Some([x, z, heading, secs, again, which, wreck]) = *DEMO.get_or_init(|| {
            let v = std::env::var("PLAY_TRASH_DEMO").ok()?;
            let f: Vec<f32> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
            match f[..] {
                [x, z, h, s] => Some([x, z, h, s, 0.0, 0.0, 0.0]),
                [x, z, h, s, a] => Some([x, z, h, s, a, 0.0, 0.0]),
                [x, z, h, s, a, t] => Some([x, z, h, s, a, t, 0.0]),
                [x, z, h, s, a, t, w] => Some([x, z, h, s, a, t, w]),
                _ => {
                    eprintln!(
                        "play: PLAY_TRASH_DEMO is x,z,heading,secs[,again[,truck[,wreck]]], not {v:?}"
                    );
                    None
                }
            }
        }) else {
            return;
        };
        let which = which as usize;
        if self.trash.trucks.len() <= which {
            return;
        }
        // (a second in, one lies dead on the depot's pad off the roads: a page that joins a world
        // with no zombie in it yet draws none it meets later, D-130's addition)
        if self.tick == 60 {
            let [dx, dz] = DEPOT;
            let feet = Vec3::new(dx + 12.0, self.floor_at(dx + 12.0, dz + 8.0, 2.0), dz + 8.0);
            if self.spawn_zombie_of(0, feet, 0.0).is_ok() {
                let z = self.zombies.len() - 1;
                if let Ok(mut r) = self.world.ragdoll_mut(self.zombies[z].body.id) {
                    r.stop_motors();
                }
                self.zombies[z].brain = None;
                self.zombies[z].settle = 0;
            }
        }
        let ticks = |s: f32| (s / DT).round() as u64;
        let at_time = |t: u64, s: f32| match ticks(again) {
            0 => t == ticks(s),
            every => t >= ticks(s) && (t - ticks(s)) % every == 0,
        };
        let at = Vec3::new(x, 0.0, z);
        let way = Quat::from_rotation_y(heading.to_radians()) * Vec3::Z;
        // (25 s before: the street ahead cleared of the town's cars, and with `wreck` 1 a sedan
        // blown up beside where the dead will lie, so its torn panels have lain long enough to be
        // debris when the truck comes)
        if at_time(self.tick, (secs - DEBRIS_LIES - 5.0).max(1.5)) {
            let keep = self.trash.trucks[which].slot;
            for k in 0..self.vehs.len() {
                if Some(k) == keep {
                    continue;
                }
                if let Some((p, _)) = pose(&self.world, self.vehs[k].built.chassis) {
                    let rel = (p - at).with_y(0.0);
                    let along = rel.dot(way);
                    if along > -15.0
                        && along < 90.0
                        && rel.dot(autodrive::right_of(way)).abs() < 11.0
                    {
                        self.despawn_vehicle(k);
                    }
                }
            }
            if wreck > 0.5
                && let Some(car) = self.vehs.iter().position(|v| v.model == "sedan")
            {
                let (m, group) = (self.vehs[car].model, self.vehs[car].group);
                if let Ok(mut file) = vehicle::load(&self.root.join(vehicle::model_path(m))) {
                    tune(&mut file);
                    self.despawn_vehicle(car);
                    let p = at + way * 52.0 + autodrive::right_of(way) * 6.0;
                    let p = p.with_y(self.floor_at(p.x, p.z, 3.0));
                    if let Ok(s) = self.spawn_vehicle(m, file, group, p, heading, false, None) {
                        self.blow_up_vehicle(s, None);
                        println!("play: PLAY_TRASH_DEMO: a sedan blown up for its debris");
                    }
                }
            }
        }
        if !at_time(self.tick, secs) {
            return;
        }
        if let Err(e) = self.place_truck(which, at, heading) {
            eprintln!("play: PLAY_TRASH_DEMO: {e}");
            return;
        }
        let dead = at + way * 45.0;
        for (i, off) in [Vec3::ZERO, Vec3::new(0.6, 0.0, 0.5)]
            .into_iter()
            .enumerate()
        {
            let feet = dead + off;
            let feet = feet.with_y(self.floor_at(feet.x, feet.z, 2.0));
            if let Err(e) = self.spawn_zombie_of(0, feet, 0.3 + i as f32) {
                eprintln!("play: PLAY_TRASH_DEMO: {e}");
                return;
            }
            let z = self.zombies.len() - 1;
            if let Ok(mut r) = self.world.ragdoll_mut(self.zombies[z].body.id) {
                r.stop_motors();
            }
            self.zombies[z].brain = None;
            self.zombies[z].settle = 0;
            if i == 1 {
                let _ = self.gib_zombie(z, Vec3::new(0.3, 0.0, 0.2), None);
            }
        }
        println!(
            "play: PLAY_TRASH_DEMO: a trash truck at ({x:.0}, {z:.0}), the dead at ({:.1}, {:.1})",
            dead.x, dead.z
        );
    }
}
