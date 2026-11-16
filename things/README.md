# Things

A thing is a text file: a prop of the world, its parts, what holds it, what it does. The owner's
plan for the sandbox (2026-11-07, D-127) made this the foundation: "Turning every kind of thing
into a text file is the step that unlocks the rest." Props came first, "cheapest and the most
numerous"; guns and tools, creatures' tunable numbers and buildings as sections follow in the
same format. `gmat check things/<name>.toml` lists every problem in a file, then builds it, drops
it free from 2 m onto a floor and says how it landed and how long it took to settle.

The town's generator places these files by name: a booth is `things/booth.toml` drawn where the
generator puts a booth, a block of rubble is `things/debris.toml` with the three sizes the
generator drew, a lamp post is `things/lamp-post.toml` with its arm out over the road. The game
reads a file when a thing spawns, never every tick, and reads it again when it has changed on
disk (a check of its modification time at the spawn): on the dev server an edit shows at the
next spawn. The town itself is laid out once, when the server starts.

## The file

```toml
# What it is, in a sentence or two, and the decision it comes from.
name = "booth"                 # its file's name
about = "A phone booth: 300 kg of steel bolted down at its corners."
material = "metal"             # metal, wood, concrete, glass or flesh: what it sounds like
fuel = "wood"                  # what it burns as, if it burns (D-188): wood, paper, cloth, rubber,
                               # plastic, petrol or flesh; none, and it does not burn (optional)
friction = 0.6                 # its surface's (0.6 unless given)
mass = 300                     # kg, the whole thing; or `density = 600`, kg/m³ over its parts
                               # as built; or neither, and each part gives its own `mass`

[dimensions]                   # what a placer may set, each with its default (optional)
height = 1.3

[[part]]                       # a box (the default) or a cylinder
id = "box"
shape = "box"
size = [0.9, 2.15, 0.9]        # full extents, metres; a cylinder's [diameter, height, diameter]
at = [0, 1.075, 0]             # its middle against the thing's origin (or its pivot, with offset)
offset = [0, 0, 0]             # from `at` to its middle, in its own turned frame (optional)
turn = [0, 0, 0]               # degrees about its own x, y and z: the yaw first, then the
                               # pitch, then the roll (optional)
colour = "phone"               # the page's colour slot (the material's name unless given)
sides = 8                      # a cylinder's drawn sides in the town (8 unless given)

[[joint]]                      # what holds it (none: free)
kind = "weld"                  # a weld; hinge, slider and rope come with the next families
part = "box"
to = "world"                   # or another part's id
at = [0, 0, 0]                 # against the thing's origin
breaks = 25000                 # N it carries, averaged over three ticks, before it tears
twist = 30000                  # N·m (a third of `breaks` unless given)

[[behaviour]]                  # from the fixed menu below, with its numbers
kind = "lamp"
```

Any number in a part's `size`, `at`, `offset` or `turn`, or a joint's `at`, may be an expression
over the file's dimensions in quotes: `"height / 2"`, `"-(reach + 0.06)"`, with `+ - * /`,
brackets and the dimensions' names. With the file's own dimensions the file is one typical
thing, which is what `gmat check` tries and a scenario places; a placer sets some or all of them
and gets the thing it wants. A mast's file is every mast, 5 to 9 m; a tree's file is every tree,
its three branches each a length, a yaw, a tilt and a height up the trunk.

The thing's origin is where a placer sets it down: a held thing's hold (a post's foot on the
ground, a board's back on the wall, an awning's edge at the wall), a free thing's middle or its
foot. A thing on a wall faces +z out from it. Every part is one body with the others; the body's
mass is the file's, or its density times the parts' volumes as built, so a bigger block of
rubble is heavier. A weld to the world is judged each tick as a vehicle's panel's is (D-29, D-102):
the force and torque it carries, averaged over three ticks, against `breaks` and `twist`; then it
is free, and its lights go out.

## The behaviours

The menu is written in Rust (`crates/gmat/src/thing.rs`, `Behaviour`); a file picks from it:

- `lamp`: it carries lights. In the town they are baked into the city until its hold gives, then
  they go out (D-29, D-102). `part = "head"` names the part that glows, drawn as a glowing box
  when lit instead of as a part; without it the generator draws the glow itself.
- `burns`: it burns. `out_after`, seconds lying tipped over before its fire goes out; `moved`,
  metres from where it stood before its fire's light leaves the city's baking and rides on it
  (D-29).
- `explodes`: it blows up with a blast reaching `reach` m when its speed changes by more than
  `burst_dv` m/s in a tick, `armed_dv` once it has been thrown (D-30, D-31), or when shot enough
  (a world setting).
- `screen`: it carries a screen of `cols` by `lines` characters (D-126, the billboard). What it
  shows is a feed the game keeps in Rust (`play::screen`), rows of text the page draws; the
  generator hangs the screen's sign on the thing, and a round shoots it out.

## Fire

A thing with a `fuel` burns as that fuel (D-188, play's `fire.rs`, where each fuel's numbers are:
its ignition temperature, heat of combustion, burning rate, skin and char): heat from a fire near it
warms its surface until it catches, it burns over its whole surface and goes out as char, darkened;
a held thing's weld then holds less. A thing of metal and no fuel gets hot and never burns; the
fire barrel's fire is its own (`burns`) and heats what is near it. The wooden things burn as wood,
the carton as paper, the sofa, the bed and the awning as cloth.

## The files

`floodlight`, `signal`, `booth`, `board`, `blade`, `awning`, `bench`, `pump`, `tree`, `mast`,
`roof-box` and `debris` are what D-102 made move and break, and `billboard` the screen
downtown (D-126); `lamp-post`, `highway-lamp`, `lot-lamp` and `yard-lamp` are the lamps' posts
(D-29); `barrel` the fire barrels (D-29); `crate` the town's crates; `pallet`, `yard-crate`,
`carton` and `drum` the freight yard's loose things (D-54); `flag-pole` and `pylon-sign` the car
dealership's flags and its sign (D-128), the flag's colour swapped by its placer; `shelf`,
`table`, `chair`, `bed` and `sofa` the corner building's furniture (D-131); `leaderboard` and
`timing-tower` the race track's screens by its start line (D-135), `record-board` its lap records
behind the start switch (D-157), `gate-lamp` the lamps either side of its gates (D-136). Each file's header says what it
is and where its numbers came from.

## Checks

`cargo test -p play --release the_props_come_out_as_they_were` generates the town for seven
seeds and compares every prop (where it is, its shapes, its mass, what its hold gives under,
its friction and material) and sums of everything static with `crates/play/testdata/town/`,
written from the generator's code before the props were files (D-127); the files must give the
same town. `cargo test -p gmat thing::` checks the loader: expressions, a turned part about its
pivot, every problem named, unknown keys and behaviours refused, every file here loading, a
changed file read again.
