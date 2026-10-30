# Scenarios

A scenario is a small world in a text file: what is in it, what happens and when, and what
must hold. `gmat` runs it headless, judges it, and records it as a replay on the lab page
(kind "scenario tests"), where the owner can watch it and say whether it looks right.

    gmat check [FILE...]             # every problem in each file; nothing is simulated
    gmat run [FILE...] [--publish]   # run, judge, record; every file here when none is given
    gmat run FILE --trace=bike.lean,bike.kmh [--every=0.1]
                                     # and print those quantities as it runs

A run ends **pass** (every check held), **fail** (one did not; the replay is captioned with
the moment and the values), or **review** (every check held and the file asks a person a
question). The exit code is 1 when anything failed or would not load.

## The file

```toml
name = "a walking zombie takes a shove"      # the page's title
about = "The city zombie is shoved at 2 s."  # a sentence for the page
seconds = 7                                  # how long it runs (up to 120)
review = "Does the stagger look right?"      # optional: a question for the owner
floor = true                                 # a flat floor at y = 0 (the default)

[[body]]                  # a body from bodies/<model>.gmbd
id = "z"                  # letters, digits, _; used in the checks
model = "city-zombie"
drive = "walk-16_15"      # limp, stand (the hand-written controller), a policy in
                          # policies/<model>/ by name, or brain (below)
at = [0, 0, 0]            # where its feet are, metres (x, y up, z)
heading = 0               # degrees: 0 faces +z, 90 faces +x
walk = 0                  # a walker's heading, degrees (its heading when left out)
mode = "idle"             # a brain's first mode: idle (the default), walk, run or crawl

[[box]]                   # size is the full extent; mass 0 (the default) is static
id = "wall"
at = [0, 1, 4.5]
size = [6, 2, 0.3]
mass = 0
turn = 0                  # degrees about the vertical
velocity = [0, 0, 0]

[[ball]]
id = "ball"
at = [-4, 1, 0]
radius = 0.3
mass = 60
velocity = [7, 0, 0]

[[vehicle]]               # a vehicle from vehicles/<model>.toml, no input to start
id = "j"
model = "jeep"
at = [0, 0, 0]            # the ground under its chassis's centre
heading = 0
rider = true              # a bike's rider on it (the default); a bike nobody rides falls over

[[rope]]                  # tied at time 0; pulls when taut, never pushes
id = "tow"
from = "j"                # a body (its chest), a prop, a vehicle, or "world"
from_at = [0, 0, -1.75]   # in that thing's own frame (in the world for "world")
to = "crate"
to_at = [0, 0, 0.5]
length = 5.5              # its span at time 0 when left out
breaks = 12000            # N of tension it snaps at (never, when left out)
pull = 20000              # N its winch pulls at most (the default); past that it stalls

[[do]]                    # one verb each: shove, limp, turn, switch, drive, winch, caption
at = 2.0
shove = "z"               # an impulse on a body's chest, a prop's or a vehicle's centre
impulse = [60, 0, 0]      # N·s
point = [0, 1, 0]         # where, in the thing's own frame (its centre when left out)

[[do]]
at = 3.0
turn = "z"                # a walker's new heading
heading = 90

[[do]]
at = 4.0
switch = "z"              # a brain's new mode: idle, walk, run or crawl
to = "run"

[[do]]
at = 0.5
drive = "j"               # a vehicle's controls; any left out keep their value
throttle = 1              # -1 (reverse) to 1
kmh = 30                  # or a speed to hold, by throttle and brake (not with throttle)
steer = 0                 # -1 full left to 1 full right (a bike's rider: the lean it wants)
brake = 0                 # 0 to 1
hand_brake = 0            # 0 to 1

[[do]]
at = 1
winch = "tow"             # a rope's winch from now: m/s, negative reels in, 0 stops
speed = -0.5

[[expect]]
that = "z.standing == 1 and z.travelled > 1.5"
when = "end"              # end (default), always, ever, at T, by T, from T
```

Bodies settle for half a second on the standing controller before time 0.

## Checks

Comparisons (`< <= > >= == !=`) of numbers, joined with `and` and `or`; `+ - * /` and
parentheses work. `time` is the seconds since the start; `dist(a, b)` the metres between two
things (a body's pelvis, a prop's centre).

