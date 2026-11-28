# Vehicles

A vehicle is a text file: the chassis, four wheels on two axles (a bike's two, one behind the
other; a dually's six; a three-wheeler's one in front and two behind), the engine and gearbox, and the panels. `gmat check vehicles/<name>.toml` lists every problem in one; a scenario puts it
in a world with `[[vehicle]]` and drives it with `[[do]] drive = ...` (`scenarios/README.md`).

The drive is Jolt's wheeled vehicle: each wheel finds the ground with a cylinder cast, and
the engine, gearbox, differentials, brakes and tyre friction act through one constraint on
the chassis. Nothing holds the vehicle upright or on course; it slides and rolls when the
physics says so.

Panels are bodies of their own, welded to the chassis, in the vehicle's own collision group
(they never collide with its chassis or each other, before or after they come off) and on
their own layer, which the wheels' casts ignore (a wheel would otherwise rest its suspension
on its own fender; it also means a wheel does not ride over a torn-off panel). A weld lets
go when the force it carried, averaged over `weld_window` seconds (0.1 unless the file says;
the jeep uses 0.05), passes the panel's `breaks` newtons, or its torque passes `twist`
newton-metres (a third of `breaks` unless given). The average stands in for metal that bends:
a rigid chassis stops against a wall within one tick, a spike no real weld carries.

A panel welded all round its edge, a roof, may say what the seam is made of instead of a rating:
`seam = "steel"` (an everyday car's pressed steel), `"truck"` (a heavier gauge) or `"stainless"` (the
cyber truck's 3 mm, D-52) (D-187, gmat's `SEAMS`). Its `breaks` is then the seam's strength along its
broadest face's whole edge (a metre of seam carries the sheet's thickness times its strength times
`SEAM_SHARE`, one share for every metal, set so the sedan's roof holds the 8 kN it held), and its
`twist` that times `(l w + w² / 3) / (2 (l + w))` for an edge `l` long and `w` across (the welds at
the ends of its shorter side at their strength, the rest in proportion); neither is given then. A
roof is welded to the chassis alone, not to its pillars: it comes away whole. The sedan, police car,
saloon, wagon, hatch, mini, muscle car, rally car and cab have steel seams; the rest keep their
ratings.

