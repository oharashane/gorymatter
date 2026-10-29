# Vehicles

A vehicle is a text file: the chassis, four wheels on two axles (a bike's two, one behind the
other), the engine and gearbox, and the panels. `gmat check vehicles/<name>.toml` lists every problem in one; a scenario puts it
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

A panel with `crush = [travel, force]` stands on a slider along the vehicle's length instead
of a weld: it gives when pushed back with more than `force` newtons, up to `travel` metres,
and stays where it was pushed (Jolt's slider friction: a crash box that crushes at a steady
force). Its mount tears off as a weld does, from the force across the slider or, once its
travel has run out, along it. The jeep's frame ends 1.3 m ahead of its centre and its nose
(bumper, grille, engine, the bonnet's front half, the front fenders) stands ahead of that on
crush mounts: into a wall at 29 km/h it crushes 0.37 m, at 59 km/h 0.40 m.

`[engine]` takes `inertia`, the engine's turning parts in kg·m² (Jolt's 0.5 by default, a
car's flywheel), and `shift = [up, down]`, the rpm the gearbox shifts at (Jolt's 4000 and
2000). Through first gear the inertia weighs like hundreds of kilograms: at 0.5 the bike took
8 s to 50 km/h, at its own 0.1 it takes 3. A panel can sit `on = "<id>"` another panel
(an earlier one) instead of the chassis; it is welded to that one and leaves with it.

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

| file | what |
|---|---|
| `jeep.toml` | an open-top 4x4 in the Willys and CJ mould: 1,164 kg, 150 N·m, four gears, 22 panels, a crumple zone |
| `motorbike.toml` | a road bike, 246 kg with its rider (a mannequin of three boxes, thrown off by 6 kN), 80 N·m, six gears, 0 to 89 km/h in 5 s |
