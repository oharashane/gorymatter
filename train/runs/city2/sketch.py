"""D-180's sketches: three towns that are not a grid inside the highway ring, from above.

    train/.venv/bin/python train/runs/city2/sketch.py OUTDIR

Each draws what stays (the highway ring, the race track's outline, the north district with the
spawn and the hospital, the dealership, the factory, the junk yard, the yards in the south) and the
streets' mouths at the town's edge where they meet it now, then that sketch's own streets (22 m
roads), plazas and blocks, its places labelled. Nothing here is the game's: a picture to choose by.
"""

import math
import sys

from PIL import Image, ImageDraw, ImageFont

OUT = sys.argv[1] if len(sys.argv) > 1 else "."
SPAN = 330.0
PX = 1.7
N = int(2 * SPAN * PX)
FONT = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"
BOLD = "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"
STREET = 22.0

GROUND = (52, 50, 46)
TOWN = (150, 144, 132)
ROAD = (58, 58, 62)
PLAZA = (196, 186, 160)
GREEN = (78, 120, 64)
PLACE = (176, 120, 90)
FIXED = (110, 140, 170)
TEXT = (240, 236, 226)
MARK = (240, 200, 70)


def px(x, z):
    return ((x + SPAN) * PX, (SPAN - z) * PX)


def font(size, bold=False):
    try:
        return ImageFont.truetype(BOLD if bold else FONT, size)
    except OSError:
        return ImageFont.load_default()


def poly(d, pts, fill, outline=None):
    d.polygon([px(*p) for p in pts], fill=fill, outline=outline)


def rect(d, r, fill, outline=None):
    poly(d, [(r[0], r[1]), (r[2], r[1]), (r[2], r[3]), (r[0], r[3])], fill, outline)


def road(d, pts, width=STREET, fill=ROAD):
    d.line([px(*p) for p in pts], fill=fill, width=int(width * PX), joint="curve")
    for p in (pts[0], pts[-1]):
        r = width * PX / 2
        x, y = px(*p)
        d.ellipse([x - r, y - r, x + r, y + r], fill=fill)


def arc(cx, cz, r, a0, a1, n=40):
    return [(cx + r * math.cos(a0 + (a1 - a0) * k / n), cz + r * math.sin(a0 + (a1 - a0) * k / n)) for k in range(n + 1)]


def label(d, x, z, text, size=13, fill=TEXT, bold=False):
    f = font(size, bold)
    w = d.textlength(text, font=f)
    X, Y = px(x, z)
    d.text((X - w / 2, Y - size / 2), text, font=f, fill=fill)


def base(title, line):
    img = Image.new("RGB", (N, N + 70), GROUND)
    d = ImageDraw.Draw(img)
    # the highway ring: its middle line round, corners about (±163, ±163)
    ring = []
    for k, (sx, sz) in enumerate([(1, 1), (-1, 1), (-1, -1), (1, -1)]):
        a0 = [0, 0.5, 1, 1.5][k] * math.pi
        ring += arc(sx * 163, sz * 163, 119.75, a0, a0 + math.pi / 2, 24)
    ring.append(ring[0])
    d.line([px(*p) for p in ring], fill=(90, 90, 96), width=int(19.5 * PX), joint="curve")
    # the race track outside it (an outline)
    track = []
    for k, (sx, sz) in enumerate([(1, 1), (-1, 1), (-1, -1), (1, -1)]):
        a0 = [0, 0.5, 1, 1.5][k] * math.pi
        track += arc(sx * 163, sz * 163, 150, a0, a0 + math.pi / 2, 24)
    track.append(track[0])
    d.line([px(*p) for p in track], fill=(150, 70, 60), width=int(6 * PX), joint="curve")
    # the town's ground
    rect(d, (-134, -134, 134, 134), TOWN)
    # what stays: the north district (the hospital's block, the auto shop's), the dealership, the
    # factory, the junk yard, the freight and works yards
    rect(d, (-30, 134, 30, 194), FIXED)
    label(d, 0, 178, "hospital", 13, bold=True)
    X, Y = px(-17.5, 166)
    d.ellipse([X - 6, Y - 6, X + 6, Y + 6], fill=MARK)
    label(d, 0, 152, "spawn", 12)
    rect(d, (-30, 216, 30, 262), FIXED)
    label(d, 0, 239, "auto shop", 12)
    rect(d, (-112, 134, -52, 210), FIXED)
    label(d, -82, 172, "dealership", 12)
    rect(d, (62, 195, 162, 243), FIXED)
    label(d, 112, 219, "factory", 12)
    rect(d, (170, 136, 230, 236), FIXED)
    label(d, 200, 186, "junk yard", 12)
    rect(d, (-106, -266, 24, -170), FIXED)
    label(d, -41, -218, "freight yard", 12)
    # the streets' runs out of the town as they are (north to the district, to the highway, Dock
    # Road), the mouths kept
    for x in (-41, 41):
        road(d, [(x, 134), (x, 262)])
    for z in (-123, -41, 41, 123):
        road(d, [(-134, z), (-273, z)])
    for z in (41, 123):
        road(d, [(134, z), (273, z)])
    for x in (-123, 41):
        road(d, [(x, -134), (x, -158)])
    road(d, [(-123, -158), (41, -158)], 14)
    road(d, [(-41, 205), (41, 205)])
    d.rectangle([0, N, N, N + 70], fill=(24, 24, 26))
    d.text((14, N + 8), title, font=font(20, True), fill=TEXT)
    d.text((14, N + 38), line, font=font(14), fill=(200, 196, 186))
    return img, d