| a body's | |
|---|---|
| `x` `y` `z` | its pelvis, metres |
| `height` | the pelvis over the floor as a share of standing |
| `upright` | the chest's up: 1 upright, 0 on its side, -1 upside down |
| `belly` | where the chest faces: 1 straight up (lying on its back), -1 down (on its front) |
| `side` | where the pelvis's sideways axis points: 1 straight up, -1 straight down |
| `head` | the head's height, metres |
| `speed` | the pelvis's, m/s |
| `travelled` | metres along the floor from where it started |
| `standing` | 1 when upright with its head at four fifths of standing height, else 0 |
| `mode` | a brain's: 0 idle, 1 walk, 2 run, 3 down, 4 getting up, 5 crawling |
| `falls` `ups` | how many times a brain has gone down, and got back up |
| `lay` | which get-up a brain last handed its body to: 0 the back's, 1 the front's, 2 the side's |

| a prop's | |
|---|---|
| `x` `y` `z` | its centre, metres |
| `speed` | m/s |
| `travelled` | metres along the floor from where it started |
| `up` | its up's Y: 1 as placed, -1 upside down |
| `turned` | degrees from how it started |

| a vehicle's | |
|---|---|
| `x` `y` `z` | its chassis's centre, metres |
| `speed` `kmh` | m/s, km/h |
| `forward` | m/s along its nose (negative reversing) |
| `travelled` | metres along the floor from where it started |
| `up` | its up's Y: 1 upright, -1 on its roof |
| `roll` | degrees its up is off the world's |
| `turned` | degrees its heading is off the start's |
| `panels` `lost` | panels still on, panels torn off |
| `crushed` | metres the most crushed crush-mounted panel has been pushed back |
| `drift` | metres the farthest welded panel is from where its weld holds it |
| `rpm` `gear` | the engine's, the gearbox's (negative is reverse) |
| `wheels_down` | wheels touching something |
| `lean` | degrees it leans, positive to the right |
| `steer` | the front wheel's steering, degrees, positive to the right |
| `ridden` | 1 while a bike's rider is on it, else 0 |

| a rope's | |
|---|---|
| `length` | metres, as the winch has it |
| `tension` | N in the last step |
| `span` | metres between its ends now |
| `broken` | 1 once it has snapped |

A rope is Jolt's distance constraint with no shortest length. oxijolt ties no constraint to
a ragdoll's part, so a rope with a body's end pulls by impulses of its own instead (equal
and opposite at its ends before each step, `crates/gmat/src/rope.rs`); dragging a limp
zombie on 4 m, its span stays under 4.4 m.

The replay is captioned with the controls and winches as they change, every rope that
snaps, every panel torn off (with the
weld's force and the speed just before), every body that goes down, and every check that
fails, at the moment it fails.

## Brains

`drive = "brain"` gives a body the skills named in `policies/<model>/brain.toml`, one
trained policy each for idle, walk, run and getting up (`crates/gmat/src/brain.rs`). It runs
the mode it was asked for (`mode`, then `switch`) until its head is under half its standing
height for 0.3 s; then it lets go (motors off, as the get-up was trained to start), waits
until it is at rest, hands it to the get-up, and once it has stood for half a second goes
back to the mode it was asked for. A get-up that has not stood in 12 s lets go and tries
again. Each skill starts fresh as it was trained to: the gaits warming up into their clip,
the get-up from the floor. The replay is captioned at every switch.

`crawl` in the brain file names a crawl policy. Asked to crawl, a body on its feet lets go
and crawls once at rest, toward the body's `walk` heading (`turn` steers it); nothing it
does while crawling is a fall. Asked for a gait again, it lets go and gets up. A brain file
with only `crawl` (`policies/city-zombie-no-legs/brain.toml`) is a body that only crawls:
it starts on the floor, motors off, and crawls once at rest.

`cut = "z"` with `into = "<model>"` takes parts off a body mid-run: `into` must be the
body's model with more parts cut (`gmbd-cut`). The body is rebuilt as `into` in the pose it
is in, moving as it was; each piece cut off falls free as a ragdoll of its own, joints and
all; a brain takes up the new model's skills from the floor.

A get-up is trained from one way of lying. `getup_front` in the brain file names a second
one for a body on its front (the chest facing the floor when it comes to rest); without it
the one get-up takes both. `getup_side` names a third, for a body on its side: it takes a
fall when the body lies nearer as that get-up's capture starts (each axis of the chest and
pelvis, how far up it points) than as the back's and the front's start. A face-down body's
pelvis tips sideways too, so the pelvis alone does not tell the side from the front.
