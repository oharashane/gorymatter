# Vehicles

A vehicle is a text file: the chassis, four wheels on two axles, the engine and gearbox, and
the panels. `gmat check vehicles/<name>.toml` lists every problem in one; a scenario puts it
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

| file | what |
|---|---|
| `jeep.toml` | an open-top 4x4 in the Willys and CJ mould: 1,164 kg, 150 N·m, four gears, 22 panels, a crumple zone |
