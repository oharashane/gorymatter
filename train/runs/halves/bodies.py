#!/usr/bin/env python3
"""The top halves a crawl for halves trains on (D-199's addition, option (b)): the city zombie
cut through its trunk at several heights and slants, the side toward the head kept, the pelvis
and the legs cut away, as the sword leaves one. Each is `bodies/halves/top-*.gmbd`, a cut body
(`gmbd-cut 1 base ../city-zombie.gmbd without ... trim PART NX NY NZ D`, the plane in the part's
own frame keeping n·x <= d).

    python3 train/runs/halves/bodies.py        writes them and prints their names
    python3 train/runs/halves/bodies.py mild   the same, printing only those cut at 30 degrees
                                               or less (the two-stage run's first crawl)
    python3 train/runs/halves/bodies.py three  night three's: each of them whole-armed and
                                               without its left forearm, its right, or both (as
                                               a stroke at the waist takes a hanging forearm),
                                               and two chests cut twice; `three mild` those cut
                                               at 30 degrees or less
"""

import math
import os
import sys

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "../../.."))
BASE = os.path.join(ROOT, "bodies/city-zombie.gmbd")
OUT = os.path.join(ROOT, "bodies/halves")
LEGS = "thigh_l shin_l foot_l thigh_r shin_r foot_r"

# each part's axis from cap to cap (half height plus radius), from the base's part lines
reach = {}
for line in open(BASE):
    w = line.split()
    if w[:1] == ["part"] and w[2] == "capsule":
        reach[w[1]] = float(w[3]) + float(w[4])

# (part, where its axis is cut as a share of its reach from the middle, + up; slant from square,
# degrees; the way it leans round the axis, degrees: 0 to the side, 90 to the front)
CUTS = [
    ("pelvis", 0.55, 0, 0),
    ("pelvis", 0.45, 30, 90),
    ("abdomen", 0.0, 0, 0),
    ("abdomen", 0.0, 30, 0),
    ("abdomen", -0.3, 30, 90),
    ("abdomen", 0.5, 50, 0),
    ("chest", -0.5, 0, 0),
    ("chest", -0.45, 30, 90),
    ("chest", -0.4, 50, 0),
    ("chest", -0.1, 0, 0),
    ("chest", -0.1, 30, 0),
]

os.makedirs(OUT, exist_ok=True)
mode = sys.argv[1:]
three = mode[:1] == ["three"]
mild = mode[-1:] == ["mild"]
ARMS = [("", "")] + ([("-nofore-l", "forearm_l"), ("-nofore-r", "forearm_r"),
                      ("-nofores", "forearm_l forearm_r")] if three else [])


def plane(part, share, slant, round_):
    """The trim of the top kept, cut at `share` of `part`'s reach, `slant` degrees from square,
    leaning `round_` degrees round the axis."""
    a, f = math.radians(slant), math.radians(round_)
    # the top kept: n points down and out, keeping y over the plane
    n = (math.sin(a) * math.cos(f), -math.cos(a), math.sin(a) * math.sin(f))
    d = n[1] * share * reach[part]
    return f"trim {part} {n[0]:.4f} {n[1]:.4f} {n[2]:.4f} {d:.4f}"


LOST = {"pelvis": "", "abdomen": "pelvis", "chest": "pelvis abdomen"}
names = []
for part, share, slant, round_ in CUTS:
    way = "up" if share >= 0 else "down"
    stem = f"top-{part}-{way}{abs(round(share * 100))}-slant{slant}-{'side' if round_ == 0 else 'front'}"
    for tag, arms in ARMS:
        name = f"{stem}{tag}.gmbd"
        text = " ".join(f"gmbd-cut 1 base ../city-zombie.gmbd without {LOST[part]} {LEGS} {arms} "
                        f"{plane(part, share, slant, round_)}".split()) + "\n"
        open(os.path.join(OUT, name), "w").write(text)
        if slant <= 30 or not mild:
            names.append(f"bodies/halves/{name}")
if three:
    # (a chest cut twice by one stroke on two planes, as the blade's line runs on)
    for name, cuts in [("top-chest-twice-a.gmbd", [(-0.45, 0, 0), (-0.2, 40, 90)]),
                       ("top-chest-twice-b.gmbd", [(-0.3, 30, 0), (-0.1, 30, 180)])]:
        trims = " ".join(plane("chest", *c) for c in cuts)
        open(os.path.join(OUT, name), "w").write(
            f"gmbd-cut 1 base ../city-zombie.gmbd without {LOST['chest']} {LEGS} {trims}\n")
        if not mild:
            names.append(f"bodies/halves/{name}")
print(",".join(names))
