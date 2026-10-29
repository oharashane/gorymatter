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

| file | what |
|---|---|
| `jeep.toml` | an open-top 4x4 in the Willys and CJ mould: 1,164 kg, 150 N·m, four gears, 21 panels |