def mouths(d):
    """The streets' mouths at the town's edge, kept: a small mark each."""
    for p in [(-41, 134), (41, 134), (-134, -123), (-134, -41), (-134, 41), (-134, 123),
              (134, 41), (134, 123), (-123, -134), (41, -134)]:
        X, Y = px(*p)
        d.rectangle([X - 4, Y - 4, X + 4, Y + 4], outline=MARK, width=2)


def sketch_a():
    img, d = base(
        "A: two offset grids and a boulevard",
        "a boulevard from the west mouth to the east; the north district's grid above it, a shifted one below: T-junctions, triangles",
    )
    # the boulevard: the west mouth at z -41 to the east mouth at z 123, a little curved
    blvd = [(-134, -41), (-60, -6), (10, 36), (80, 82), (134, 123)]
    def z_on(x):
        for (a, b) in zip(blvd, blvd[1:]):
            if a[0] <= x <= b[0]:
                t = (x - a[0]) / (b[0] - a[0])
                return a[1] + (b[1] - a[1]) * t
        return blvd[-1][1]
    def x_on(z):
        for (a, b) in zip(blvd, blvd[1:]):
            if a[1] <= z <= b[1]:
                t = (z - a[1]) / (b[1] - a[1])
                return a[0] + (b[0] - a[0]) * t
        return blvd[-1][0]
    streets = []
    # north-west of it: the north district's grid (its streets on as they are, down to it)
    for x in (-123, -41, 41):
        streets.append([(x, 134), (x, z_on(x))])
    for z in (41, 123):
        streets.append([(-134, z), (x_on(z), z)])
    # south-east of it: a grid shifted 30 m east and 18 m north, its streets stopping at it
    for x in (-93, -11, 71, 123):
        streets.append([(x, z_on(x) if x < 134 else -134), (x, -134)])
    for z in (-105, -23):
        streets.append([(x_on(z) if z > -41 else -134, z), (134 if z > -60 else 60, z)])
    streets.append([(-134, -123), (-93, -123)])
    # the south mouths into the shifted grid (a jog each)
    streets.append([(-123, -134), (-93, -115)])
    streets.append([(41, -134), (71, -115)])
    # the east mouth at z 41 to the shifted grid
    streets.append([(134, 41), (123, 41)])
    for st in streets:
        road(d, st)
    road(d, blvd, 30)
    # a triangle plaza where the boulevard meets the north district's west street
    poly(d, [(-41, 6), (-25, 14), (-41, 30)], PLAZA)
    label(d, -10, 0, "boulevard", 13, bold=True)
    rect(d, (-110, -100, -66, -70), PLACE)
    label(d, -88, -85, "court house (moves)", 11)
    label(d, 30, -70, "corner building", 11)
    label(d, 95, 15, "triangles", 11)
    label(d, -82, 70, "squares (north grid)", 11)
    mouths(d)
    return img


