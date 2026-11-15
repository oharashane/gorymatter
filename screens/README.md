# Screens

What the game's screens show beyond their own rows (D-178; the owner, 2026-11-15: "let's utilize
these awesome screens in game for some ascii art, and ascii animations, and let's go all out with
this"). Every file here is text, read by the server when it starts and again when a file changes
(it looks every 10 s); the pages are sent the whole folder once, gzipped, and each showing after
that is only a file's name, the tick it began and a few values. `gmat check screens/<name>.txt`
lists every problem in a file.

- `<name>.txt`: an animation (below).
- `font.txt`: the pixel fonts the big words are drawn in (`big`, 5 by 7; `small`, 3 by 5).
- `broadcast.txt`: the robots' messages for the city screens, one a line (its own header says how).

Which animation plays where and when is the server's (`crates/play/src/show.rs`): the race's
(`race-ready`, `race-count`, `race-go`, `race-finish`, `race-results`, `lap-record`), the
broadcast's (`eye`, `robot`, `scan`, `compliance`, `tower`, `standby`, `ticker`, `watching`,
`staredown`, `boot`, and `msg-<kind>` for each kind of message), the cars' centre screens'
(`welcome-roadster`, `welcome-roadcop`, `welcome-cyber`, `car-wake`, and `live-<model>`, the
read-outs the page fills from the dash) and the cybercab's (`welcome-cab`). Change a file and the
next showing of it is the new one; add a kind of message and give it a `msg-<kind>.txt`.

## An animation

```
# What it is, and the decision it comes from (comments only up here).
anim = race-go              # the file's name
about = The go: GO! huge on a flashing green.
size = 40 20                # columns and lines: 40 by 20 for the town's screens, 32 by 14 for a
                            # car's centre screen, 36 by 14 for a cybercab's
ms = 150                    # a frame's time unless it says (30 to 60000)
ink = 15                    # the colour of text with none given (0 to 15, below)
bg = 0                      # the screen's colour behind it
loop = no                   # yes: round and round until something else shows
vars = laps                 # the values it shows, as {laps} in its lines

frame bg=2 ink=0            # a frame: its own ms, ink, bg, look (-2 to 2) or noise (percent)
@huge center 0 GO!
    the frame's lines, as the screen shows them; up to `size`'s lines
ink
    under them, a colour a cell, one hex digit each (space or . for the frame's ink)
frame ms=1800
...
```

The sixteen colours are CGA's: 0 black, 1 blue, 2 green, 3 cyan, 4 red, 5 magenta, 6 brown,
7 grey, 8 dark grey, 9 bright blue, a bright green, b bright cyan, c bright red, d pink, e yellow,
f white.

- **Values**: `{name}` in a line is replaced by the value the server (or the page, for a car's
  read-outs) gives it, coloured as the cell under its `{`. `{name:12}` is it in 12 cells (left),
  `{name:>3}` right, `{name:^20}` centred, `{batt:bar16}` a gauge 16 cells long from a percent.
  Every value used must be listed in `vars`.
- **Directives**: a line that begins with `@` draws, from that line down:
  `@text PLACE INK words` one line; `@big PLACE INK words` in the big font (4 lines, a smaller font
  or plain text when it does not fit); `@mid PLACE INK words` the small font (3 lines); `@huge
  PLACE INK words` the big font twice as large (7 lines: a countdown's digit); `@wrap PLACE INK N
  words` wrapped over N lines; `@type PLACE INK N words` the same, typed out over the frame's first
  seven tenths with a cursor; `@marquee INK SPEED words` scrolling across at SPEED cells a second;
  `@bar PLACE INK WIDTH percent` a gauge. PLACE is left, center, right or a column; INK a hex
  digit, or - for the frame's.
- **Looks**: frames with `look=-2` to `look=2` one after another are one frame's time; the page
  shows the one whose look is nearest the way the nearest player stands from the screen (-2 far to
  its left as you face it, 2 far to its right): an eye that turns to you. A look the group already
  has begins the next group.
- **Noise**: `noise=30` puts random block characters in random colours over 30% of the cells,
  new each 70 ms: static, a glitch.
- Block characters (█ ▀ ▄ ▌ ▐ ░ ▒ ▓ and the quadrants) are drawn as solid shapes, so art built from
  half blocks has square pixels two to a cell, one above the other.
