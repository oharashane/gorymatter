# Kits

A kit is a text file: parts bolted onto a vehicle at a bolt-on station (D-158). The owner, 2026-11-11:
"maybe stuff that we already have code for (like adding blades or cold air boosters to other cars? or
plows, or trailer hitches?), maybe stuff we dont have yet?". Fitting costs nothing and is done at once.

A kit's panels are vehicle panels (`vehicles/README.md`): welded, hinged or powered as any panel is,
added at the end of the vehicle's list, and the vehicle is built again where it stands with them
(`gmat::vehicle::spawn` welds every panel when it builds a vehicle). `gmat::kit` reads the files;
play's `kits.rs` runs the stations and what a kit does once on.

```toml
name = "plow blade"            # what the station's menu calls it
about = "..."                  # a sentence for the menu
mount = "front"                # front, rear, roof, bonnet or middle: what its coordinates are against
slot = "springs"               # what it takes up (its mount unless given): one kit a slot
width = 2.17                   # the vehicle width it is drawn for (front track plus a tyre), m;
                               # on another it is scaled by that width over this (0.6 to 1.25),
                               # its masses by the square; none: as drawn
keys = [["L", "the plow up, and L again down"]]   # for the help and the reminder as you get in (D-162)
front_springs = 1.4            # the front springs' frequency times this (optional)
damping = 0.25                 # its dampers' ratio (optional)
hydraulics_mass = 2603         # the mass its [hydraulics] forces are for (optional)
stub = "why it waits"          # listed, never fitted (optional)

[fits]                         # what it goes on
kinds = ["car"]                # vehicle kinds (car alone unless given)
wheels = [4]                   # wheel counts (any unless given)
models = ["pickup"]            # only these (any unless given)
not = ["bus"]                  # never these
clash = ["plow_frame"]         # not on a vehicle that has one of these panels already

[points]                       # points the game works it by, against the mount
ball = [0, 0.52, -0.26]

[hydraulics]                   # rams under the springs, as a vehicle file's (optional)

[gun]                          # a mounted gun (D-163, play's `mounted.rs`; optional): its turning and
yaw = "kit_cg_yaw"             # elevating panels (powered hinges), its rate of fire, spin-up, reach,
pitch = "kit_cg_gun"           # spread, heat a round, cooling a second, the heat it fires again at,
rpm = 1200                     # and `turret`, the passenger seat of its gunner (none: the driver's);
spin_up = 0.5                  # it fires from `points.muzzle` along its barrel
reach = 250
spread = 0.01
heat = 0.009
cool = 0.25
resume = 0.35

[[panel]]                      # panels, as a vehicle file's
```

Where the mounts are, in the chassis's frame (+X its left, +Z its nose): `front` is the middle of the
vehicle's furthest-forward panel's face at the ground's height under it standing, a kit's `z` running
on forward and its `y` up from the ground; `rear` the same at the back, `z` running back as it goes
negative; `roof` the top of its roof panel over that panel's middle; `bonnet` the top of its bonnet's back
half (`bonnet_rear`, else `bonnet`) over its middle (D-163); `middle` the chassis's centre.

| file | what |
|---|---|
| `plow.toml` | the dually's V-plow on a powered hinge, L raises it (play's `plow.rs`) |
| `hydraulics.toml` | the lowrider's rams under all four springs, its switches (play's `lowrider.rs`) |
| `hitch.toml` | a receiver, ball mount and ball, and a small trailer to tow (`vehicles/utility.toml`) |
| `boosters.toml` | the roadster's cold-gas thrusters: a stub until the roadster is in the game |
| `winch.toml` | a drum on the tail and a hook on 12 m of rope: T, G, V |
| `saw.toml` | a two-bladed bar spun on a mast on the roof: Y |
| `cowcatcher.toml` | a steel V low on the nose with three spikes |
| `chaingun.toml` | a rotary gun on the bonnet, aimed where the driver looks, fired with the left button (D-163) |
| `turret.toml` | a roof turret and a gunner's seat a passenger takes with E: the mouse aims, the left button fires (D-163) |