def sketch_b():
    img, d = base(
        "B: a crescent and a five-way plaza",
        "a curved high street sweeps round the south-west; five streets meet a plaza at odd angles; blocks of many sizes",
    )
    # the plaza off the middle, an irregular pentagon
    plaza = [(-18, -30), (22, -36), (36, -4), (10, 22), (-26, 8)]
    streets = [
        # the north district's two main streets, as now to z 60, then each bending into the plaza
        [(-41, 134), (-41, 60), (-24, 12)],
        [(41, 134), (41, 70), (30, 4)],
        # from the west mouth at z -41 into the plaza
        [(-134, -41), (-60, -36), (-16, -24)],
        # from the south mouth at x 41 into the plaza
        [(41, -134), (41, -80), (18, -32)],
        # from the east mouth at z 41, a diagonal into the plaza
        [(134, 41), (80, 30), (34, 0)],
        # the crescent: the west mouth at z 41 round the south-west to the south mouth at x -123
        arc(-134, -134, 175, math.radians(87), math.radians(-3), 50),
        # the north streets, as now (the dealership's and the hospital's side)
        [(-134, 123), (134, 123)],
        [(-123, 134), (-123, 60)],
        [(123, 123), (123, -20)],
        # short streets making blocks of many sizes
        [(41, 70), (123, 70)],
        [(-41, 60), (-112, 60)],
        [(80, 30), (80, -60), (41, -80)],
        [(-134, -123), (-80, -123)],
    ]
    for s in streets:
        road(d, s)
    poly(d, plaza, PLAZA)
    label(d, 6, -8, "plaza", 13, fill=(40, 36, 30), bold=True)
    rect(d, (-30, 70, 20, 104), PLACE)
    label(d, -5, 87, "court house (moves)", 11)
    label(d, 70, -20, "corner building", 11)
    label(d, -70, -80, "inside the crescent", 11)
    label(d, 90, 96, "big block", 11)
    label(d, -84, 90, "small blocks", 11)
    mouths(d)
    return img


def sketch_c():
    img, d = base(
        "C: an old town round a plaza",
        "streets run out from a central plaza to the town's mouths, a ring street round it; wedge-shaped blocks, nothing square",
    )
    cx, cz = 0.0, 0.0
    plaza = [(cx + 26 * math.cos(a), cz + 26 * math.sin(a)) for a in [0.3, 1.5, 2.5, 3.6, 4.6, 5.5]]
    # the ring street round the plaza, about 75 m out, a little off round
    ring = [(cx + (75 + 8 * math.sin(3 * t)) * math.cos(t), cz + (75 + 8 * math.sin(3 * t)) * math.sin(t))
            for t in [k * 2 * math.pi / 60 for k in range(61)]]
    road(d, ring)
    # the radials: from the plaza out to each mouth (the north two bending to the district)
    for m in [(-41, 134), (41, 134), (-134, -41), (-134, 41), (134, 41), (41, -134), (-123, -134)]:
        a = math.atan2(m[1] - cz, m[0] - cx)
        start = (cx + 24 * math.cos(a), cz + 24 * math.sin(a))
        road(d, [start, m])
    # the outer streets along the edge where the mouths need them, curving with it
    road(d, [(-134, 123), (-60, 128), (0, 120), (60, 126), (134, 123)])
    road(d, [(-134, -123), (-60, -130), (41, -128), (100, -110), (123, -60), (128, 41)])
    road(d, [(-128, -123), (-124, 0), (-130, 123)])
    poly(d, plaza, PLAZA)
    label(d, 0, 0, "plaza", 14, fill=(40, 36, 30), bold=True)
    label(d, -95, 10, "court house (moves to the ring)", 11)
    label(d, 55, -45, "corner building (on the ring)", 11)
    label(d, 70, 90, "wedges", 11)
    mouths(d)
    return img


if __name__ == "__main__":
    for name, f in [("sketch-a-avenue", sketch_a), ("sketch-b-crescent", sketch_b), ("sketch-c-old-town", sketch_c)]:
        img = f()
        img.save(f"{OUT}/{name}.png")
        print(f"{OUT}/{name}.png")