The collision group's table has three sub groups (D-171, `vehicle::PANELS`, `OCCUPANT`, `CHASSIS`):
the panels (and whatever play welds on in their group, the kits), a body loose in the vehicle, and
its chassis. The panels meet neither each other nor the chassis, as before; a loose body (play's seat
body once its sitter's hold gives) meets the panels (seats, glass, doors, roof) and not the chassis,
whose box the cabin's floor stands up through in most cars and which is the whole body in a hull.
Nothing that collided before collides differently: play's numbers come out the same to the digit.

A panel with `crush = [travel, force]` stands on a slider along the vehicle's length instead
of a weld: it gives when pushed back with more than `force` newtons, up to `travel` metres,
and stays where it was pushed (Jolt's slider friction: a crash box that crushes at a steady
force). Its mount tears off as a weld does, from the force across the slider or, once its
travel has run out, along it. The jeep's frame ends 1.3 m ahead of its centre and its nose
(bumper, grille, engine, the bonnet's front half, the front fenders) stands ahead of that on
crush mounts: into a wall at 29 km/h it crushes 0.37 m, at 59 km/h 0.40 m.

A crush panel behind the vehicle's middle (`at` z below 0) gives forwards instead, toward the
middle. The sedan's floor ends 1.65 m from its centre each way; its nose (bumper, grille,
headlights, engine, front wings) and its tail (bumper, tail, rear quarters) stand beyond it on
crush mounts (D-25).

A panel can hang on a `hinge = { at, axis, limits, bends, latch, opens, motor }` instead of a weld: a
line through `at` (against the chassis's centre) along `axis`, to the chassis or the panel it
is `on`. It turns no further than `limits` (degrees either way from where it starts) and only
under more than `bends` N·m, and stays where it was turned (Jolt's hinge friction: sheet metal
that folds and stays folded). With a `latch` (newtons) it is welded shut until the weld
carries that much, its torque counted as a force at the panel's far edge, where a latch sits;
then the weld goes and the hinge takes it (a door that swings open). `opens` is a spring of so
many N·m toward its far limit (a boot lid's struts). `motor = { torque, speed }` makes it a powered
hinge (D-133, `crates/gmat/src/powered.rs`): its motor turns it to the angle the game asks for, no
faster than `speed` degrees a second and with no more than `torque` N·m, eases onto it and holds it
there, and past its torque it gives; it starts holding the angle it was built at. Not with a latch
or `opens`. The dump truck's bed tips on one, and its tailgate's latch is another (play's
`dump.rs`); the dually's plow rises on one (play's `plow.rs`, D-137); the trash truck's scoop and
packer are two (play's `trash.rs`, D-143). A motor's `steps = [velocity,
position]` has the solver work its hinge's island that much harder, always: the plow, a long arm
carrying its wings on welds, sank through its own stop at the world's 20 and 4 and its motor threw
it about. `pin = { to, at, breaks }` holds a point
of a panel to an earlier panel as well, closing a loop: the sedan's bonnet is two halves,
crowned 4 cm at the fold (`tilt = [x, y, z]` turns a panel, degrees), hinged at the
windscreen and in the middle, its front edge pinned to the grille, so the grille pushed back
folds it up into a peak. Its boot lid folds the same way, pinned to the tail. Into a wall at
30 km/h the bonnet rose 0.14 m, at 50 km/h 0.23 m, overlapping 40% of the car 0.42 m.

A panel can run on a `slide = { axis, limits, motor = { force, speed } }` instead of a weld (D-143's
second addition, `crates/gmat/src/powered.rs`'s `PoweredSlide`): a slider through its centre along
`axis` (in the vehicle's frame as built) to the chassis or the panel it is `on`, from `limits[0]` to
`limits[1]` metres of where it was built (at most 0, at least 0). Its motor runs it to the place the
game asks for, no faster than `speed` m/s and with no more than `force` N, eases onto it and holds it
there; past its force it gives; it starts holding where it was built. It tears off as a weld does,
from the force across it or at its stops. The front loader's arms telescope on two, an inner arm in
each hinged outer tube, drawn in as the arms lift so the bucket tips into the body from just above
it (play's `trash.rs`, `loader_tend`); its broom spins on a powered hinge with no limits under a hood
on a free hinge, so it floats over what it sweeps.

A panel can be held by a `bend = { at, limits, bends }` joint instead (D-27): it does not
slide, but turns about the vehicle's length (`limits[0]`, degrees either way), up and down
(`limits[1]`) and side to side (`limits[2]`), each only under more than `bends` N·m, and stays
where it was turned: a frame's end. The sedan's and the v2 jeep's noses and tails ride on
such ends (crush mounts `on` a panel give against it). Between bends it is welded (D-32): held
by its friction alone it crept with every knock. Until D-110's addition no bend gave once
welded: the joint it bends on had a cone swing, whose limits must be even, and a bend's limits
are what is left of them from where the panel stands, uneven once it has turned at all, so the
binding refused it every time and the weld stayed, overpowered in a crash and springing back.
Its swing is a pyramid now. `steps = [velocity, position]` has the solver work the vehicle's
island harder while the bend bends, and only then: the track car's front end bends with
`steps = [100, 10]`. In the game a `frame_front` or `frame_rear` bent side to side turns its
axle's wheels by 0.35 of its bend (play's `damage`, D-27): the sedan's family's and the jeeps',
and since D-110's 2026-11-06 addition the track car's, whose wheels keep to its bend either way to
a thirtieth of a degree. A crushed piece's slider is set again where
it stopped, so it cannot slide back out; and a crush piece is welded whenever its car stands
still (under 1 m/s along the ground), so a parked car's nose does not creep in (D-34). Into a wall at 50 km/h overlapping 40%
of its width the sedan's front end was left bent 14 degrees (D-27, held by friction alone);
square on, under 2. `grip` and
`rear_grip` in `[wheels]` scale the tyres' grip across; `rear_brake` the rear brakes.

`[engine]` takes `inertia`, the engine's turning parts in kg·m² (Jolt's 0.5 by default, a
car's flywheel), and `shift = [up, down]`, the rpm the gearbox shifts at (Jolt's 4000 and
2000). Through first gear the inertia weighs like hundreds of kilograms: at 0.5 the bike took
8 s to 50 km/h, at its own 0.1 it takes 3. `over_rev` (1 by default) lets the wheels turn the
engine past its redline, to that share of it, with the gas eased shut over the last 3% as a
limiter does; the game sets 1.5 (D-47: a gear down at any revs, and it blows past 1.5).
`curve = [[share of the redline, share of torque], ...]`, from 0 to 1 and rising, is the
engine's torque against its revs (D-69: the dually's turbo diesel, little below its boost);
none, the default, is Jolt's own (0.8 at a standstill, all of it at two thirds, 0.8 at the
redline). A panel can sit `on = "<id>"` another panel
(an earlier one) instead of the chassis; it is welded to that one and leaves with it.

## Six wheels, and a truck's drivetrain

`dual` in `[wheels]` puts a second wheel outside each rear one, its centre that far out (D-53):
Jolt's wheels 4 (left) and 5 (right), sprung, braked and gripping as the rear ones, on a
differential of their own (`drive = "rear"` splits the engine half and half between the inner
and outer pair, `"all"` gives the front half and each rear pair a quarter), with an anti-roll bar
of their own. `rear_track` sets the rear axle's track if it differs from the front's.
`front_frequency` springs the front wheels apart from the rear (a plow truck's heavier front).
`inertia` is each wheel's turning inertia (Jolt's 0.9 kg·m² if not given, a car's): under the
dually's diesel such light wheels spun at 67 km/h with the truck at 10.7. `clutch` in
`[gearbox]` is Jolt's clutch strength (10 N·m per rad/s if not given), which slipped the clutch
hundreds of rpm under that torque and left the engine on its limiter. A panel's `friction` is
its surface's (0.6 unless given): the dually's plow is 0.3, so what it meets slides along it.

## Three wheels

`front_wheels = 1` in `[wheels]` makes a three-wheeler (D-109, the tuk tuk): one wheel at the front
in the middle, Jolt's wheel 0, steered by `steer`, and the rear pair `track` apart as wheels 1
(left) and 2 (right). `drive = "rear"` drives the pair through one differential, `"front"` the
front wheel alone, `"all"` half each; an anti-roll bar, if any, is across the rear pair. Not with
`dual`, and not a bike's. Nothing else changes for a file without it: every four- and six-wheeled
file drives as it did to the digit (gmat's `the_files_drive_as_they_did` and
`the_files_drive_as_they_did_on_six_wheels_code`). Nothing holds a three-wheeler up in a turn
but its wheels: its outside corner has no wheel under it, and it tips.

## One axle

`front_wheels = 0` in `[wheels]` (D-155, the stretch limo's back half) is a vehicle on one axle at
the back and none at the front: the pair at `-wheelbase / 2 + offset`, Jolt's wheels 0 (left) and 1
(right), driving nothing (`drive = "none"`, as a trailer's), with no duals, tandem or front wheel
sizes; with a `steer` its pair turns that far either way, by whatever steers it (the limo's tag
axle, turned against its front wheels at a walk, play's `limo.rs`). Its front end is held up by a joint
to another vehicle; on its own it lies on its front end. Nothing else changes for a file without it.

## A tandem, a trailer's axles, an engine that drives nothing

D-112's 18-wheeler added these, each off by default, so every file before it builds the same
wheels in the same places and drives as it did (gmat's `the_files_wheels_are_as_before_tandems`).
`tandem` puts a second rear axle that far behind the first, with duals if the file has `dual`:
Jolt's wheels 6 and 7 (left, right) and the outer pair 8 and 9, sprung, braked and driven as the
first rear axle (the rear's share of the engine split evenly over its axles, an anti-roll bar
each). `front_dual` puts duals on the front axle too, after all the rear wheels (a trailer's
first axle, which does not steer with `steer = 0`). `offset` moves every axle along the vehicle,
metres (the front axle at `wheelbase` / 2 + `offset`): a tractor's frame runs on behind its drive
axles, a trailer's axles are at its tail. `drive = "none"` drives nothing: Jolt's wheeled
vehicle needs a differential, so the rear pair is given one, and the game never puts its gearbox
in gear: the trailer's wheels roll free and brake. The tractor and trailer are coupled by play
(`crates/play/src/semi.rs`), a swing-twist joint from the tractor's fifth wheel to the trailer's
kingpin. Anti-roll bars of 30,000 N/m on these heavy chassis pumped the coupled rig off the
ground as it stood, and on the tractor anything much over 3,000 kicked it from side to side
under the diesel's torque; the tractor has 3,000, the trailer 5,000.

Three more, for any heavy vehicle. `[wheels] sliding = true` shares a locked or spinning tyre's
grip out along its slide: Jolt holds a locked wheel sideways as hard as a rolling one, so a
truck whose drive axles lock never lets its tail come round (no jackknife in twelve tries until
the tractor and trailer had it). It is Jolt's own until the slip passes the end of its curve,
so it changes nothing short of a skid or a wheelspin; `shared_grip` (below) is the other tyre
callback, and a file has one or neither. `[chassis] drag` is the chassis's and its panels' linear damping
per second, the air and the road: Jolt's 0.05, which every other file keeps, held the 35-tonne
rig back at 47 km/h with as much as its diesel pulled. `[engine] governor` holds the road speed
under it, km/h, the gas eased shut over the last 3 km/h: the tractor alone, its ten-speed geared
for its red line at 121 km/h in tenth, held its red line at 112 and blew (D-49). `[gearbox]
pulls_away` is how many gears it pulls away in and idles in at a stop, D-96's first and second
by default: the tractor's 18-speed pulls away in its first four (D-112 addition). `[gearbox]
axle_torque` is the most torque at the drive axles its engine's controller lets through in any
gear, N·m, the gas cut to it in a gear whose ratio would give more (none by default): the
tractor's 26,000, as a heavy truck limits its torque in its low gears; at full torque its drive
tyres spun through first to fifth loaded, the engine on its limiter in each (D-112's 2026-11-06
addition). `[gearbox] gear_torque = [share, ...]` is the share of the engine's torque its
controller lets through in each forward gear, reverse taking the last's (all of it in each by
default), the gas cut to it as to `axle_torque` (D-137): the monster truck's blown V8 gives all of
its 1,860 N·m in first, enough to lift its nose, and a third of it in second and third. A lighter car keeps its air: the pickup's `drag` is 0.061, 0.05 times the mass it had
over the mass it has (D-118's addition).

## Sheets of metal

A `[[sheet]]` is a panel of sheet metal, not a rigid box (D-32): a grid of `points = [across,
along]` over `x` (across) and `z` (along) at height `y`, against the chassis's centre as a
panel's `at`, crowned `crown = [across, along]` m at its middle, `mass` kg in all. Its back edge
(at `z[0]`) is held by `back` and its front edge (at `z[1]`) by `front`, a panel's id or
`"chassis"`; an edge comes free when the panel holding it comes off. It is one of Jolt's soft
bodies: it bends, buckles and folds; it is set in the shape it is bent to when it lies 5 cm
out of its shape at two looks a sixth of a second apart (Jolt's soft bodies spring back). It is
made once the vehicle has stood still for half a second, and does not collide with its own
vehicle. `bend` is how easily it folds (0 the stiffest), `rib` a stiffening frame's give.
The v2 jeep's bonnet is one, 11 by 10, held by the tub and the grille: into a wall at 30 km/h
it folds up 0.29 m and keeps 0.23; at 50 km/h 0.24, keeping 0.24. A sheet costs about 0.13 ms
a step.

## The air, and bonnets that blow off

A panel with `air = <coefficient>` feels the air of its own motion (D-45): its broadest face is
a plate, pushed square to itself by the dynamic pressure (half the air's density times the
speed squared) times the coefficient (a flat plate's drag face on) times the share of its face
square to the wind, at a quarter of its chord ahead of its middle as the wind runs along it, so a
plate let go tumbles. A sheet with `air` feels it on each triangle. Torn off, it still does. Only
the bonnets have it: nothing else gives the cars a drag, and air on every panel would change
their top speeds.

`sprung = [rise, newtons]` is a hold sprung by folding, on a panel (its mount), on a `pin` (a
latch) or on a sheet (its holds; the sheet then needs `breaks`, what its holds carry in a crash
before they let go, read from its free points' change of momentum less their weight). Once the
panel has been folded up `rise` m above where it was built (read when it lies still against its
car; a sheet's when it is set in a new shape), the air's pull on what hangs on the hold tears it
past `newtons`; less folded, past a hold between that and its rating, the same share less for
each centimetre. What hangs on a hold is all that would come away if it let go; a bonnet's hinge
and its latch pin share the load in a loop, and each then feels the air on its own panel and the
panels that carries. Its weight and a crash's blow stay on its full rating: whole, the sedan's
bonnet hinges carry 334 to 485 N and its latch pin 342 to 453 N, against the bonnet's 15 kg,
stress the hinges' friction locks into the loop and more than the air at 40 mph.

The sedan's, the police car's and the jeep's bonnets are sprung from 0.18 m to 110 N, jeep2's
sheet from 0.25 m. Measured (play's `a_crumpled_bonnet_comes_off_at_speed` and its three
neighbours, and the `hoods_in_the_wind` diagnostic, after D-42's clutch): into a wall at 25
km/h the sedan's bonnet is left 0.21 m up, its top edge 4.9° higher in the driver's view, and
the air tears it off at 70 km/h; the police car's at 40 km/h, 0.27 m and 6.8°, off at 59 km/h;
jeep2's sheet at 30 km/h, 0.28 m and 2.8°, off at 68 km/h. Whole, all three stay on at the most
they reach (153, 188 and 126 km/h), as do the sedan's bonnet knocked at 15 km/h (0.03 m up) and
jeep2's at 20 km/h (its grille in 0.11 m, the bonnet not up). The jeep's bonnet slides back flat in a crash and never rises, so it stays. A
bonnet let go drops through its own car (torn pieces never meet it) to the road and tumbles
away behind.

## Cars of points and beams

The v3 jeep (D-39) is not a file here: it is built in code (`gmat::beam::jeep3`), 159 points
and 718 beams stepped by their own solver, 40 substeps a tick. Every part of it bends and keeps
the bend: the frame's rails, the tub, the bonnet, the axles. Its points are kept off its own
faces and another beam car's, its faces' edges meet the world (a pole cannot pass between two
points), players on foot are pushed out of it, and its engine weakens as it is shoved back
(D-40). Into a wall at 30 km/h its nose is left 0.29 m shorter, at 50 km/h 0.51 m with the
engine 0.13 m back. See D-39 and D-40 for how it meets the world. It stands in the car lot
(D-41), and the shop's terminal builds it.

The v4 jeep (D-46, `gmat::beam::jeep4`, in `beam/jeep4.rs`) is the same kind of car built round
a ladder frame: 169 points and 795 beams, 1,322 kg. Two rails the whole length, braced across,
carry the engine and the axles; ahead of the front crossmember the crumple zone (the bumper on
two crush cans, then the rails' last stretch) takes a crash, and the bonnet, fenders and grille
over it fold with it. The tub's sides come down to a sill at bumper height, a skid plate covers
the engine's underside, and it stands higher on bigger wheels and stiffer springs. Its engine
limps rather than dies (`EngineHurt::Limp`): shoved back on the frame it falls to 35% and runs
on; only its block crushed stops it. Into a wall at 30, 50 and 70 km/h its nose is left 0.15,
0.40 and 0.46 m shorter, the engine whole after 30 and 50 and at 63% after 70 (D-49), and the
car backed 22 m or more in 3 s after; at 90 km/h 0.60 m, the engine at 35%. A beam car's points must be heavy enough for the
solver to leave its stiff beams stiff (`govern`): a light point among stiff beams softens them
all, a spring's too. It stands beside the v3 in the car lot. `cargo test --release -p gmat
jeep4 -- --nocapture --test-threads=1` runs every case on both, side by side.

## A body of one piece, an electric motor

The cyber truck (D-52, `cyber.toml`) is the other way from the crumpling cars: a steel unibody.
`[chassis] hull = [[along, up], ...]` makes its chassis one rigid body of that side view, a
convex outline (z, y against the chassis's centre) carried straight across `size[0]`, Jolt's
convex hull, its centre of mass put at `centre_of_mass` from the chassis's centre; it has no
panels but its seats, so nothing of it crumples or comes off. Its frame's centre is on the
ground as it stands (`attach` 0.64), so its heights are heights above the ground. Play draws
it whole over that one body (`crates/play/src/cyber.rs`, flat faces the page draws as it draws
a beam car's).

`[engine] electric = true` makes the engine an electric motor: its `torque` (N·m at the motor)
from a standstill up to where torque times speed reaches its `power` (kW), that power held
above, fading to nothing from `ELECTRIC_FADE` (0.96) of its top rpm (`rpm = [0, top]`: it does
not idle) to the top; no `over_rev`, and geared straight to its wheels (Jolt's clutch made stiff,
`ELECTRIC_CLUTCH`). Play drives it without a gearbox (`crates/play/src/electric.rs`): W gas, S
brake, the paddles drive or reverse and nothing between (no neutral, D-167), regeneration off
the gas; nothing strains or blows from its revs. `[wheels] inertia` is each wheel's turning parts (kg·m², Jolt's 0.9 by default): at
0.9 the truck's 35-inch wheels, under its motor, spun up and caught again tick by tick.

## Tyres that share their grip, and sticky ones

Jolt gives each tyre its whole grip along and its whole grip across whatever the other does: a
wheel spinning under too much torque still holds its line. `shared_grip = true` in `[wheels]`
shares it (D-110, a friction circle through Jolt's tyre callback, the vendored oxijolt's
`share_tire_grip`): each slip as a share of where its curve peaks, the two together one slip, the
grip at it split between along and across as they are. Below the peak it is Jolt's own; past it a
spinning or locked tyre holds little sideways, and one sliding sideways little along. The muscle
car has it. `grip_along` scales the tyres' grip along (driving and braking) as `grip` does across:
the track car's sticky tyres are 2.2 along and 1.8 across. `peak_along` is the slip ratio at which a
tyre grips most along (Jolt's 0.06; it falls to its sliding grip at 10/3 of that), and a shared grip
reads it: the muscle car's bias-ply tyres peak at 0.15, so a little wheelspin keeps most of their
grip sideways and a burnout keeps little (D-110's addition). `limited_slip` in `[gearbox]` is each
differential's ratio of the faster wheel to the slower past which the torque goes to the slower
(Jolt's 1.4 if not given), 0 for an open differential.

Play's world setting `shared_grip` (D-110's 2026-11-06 addition) decides whose tyres share their
grip as each vehicle is made: 0 none, 1 the files' own (the muscle car's; the default), 2 every
car's but the bus's and the motorbike's (`VehicleFile::share_grip`, which gives up `sliding`, the
other callback: the circle takes a locked tyre's grip across as well). Shared so, a car runs on
its `shared_tyre = { peak_along, grip_along }` in `[wheels]`, a tyre of its kind, read only then:
`peak_along` in place of the file's, `grip_along` if given. The sedan's and the wagon's late-80s
radials peak at 0.11, the police car's pursuit radials and the mini's low-profile ones at 0.09, the
hatch's narrow radials on tall sidewalls at 0.12, the track car's semi-slicks at 0.08, the dually's
39-inch and the cyber truck's 35-inch all-terrains at 0.14 and 0.13, the tuk tuk's small bias-ply
at 0.15, the jeeps' old bias-ply off-road tyres at 0.16, the 18-wheeler's and its trailer's truck
radials at 0.12, the sports saloon's performance radials at 0.11 and the rally car's gravel tyres at
0.16 (D-117). The beam jeeps' tyre (`gmat::beam`) has always shared its grip, a friction
ellipse on its own curve; `beam::Wheel::shared` is off only at the setting's 0.

## Tyres that stand on cars, and tyres that are felt

Every wheel's cast passes through panels (a wheel would rest its suspension on its own fender), so
a wheel driven at a car sinks through its body to its floor. `over_panels = true` in `[wheels]`
(D-132, the monster truck) puts its casts on a layer of their own (`vehicle::OVER_CAST`) that meets
every panel as well, a car's roof, bonnet and doors among them, and never flesh, as no wheel's does
(D-93): its tyres stand on a car's body, and their weight bears on the panel under them, which tears
off as any panel does past its rating. Jolt's tester skips its own chassis but not its own panels,
so a file with it keeps every panel of its own out of its wheels' sweeps (the cylinder from each
attachment point down its longest suspension, a front wheel's turned to its lock); `gmat check`
names any that reaches in. A four-wheeled car's alone.

`parts = [{ at, size }, ...]` in `[chassis]` adds boxes to the chassis's own body, one compound with
its box, its centre of mass where `centre_of_mass` puts it (D-132): Jolt's wheels are casts, not
bodies, so a zombie or a thrown thing would pass through a tyre with nothing in it, and its own
casts never meet its chassis. The monster truck carries a plate in each tyre's outer face where the
tyre stands at rest.

## Flat tyres

A tyre goes flat (D-165, play's `puncture.rs`) to a round or a stroke of the sword through it, and
now and then to broken glass it rolls over; `gmat::vehicle::Built::set_tyre` makes it so in Jolt's
own wheel settings, which Jolt reads every step (the vendored oxijolt's `VehicleMut::tyre` and
`set_tyre`): its radius `FLAT_RADIUS` (0.7) of what it was, so its corner sits lower by as much (a
wheel's cast reaches its longest suspension plus its radius); its grip across `FLAT_GRIP` (0.4) and
along `FLAT_ALONG` (0.6) of its own curves; and a rolling resistance of `FLAT_ROLLING` (0.1) of the
weight on it at `FLAT_AT` (10 m/s), as Jolt's wheel angular damping, which slows the wheel's spin
in proportion to it, so the tyre drags the car back as it rolls. The pull to its side is what those
do; nothing steers the car. A flat at speed carrying a sideways load past `RIM_SIDE` of the weight
on it comes off its rim: the bare rim, `RIM_RADIUS` of the tyre, gripping `RIM_GRIP` both ways.
`debris_proof = true` in `[wheels]` keeps a vehicle's tyres from debris, never from a round or a blade:
the trash trucks', the tow truck's and the monster truck's (the owner: "trash trucks, tow trucks and
monster trucks should be immune to broken glass and debris"). Every Jolt wheel has a tyre to puncture but a tracked machine's and the helicopter's hidden wheels;
the beam jeeps' tyres (`gmat::beam`) do not go flat. A round or a blade meets a wheel as its own
cylinder where Jolt has it now (`Game::tyre_on_ray`), the radius and width the file gives, as it
meets a robot: Jolt's wheels are casts, not bodies. The repair bay's rebuild makes it whole; so does
a hand on it, E held 10 s.

## Where a tyre pushes

Jolt pushes a wheel's spring (and its grip) on the chassis at the point its cylinder cast finds
under the tyre. On level ground a level tyre's whole tread touches, and that point jumps from one
edge of the tread to the other as the chassis rolls by a hair either way (the bus's front wheel's
between 0.899 and 1.141 m across, every other tick): the spring's push swings across the tyre's
width, the chassis rocks on its own wheels at about 15 Hz for good, and in a turn every tyre pushes
at its outer edge, which props the lean by about the tyre's half-width times the weight. Every
wheeled vehicle does it (D-168's additions); the small ones still fall asleep, the bus, the dually
and the 18-wheeler's tractor never did. `tread_middle = true` in `[wheels]` puts each tyre's push at
the middle of its tread as it stands at mid travel, fixed to the chassis (Jolt's suspension force
point): theirs; it changes how a vehicle leans (the bus 1.1° more in every turn, as its springs say).
Since D-204 the everyday cars have it too, all but the jeep, the cyber truck, the cyber cop, the
track car, the roadster, the roadcop and the pickup (open there), and the cars that stood on their bump stops have springs sized for their
whole weight: Jolt springs each wheel for the chassis's own mass, not the panels welded to it, so a
file's `frequency` is the game's (0.85 of it) for the chassis alone; the sedan's, the hatch's, the
police car's, the muscle car's and jeep2's are set so each axle stands where that frequency would put
it under the car's whole weight, `attach` raised so the car stands as high as before. `front_anti_roll` in `[wheels]` gives the front axle's bar a
stiffness of its own (the 18-wheeler's tractor, whose last axle's inside wheels lifted early with
its treads pushing at their middles); none, the same as every other axle's (`anti_roll`).

## Tracks, wheels of two sizes, a governed diesel

D-142's machines added these, each off by default, so every file before them builds and drives as it
did (gmat's `the_files_drive_as_they_did` and `the_files_wheels_are_as_before_tandems`).

`kind = "tracked"` is Jolt's tracked vehicle: two tracks, each over road wheels at the places
`[tracks] along` gives (front to back, the same both sides), `[wheels] track` apart, of `[wheels]
radius` and `width`, sprung by `[wheels] suspension`, `frequency` and `damping`; the engine turns
each track by its `driven` wheel (its sprocket) through the gearbox and `[gearbox] final`, braked by
`[wheels] brake` a track. `friction = [along, across]` is the track's grip (Jolt's 4 and 2), against
the ground's as a tyre's is; `inertia` its links' and wheels' turning parts about the sprocket
(Jolt refuses a track heavy against a hull that rolls easily: the bulldozer's 30 kg·m², not 45, so
its track frames' weight is in its hull as `[chassis] parts`). The steering is the tracks' speeds
against each other (`vehicle::track_ratios`): straight ahead both at the drivetrain's, the inside
one slower in a turn, stopped at two thirds of the steering and running back at half the outside
one's speed at its end, so it turns near the spot. Jolt drives a track by its own speed and reads
the engine's revs from it; under a crawler's torque a track slips far past the ground's speed and
back each tick, so the game reads the engine's revs from the faster track's speed over the ground
(play's `drive_with`) and Jolt's own limiter is not used.

`front_radius` and `front_width` in `[wheels]` size the front pair apart from the rest (a car's
alone): the roller's wide drum in two halves. A smaller front wheel hangs as
much lower from its attachment point, so the chassis stands as it would on wheels all alike; play
reads each wheel's own size where it presses flesh (`VehicleFile::wheel_size`).

`[engine] rated` is a diesel's speed governor: the gas eased shut from that rpm to 5% over it, its
high idle under the red line's limiter, so a machine runs at its rated speed under any load all day
and never reaches its red line by itself (only the road can drive it there, a gear down too low).

## A bus to walk about in

The school bus (D-111, `bus.toml`) is a Jolt car like the sedan, built so players can stand and walk
in it while it drives: its chassis is the ladder frame, and its floor, steps, seats, walls, windows
and roof are panels, which Jolt's characters stand on and walk against (a beam car is not in Jolt's
world). Play carries a walker on any vehicle's body at that body's velocity under their feet, its
turn included, as far as their footing reaches (`crates/play/src/riding.rs`); the bus's folding
door, its emergency door and where E takes its wheel are `crates/play/src/bus.rs`. Its walls below
the windows stand on `bend` joints about the sill, so a car in its side folds them in.

The bus's `[chassis] drag` (D-112's) is 0.035: Jolt's 0.05 goes with the mass and drag does
not, and the bus weighs about 9.5 sedans and drags about 6.8, so 0.71 of it.

A spring's `frequency` is Jolt's, set for the chassis's own mass as each wheel feels it, its turn
included; a chassis that is a narrow frame under heavy panels gets springs far softer than its
weight needs. The bus's sat on their stops at 1.3 and 1.6 Hz, rigid, and its kerbs threw it over
(D-111's addition): at 2.2 and 2.6 it stands in the middle of its travel. Its anti-roll bars are
off: Jolt hands a bar's push to the springs as a speed, so a bar acts far harder than its number,
and the bus's 40,000 bucked it off the ground on stiffer springs, as the 18-wheeler's 30,000 pumped
the rig (D-112). A file's springs are worth checking standing (play's `bus_weight` prints the
bus's, each wheel's spring and whether it is on its stop). The cars built as the sedan is sit on
their stops too, standing and driving straight (D-110's addition): the wagon and the mini were the
first set for their weight (D-109's addition), the wagon at 2.6 Hz behind and 2.8 in front, the
mini at 2.8 and 3.2, each standing in the middle of its travel, damped at 0.9; the wagon has no
anti-roll bar and the mini one of 300. Play's `sprung_numbers` prints a car's springs standing,
straight and through a held turn, and `rides_on_its_springs` holds them. The sports saloon and the rally car (D-117) were built so: most of their weight in the chassis, springs stiff for it, bars of 150 (play's `sport_table` prints each wheel's spring standing, the most on their stops straight at 60 km/h and in a held turn, and the lean).

## Hydraulics

`[hydraulics]` (D-141, the lowrider) puts a hydraulic ram under each wheel's spring, in series with
it (`crates/gmat/src/powered.rs`'s `Ram`, tended before each step by `Built::tend_motors`): `stroke`
its travel (m), `force` the most it pushes with (N, the pump's pressure on its piston), `pump` how
fast its pump drives it out (m/s), `dump` how fast its dump valve lets it back in (m/s), and
`front_force`, `front_pump` and `front_stroke` for the front rams where they differ. `spin_up` is how
long a pump's motor takes to come up to its speed, s (D-141's addition; 0 at once), the ram going out
at the pump's speed times how far up it has come, so a short press moves it a little and slowly and
a long one all the way and fast; `spin_down` how long it takes to run down once let go, a press
before then picking up where it has run down to. A ram out by `x` moves its
spring's seat down `x`: Jolt's wheel's longest suspension is the file's plus `x` (the vendored
oxijolt's `set_suspension_lengths`), so the spring's natural length and the wheel's droop grow with
it and the spring pushes the car up with its own force. The ram pumps only while its spring's push
on it over the last step is under its `force`; its valve shut, it holds; dumped, it goes in only
while its wheel carries a load, the car's weight pushing the oil out, so a wheel thrown off the
road hangs at the ram's length. Its valves are the game's to set (play's `lowrider.rs`, its
switches); none is set in a scenario yet. A four-wheeled car's alone. The game keeps such a car's
own dampers (every other car's are 0.7 or more): against 0.7 the rams' hop lifted the front wheels
2 cm. Nothing else changes for a file without it.

## Two motors, and thrusters

The roadster (D-145, `roadster.toml`) is an electric car (`[engine] electric = true`) built as the
sports saloon is, panels and all. Its two rear motors are one engine to Jolt through an open
differential (`[gearbox] limited_slip = 0`); play's `roadster.rs` moves torque between the rear
wheels as a motor at each would (the vendored oxijolt's `add_wheel_spin`: equal and opposite on the
two wheels, so the differential's engine side is as it was). Its cold-gas thrusters are play's, not
the file's: forces on the chassis at their nozzles each tick, from the air in its `tank` panel, so a
vessel torn off feeds nothing. Its suction fans (D-145's second step) are play's too: a force down
through its floor from the pressure under its skirts, worked out from the gaps under them, its
floor's height and suspension the file's. Nothing else changes for a file without them.

## A helicopter

`kind = "heli"` (D-134, `crates/gmat/src/heli.rs`) is a vehicle that flies: no `[wheels]`,
`[engine]` or `[gearbox]` (Jolt's vehicle needs them, so `load` gives it four small wheels inside
its skids that never reach the ground, and an engine never in gear), and four sections of its own:

- `[skids]`: two tubes `track` m apart, `length` m long, their middles `ahead` m along, their
  bottoms `bottom` m under the chassis's centre, `tube` m thick; boxes of the chassis's own body
  (`load` adds them to `[chassis] parts`), and they stand on the ground. Its cross tubes and legs
  are the file's own `[chassis] parts`.
- `[rotor]`: the panel that is the rotor (`panel`, a box from tip to tip along its x, its length the
  rotor's diameter, both blades and the hub in one body), hung on a hinge about the mast whose
  limits are a whole turn and which has no motor of its own: its engine is the rotor's `power` (kW
  at sea level, falling with the air's density) through a governor at `rpm`, `spin_up` N·m while it
  spins up, its drag `friction`, its `brake`. The blades' `chord`, `lift_slope`, `drag`, `stall`,
  the collective's `pitch` (degrees at three quarters of the radius), the cyclic's most `tilt`, the
  `lock` number (how the disc lags the airframe's pitch and roll) and a hingeless `hub`'s moment are
  its lift's, by blade element and momentum theory each tick. `blade_root` (N·m) is what a blade's
  root holds in bending in the rotor's plane, from its section and its metal; a strike that needs
  more snaps it. `mast` (m) is the mast's length, for a blade left alone flung round it: the mast
  holds the rotor panel's `twist` in bending and `breaks` in shear. Jolt turns no body faster than
  450 rpm: `gmat check` says if `rpm` is too near it.
- `[tail_rotor]`: the panel it is (torn off, it pushes nothing), its hub `at`, the way it pushes the
  tail at a pitch above 0 (`axis`), its radius, blades and chord, its `gear` over the main rotor's
  speed, its `pitch` at the pedals' ends.
- `[airframe]`: its drag as flat plates (m², drag coefficient times area) `front`, `side` and `top`,
  of which the fin's and the stabiliser's are at the tail (`fin_at`, `stab_at`).

The rotor's own layer (`vehicle::BLADE`) meets nothing in Jolt: what its blades meet, their sweep
strikes (each blade's line every 0.05 radians of its turn through a tick), the impulse no more than
its root carries. Off its mast it is made again on the panels' layer. The game flies it its own way
(`crates/play/src/heli.rs`): the keys and the mouse through its assist, its rotor through flesh.
The robots' attack helicopter (D-205, `gunship.toml`) is another file of the same kind, flown by
its robots through the same assist (play's `gunship.rs`).

## Bikes

`kind = "bike"` makes Jolt's motorcycle with everything that would hold it up switched off:
no lean controller, no lean spring, no steering limit by lean, no pitch and roll limit. Its
tyres are round across (Jolt's cylinder cast with its edge rounded by half the width): with
the cars' near-square edge the riderless bike stood on its tyre edges, 3° and back. The fork
is raked back `rake` degrees, and the front wheel steers about it.

A `[rider]` names the panels that are its body (`panels`, the first one its seat on the bike)
and the most it leans the bike into a turn (`max_lean`, degrees). A scenario's `steer` asks
it for a lean: -1 is its most to the left. It keeps the bike up the way a rider does, by
steering: into the lean as much as a turn at that lean takes (v²/R against g·tan lean, and a
steer of about the wheelbase over R), more for leaning past what it wants and for falling
further, and a slow trim for a lean it keeps missing. To lean in it first steers out;
counter-steering falls out of the same rule. Its hands move the bars in 0.06 s. It can only
do this moving, and only while its seat panel is still on: thrown off, it lets go of the bars
and the throttle shuts. A scenario's `rider = false` leaves its panels off.

The e-bike (D-119, `ebike.toml`) is a bike on an electric motor (D-52's `electric = true`): a
weak hub motor geared straight to its back wheel, nothing left in it past its top rpm, so W takes
it slowly to about 40 km/h on the flat and gravity takes it faster downhill. Its rider is the
motorbike's three welded panels, three quarters of what moves; Jolt springs each wheel for the
light frame alone, so its `frequency` is high until the rider's weight leaves the springs in their
travel. `[chassis] sleeps = true` lets its chassis and panels fall asleep in Jolt in a `gmat` scenario
(every other file's stay awake there; in the game every vehicle set down standing is let sleep
whatever its file says, and one that comes to rest later after 5 s, D-168, `play::sleep`): a
sleeping vehicle wakes to a touch, not to its driver's input, so whatever
drives it must wake it (play's `drive_ebike` does while it is ridden). Play drives it its own way
(`crates/play/src/ebike.rs`): no key, a freewheel off the gas and past 0.95 of the motor's top,
the battery, and a rider who asks for no more lean than its bars can hold at its speed.

Bolt-on kits (D-158, `kits/README.md`) add panels to a file when a car is built at a station:
`gmat::kit` places them against the file's own nose, tail or roof and its ground, and play builds the
car again where it stands with them.

| file | what |
|---|---|
| `jeep.toml` | an open-top 4x4 in the Willys and CJ mould: 1,164 kg, 150 N·m, four gears, 26 panels (22 until D-144), a crumple zone |
| `sedan.toml` | a boxy late-80s sedan: 1,132 kg, 220 N·m, rear drive, five gears, 40 pieces (since D-144), crumple zones front and back, a folding bonnet and boot lid, doors that swing |
| `jeep2.toml` | the jeep rebuilt (D-27): 1,134 kg, 170 N·m, five gears, 36 pieces and a sheet (since D-144): a bending frame, a crumpling nose, a folding bonnet, a fold-down windscreen, a drop tailgate |
| `motorbike.toml` | a road bike, 246 kg with its rider (a mannequin of three boxes, thrown off by 6 kN), 80 N·m, six gears, 0 to 89 km/h in 5 s |
| `cyber.toml` | the cyber truck (D-52): a stainless-steel wedge of a pickup, one rigid body, 3,100 kg; an electric motor to all four wheels, 1,250 N·m and 520 kW through 9 to 1, no gears |
| `semi.toml` | the 18-wheeler's tractor (D-112): a long-nose conventional, 7,559 kg, a 1,400 N·m diesel red-lined at 2,100 rpm and governed at 105 km/h, eighteen gears, its torque limited to 26 kN·m at the axles in the low ones, ten wheels (a steer axle and a tandem of driven axles on duals); it pulls `trailer.toml` |
| `trailer.toml` | the 18-wheeler's trailer (D-112): a 53 ft box van, 27,660 kg loaded, eight wheels on a tandem at its tail, no engine |
| `dually.toml` | a lifted crew-cab dually (D-53): 4,059 kg, 560 N·m diesel red-lined at 3,300 rpm, five gears, 4WD on six 0.5 m tyres, a steel V-plow 3 m across that L raises on a powered hinge (D-137), 56 pieces (53 until D-144); in the game 0 to 100 km/h in 20.4 s, and down a street at 40 km/h it put four cars parked across it off to the sides |
| `wagon.toml` | the sedan as a station wagon (D-109): 1,265 kg, its front, floor and drive, a long roof to the back, a tailgate hung at the roof with its glass, a load floor behind; 36 pieces; on springs set for its weight and no anti-roll bar (D-109's addition) |
| `hatch.toml` | a short early-80s hatchback (D-109): 886 kg, 3.84 m, a 90 N·m four revving to 6,800 rpm, front drive, five gears, 36 pieces; in the game 0 to 100 km/h in 12.73 s and 124.3 km/h at the top (the sedan 9.77 s and 152.7) |
| `mini.toml` | a little two-door city car, light but solid (D-109, made smaller than the hatch in its 2026-11-06 addition): 816 kg, 3.08 m long and 1.46 m wide on a 2.05 m wheelbase, 145 N·m, front drive, six gears, 40 degrees of lock, its rear tyres gripping more than its front; welds about 1.8 times the sedan's, stiffer crush mounts, its lamps in the bonnet |
| `tuktuk.toml` | a tuk tuk (D-109): three wheels (`front_wheels = 1`), handlebars, 366 kg, a 15 N·m single to 7,500 rpm, four gears, a canopy on posts, a bench for two; in the game 0 to 60 km/h in 10.57 s, 80.5 km/h at the top, and thrown to full lock at 40 km/h it goes over |
| `muscle.toml` | a 1970s muscle coupe (D-110): 1,760 kg, a 420 N·m V8 to the rear wheels through four gears, tyres that share their grip, 37 panels, two long heavy doors; full throttle from a standstill spins its tail round |
| `trackcar.toml` | an exposed-frame track car (D-110): 597 kg, open, a 210 N·m four behind the seats to the rear wheels through six gears, sticky tyres, 21 panels and its tubes drawn on them, its frame's front end bending up and staying bent once its nose has crushed all the way, the front wheels turned by its bend aside; in the game 0 to 100 km/h in 3.23 s |
| `ebike.toml` | a city share e-bike (D-119): the heavy step-through kind, 26 kg, 102 kg with its rider; a 40 N·m, 0.75 kW hub motor in its back wheel, no gears, its battery in the down tube, a basket, mudguards, a rack, lamps and a display on its bars; W held from a standstill, 25 km/h at 7.27 s and 41.9 km/h after 60 s; it may sleep in its rack |
| `bus.toml` | a full-size school bus (D-111): about 11,200 kg, a diesel of 560 N·m (1,008 in the game) red-lined at 2,600 rpm, six gears, rear drive on six tyres, 108 pieces and a sheet-metal bonnet; players walk about inside while it drives |
| `saloon.toml` | a late-80s two-door sports saloon (D-117): 1,191 kg, a 230 N·m four revving to 7,200 rpm, rear drive, a close-ratio five-speed, firm springs it sits on, wide arches; in the game 0 to 100 km/h in 6.45 s (the sedan 8.42) |
| `rally.toml` | a hatchback rally car (D-117): 1,276 kg, a turbo four of 290 N·m to all four wheels through open differentials, six short gears, long stiff springs on gravel tyres, a roll cage drawn inside, a pod of four lamps; in the game 0 to 100 km/h in 3.97 s (the track car 3.23); it waits at the first trailhead |
| `pickup.toml` | a compact late-80s pickup (D-118): 1,539 kg on a ladder frame (1,881 until its addition), a 185 N·m turbo diesel red-lined at 4,400 rpm, five gears, 4WD, a bench for two and an open bed; heavy-gauge panels on strong welds, stiff crush mounts, frame ends bending only past 100 and 90 kN·m, a bull bar 0.55 m ahead of the engine (a deep bumper as far forward since D-144), sills and blocks in its tyres under its sides; in the game 0 to 100 km/h in 19.98 s and 109.8 km/h at the top (lighter: 23.63 s and 108.7 before), and into a wall at 30, 50 and 80 km/h, square or half on, nothing came off and its engine kept all its power, lighter at 50 and 80 the same |
| `van.toml` | a high-roofed windowless panel van (D-118): 2,100 kg, a 220 N·m petrol V6 to 4,800 rpm, five gears, rear drive; glass in its cab alone, a bulkhead, a cargo box a player stands in, twin back doors and a side door on hinges their motors swing (play's `van.rs`, E by look); in the game 0 to 100 km/h in 20.40 s and 113.9 km/h at the top |
| `monster.toml` | a monster truck (D-132): 4,541 kg, tyres 1.68 m tall and 0.86 m wide on springs of 0.8 m travel in the game, 3.76 m across its tyres, a blown V8 of 1,860 N·m (3,348 in the game) let through whole in first and a third of it in second and third (`gear_torque`, D-137), to all four wheels, a light body high up on posts; its tyres stand on cars and a parked sedan's roof tears off under them; no turn tried rolled it; in the game a wheelie from a standstill in first (both front wheels off 1.22 s, its nose up 22.8°), 0 to 100 km/h in 5.30 s and 128.2 km/h at the top; it waits on the race track's grass inside the north gate |
| `dump.toml` | a medium-duty dump truck (D-133): 8,232 kg, its weight low (D-137), a 600 N·m straight-six diesel red-lined at 2,600 rpm and governed at 100 km/h, five gears, rear drive on six tyres 1.4 m tall, duals behind; a steel bed on a powered hinge at its back edge (`motor`), tipped to 50° in 10.33 s with L at the wheel (play's `dump.rs`), a tailgate that drops as it rises; in the game 0 to 60 km/h in 14.55 s and 70.4 km/h at the top, no wheel off the ground with six tonnes in its bed and the keys' D held at 40 km/h, and its hoist lifts 9,070 kg spread over its floor |
| `heli.toml` | a two-seat helicopter (D-134, `kind = "heli"`): 464 kg on skids, a 90 kW piston engine spinning a two-bladed rotor 8.5 m across at 400 rpm on a hinge's motor, a tail rotor on a boom; flown by its rotor's lift, its tail rotor's push and its drag as forces each tick (`gmat::heli`, play's `heli.rs`); its blades cut zombies and snap on a wall; in the game it hovers on 55.0 kW, climbs 4.03 m/s as its assist asks and 7.16 at its best, and reaches 97.1 km/h with its assist's 15° of tilt; it waits on a pad north of the town |
| `gunship.toml` | the black robots' attack helicopter (D-205, `kind = "heli"`): an armoured tandem cockpit on skids, stub wings, a chin turret of two chain guns (turned and fired by play's `gunship.rs`), 900 kW of turboshafts spinning a two-bladed rotor 11 m across at 400 rpm, a tail rotor on a long boom; its two robots drawn in its seats, their 400 kg in its chassis; behind the world's `gunship` setting, on a pad in the base |
| `lowrider.toml` | a late-60s two-door luxury hardtop on hydraulics (D-141): 2,603 kg, a 500 N·m big-block V8 to the rear wheels through three gears, small wheels on whitewalls; a ram under each spring lifts it 0.25 m, a tap at the front throws its front tyres 0.218 m off the road, and the back and one side up it stands on three wheels |
| `roadster.toml` | an electric supercar of 2026 (D-145): a two-seat wedge with butterfly doors and a T-top, 1,690 kg, two rear motors of 1,000 kW together through one reduction, semi-slick tyres; cold-gas thrusters (play's) push it from behind, lift its corners in the air and press it round a corner |
| `roadcop.toml` | the police roadster (D-145's addition): the roadster black and white, a light bar across its roof that flashes red and blue, its siren on L; the same weight |
| `cybercop.toml` | the police cyber truck (D-191): the cyber truck black with white doors, a light bar on its roof's back slope that flashes red and blue, its siren on L; the same weight; not on any list, the robots drive it now and then |
| `limo.toml` | the stretch limo's front half (D-155): a full-size SUV stretched to 10.55 m, all black, a raised roof over a long riders' room you stand in, 4,622 kg with its back half, a 560 N·m V8 (1,008 in the game) to the middle axle through four gears; welded at the break to `limo_rear.toml` by a joint that snaps under a hard enough blow (play's `limo.rs`); in the game 0 to 100 km/h in 21.32 s, 134.0 km/h at the top, a turning circle of 27.8 m |
| `limo_rear.toml` | the stretch limo's back half (D-155): the riders' room, a door each side, a bench of three across the back; one axle at its tail (`front_wheels = 0`), braked by the front half's pedal and steered against its front wheels at a walk |
| `dozer.toml` | a mid-size crawler bulldozer (D-142, `kind = "tracked"`): a straight blade 3.4 m wide on push arms that its powered hinge raises and lowers (Z and X held at its seat, play's `works.rs`), a governed six-cylinder diesel, three gears; it turns on the spot by its tracks and pushes what it meets by contact alone |
| `roller.toml` | a single-drum steamroller (D-142): a smooth drum 1.5 m tall in two halves in front (`front_width`), both drum and tyres driven, a governed diesel, two speeds; its drum and tyres stand on panels (`over_panels`), crushing a zombie under them by the tyres' rule and tearing a car's roof off when it rolls up onto one |
| `utility.toml` | a small open utility trailer (D-158): a steel bed 1.5 by 2.4 m with low sides and a tailgate, two small axles close together, no engine (`drive = "none"`), a tongue to a coupler 0.52 m over the ground and a jack leg; the trailer hitch kit (`kits/hitch.toml`) tows it by a ball joint |

The everyday cars' retro-futuristic look (D-144): the jeeps, the sedan, the police car, the pickup
and the dually as 1985 to 1995 drew the 2030s. Their noses are wedges (the bonnets and wings
sloped down to a slit of lamps over a shallow grille; the jeep v2's sheet bonnet as it was), and
bodies are added at the end of each list, so no earlier body moved: the jeeps' glass wind wings and
wings (their smoked glass targa roofs taken off by D-153, their 8 kg back on the chassis); the sedan's and the police car's tail fins and wing; the
pickups' buttresses from cab to bed and wings, the pickup's wing in the place its bull bar had (its
front bumper now as deep and as far forward as the bar, with its mass, crush and strength). Each
weighs what it did with its centre of mass where it was (the added mass taken off the chassis, but
the sedan's and the police car's from their quarters and boot lid and the jeep v2's from its roll
cage and seatbacks). The paint, the bands and stripes, the lamp bars, the
canopy's smoked glass on the steel roofs and the wheels are drawn (`crates/play/src/retro.rs`).

## A wheel-lift

The tow truck (D-147, `tow.toml`) carries a wheel-lift: an arm hung on a powered hinge under its
frame's tail (`hinge.motor`, as the dump truck's bed), down at its stop with its crossbar a hand's
width over the road, lifted by its motor. Nothing in the file takes hold of a car: play's `tow.rs`
backs the crossbar in under a car's nose or tail, just short of its wheels, joins the crossbar to the
car's chassis there (a ball joint, the wheel grids' grip, rated in play) and lifts; the car rolls
behind on its other wheels. Why not a tilt bed: Jolt's wheels find the ground by casts that pass
through panels, so a car on a bed that is a panel sinks through it to its own floor; and a car on a
chain swings into the truck at every stop.

## Its own keys

`keys = [["L", "the siren on, off"]]` (top level, D-162) lists the keys a vehicle has beyond the ones
every vehicle has (WASD, the mouse, E, Q, the paddles, Space), as `[key, what it does]`. The file only
says them: what a key does is play's (`drive`, the vehicle's own module). The game sends them with the
vehicle's objects, a vehicle that drives itself adding its hand-back, and the page lists them, with
each bolt-on kit's (`kits/README.md`), low at the left for a few seconds each time someone gets in.

## A petrol tank, and fire

Every vehicle with a fuel engine carries petrol (D-188, play's `fire.rs`): half a tank, a litre for
every 30 kg of its chassis, under the rear of its floor unless its file places it. It tears when the
vehicle blows up (D-30), when its own fire heats it past 250 °C, or in a bad crash (D-188's
addition): a change of velocity within a quarter second past the world's `crash_fire` struck at the
back or a side; struck at the front, its engine bay catches instead. The petrol runs out into a pool
on the road that burns. An electric carries none.

```toml
[tank]                          # where its tank is and what guards it (optional)
litres = 40                     # what it holds full (the game fills half)
at = [0, -0.22, -1.48]          # its middle against the chassis's centre, m
guard = 0.25                    # m a crumple panel round it (within 0.6 m, no higher) is pushed in
                                # before it reaches the tank and tears it
```

A file that places its tank tears it by its crumple, not by the crash's change: the hatchback's
sits behind its rear axle with only its rear bumper's crumple mount behind it.

The petrol runs out over 4 s onto the road under the tank, where it stays (fire2): a car still
moving leaves a trail of pools a metre or more apart, at most twelve, each catching from the next.

An electric's pack (fire2) sits under its floor: it heats with what its motor gives (held at or
near full power about a minute, it sparks, then its cells run away and burn, hot and long), and a
crash past one and a half times `crash_fire` crushes it, shorting its cells. Nothing in its file
sets this: the motor's `power` sizes its cooling.

```toml
open = true                     # its riders sit in the open air (an open top, open sides): the wind
                                # of its speed reaches them and puts out a fire on them (fire2);
                                # a bike is open anyway, a car whose roof panels are all gone too
```
