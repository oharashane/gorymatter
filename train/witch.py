#!/usr/bin/env python3
"""The witch's body (D-213): a tall, thin, ragged, hooded figure drawn from primitives on the black
robots' skeleton (D-183), written as a GMBD body file (`bodies/witch.gmbd`, `humanoid::Spec`).

    python3 -I train/witch.py [--look hood] [--out bodies/witch.gmbd]

Everything she looks like is in this file and nowhere else: `LOOKS` below holds each look's
proportions and colours, and the part builders draw from it. The game reads only the body file
(`bodies/witch.gmbd`, or `PLAY_WITCH_BODY`), so a look is swapped by writing another file, and no
code depends on the look. Her collision shapes, joints and mass shares are the robots' own
(`trooper.PARTS`): the robots' hand-written walk (`lab::march`) fits that skeleton, and a lighter
body on it is a lighter figure, not a weaker one (the motors scale with the mass, `humanoid::motor`).
Pelvis 1.02 m over the soles, the head's top about 2.0 m: tall. 60 kg: thin. Since D-213's second
addition she floats 0.3 m over the ground, so the `hood` look's robe hangs past her feet in long rags
and no legs show; the train of her cloak dragging behind her is the game's own bodies (since the
third addition one wide strip from her shoulders, drawn by the page), and her feet have no mesh.

The owner, 2026-12-02: "i want a blair witch vibe". The looks are first tries for him to pick
from: `hood` (a deep hood over a shadowed face, a long ragged robe, bare grey hands with long
fingers), `veil` (a torn veil over a pale face, long grey hair, a shawl), `bark` (bound in strips
like a stick figure, a hood of sacking).
No dependencies beyond Python 3.
"""

import argparse
import math
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import trooper as T  # noqa: E402  (the skeleton: PARTS, ROLES, Mesh, to_local)

MASS = 60.0

# Each look: its colours (0..255) and its proportions (m). Nothing else in the file is a look.
LOOKS = {
    # (D-213's second addition: she floats, "like dementors in harry potter, but hooded yes": her
    # robe down past her feet in long rags, no legs to be seen, darker; her cloak's train that drags
    # behind her is bodies of the game's, not this mesh)
    "hood": {
        "robe": (22, 19, 17), "rag": (36, 32, 28), "dark": (12, 11, 10), "skin": (138, 140, 126),
        "nail": (60, 56, 48), "face": (5, 5, 5), "eye": (150, 150, 120), "hair": (90, 88, 82),
        "hood": True, "veil": False, "hair_len": 0.0, "eyes": True,
        "hem": 1.2, "waist": 0.14, "hip": 0.17, "shoulder": 0.17, "sleeve": 0.10, "finger": 0.13,
        "tatters": 36, "strips": 0, "legs": False, "rag_len": (0.1, 0.32),
        # (D-213's fourth addition, the owner: "her shape from full side profile looks odd": a
        # side to her. Her trunk deeper front to back (`torso_z`); a mantle over her shoulders
        # rounding down into the cloak behind (`mantle`: its top and bottom heights, its radius
        # at the bottom, how far back its middle is); her robe one bell from her hips to a hem
        # near the floor, each leg drawing its half (`bell`: radius at the hips, at the knees,
        # at the hem; `bell_z` front to back, `bell_back` its middle back); her head and hood
        # leaning forward (`lean`, rad, about the neck) and the hood deeper (`hood_z`))
        "torso_z": 0.92, "mantle": (0.68, 0.34, 0.25, 0.05), "bell": (0.19, 0.25, 0.34),
        "bell_z": 0.88, "bell_back": 0.03, "hem_bell": 1.22, "lean": 0.35, "hood_z": 0.2,
    },
    "veil": {
        "robe": (24, 24, 26), "rag": (70, 68, 64), "dark": (14, 14, 15), "skin": (176, 172, 158),
        "nail": (70, 64, 56), "face": (150, 146, 134), "eye": (10, 10, 10), "hair": (120, 118, 112),
        "hood": False, "veil": True, "hair_len": 0.55, "eyes": True,
        "hem": 0.92, "waist": 0.13, "hip": 0.16, "shoulder": 0.16, "sleeve": 0.09, "finger": 0.12,
        "tatters": 30, "strips": 0,
    },
    "bark": {
        "robe": (52, 42, 32), "rag": (80, 68, 52), "dark": (28, 22, 17), "skin": (96, 84, 70),
        "nail": (40, 34, 28), "face": (10, 9, 8), "eye": (120, 30, 20), "hair": (60, 52, 44),
        "hood": True, "veil": False, "hair_len": 0.0, "eyes": True,
        "hem": 0.55, "waist": 0.10, "hip": 0.12, "shoulder": 0.15, "sleeve": 0.06, "finger": 0.15,
        "tatters": 10, "strips": 14,
    },
}

L = LOOKS["hood"]
RNG = random.Random(13)


def ellipse_frustum(m, y0, y1, c0, c1, r0, r1, col, n=12, z_scale=0.75, ragged=0.0):
    """A ring of quads from height y0 (centre c0, radii r0) to y1 (c1, r1), squashed front to back
    by `z_scale`; `ragged` drops the lower ring's points by up to that much, a torn hem."""
    lo, hi = [], []
    for k in range(n):
        a = 2 * math.pi * (k + 0.5) / n
        drop = RNG.uniform(0, ragged) if ragged else 0.0
        lo.append((c0[0] + r0 * math.sin(a), y0 - drop, c0[1] + r0 * z_scale * math.cos(a)))
        hi.append((c1[0] + r1 * math.sin(a), y1, c1[1] + r1 * z_scale * math.cos(a)))
    for k in range(n):
        j = (k + 1) % n
        # both faces, so a thin cloth is seen from inside too
        m.quad(lo[k], lo[j], hi[j], hi[k], col)
        m.quad(hi[k], hi[j], lo[j], lo[k], col)


def half_bell(m, y0, y1, r0, r1, side, col, n=8, z_scale=0.88, zc=0.0, ragged=0.0):
    """The `side` (+1 left, -1 right) half of a ring of quads about the body's middle from height
    y0 (radius r0) to y1 (r1), squashed front to back by `z_scale`, its middle `zc` along z; open
    at the middle front and back, where the other leg's half meets it. Both faces."""
    lo, hi = [], []
    for k in range(n + 1):
        a = math.pi * k / n
        drop = RNG.uniform(0, ragged) if ragged and 0 < k < n else 0.0
        x0, z0 = side * r0 * math.sin(a), zc + r0 * z_scale * math.cos(a)
        x1, z1 = side * r1 * math.sin(a), zc + r1 * z_scale * math.cos(a)
        lo.append((x0, y0 - drop, z0))
        hi.append((x1, y1, z1))
    for k in range(n):
        m.quad(lo[k], lo[k + 1], hi[k + 1], hi[k], col)
        m.quad(hi[k], hi[k + 1], lo[k + 1], lo[k], col)


def tatter(m, top, length, width, col, lean=(0.0, 0.0)):
    """A strip of cloth hanging from `top`, both faces."""
    x, y, z = top
    a = (x - width / 2, y, z)
    b = (x + width / 2, y, z)
    c = (x + width / 2 * 0.4 + lean[0], y - length, z + lean[1])
    d = (x - width / 2 * 0.4 + lean[0], y - length, z + lean[1])
    m.quad(a, b, c, d, col)
    m.quad(d, c, b, a, col)


def pelvis(m):
    ellipse_frustum(m, -0.12, 0.10, (0, 0), (0, 0), L["hip"], L["waist"], L["robe"])
    m.cylinder((-0.15, 0.06, 0.0), (0.15, 0.06, 0.0), 0.012, L["rag"], n=5)  # a cord belt
    for k in range(3):
        tatter(m, (0.05 - 0.04 * k, 0.06, 0.11), 0.22 + 0.06 * k, 0.03, L["rag"])


def abdomen(m):
    ellipse_frustum(m, 0.07, 0.31, (0, -0.01), (0, -0.02), L["waist"], L["waist"] + 0.01, L["robe"],
                    z_scale=L.get("torso_z", 0.75))


def chest(m):
    s = L["shoulder"]
    zs = L.get("torso_z", 0.75)
    ellipse_frustum(m, 0.27, 0.58, (0, -0.02), (0, -0.03), L["waist"] + 0.01, s, L["robe"],
                    z_scale=zs)
    ellipse_frustum(m, 0.58, 0.64, (0, -0.03), (0, -0.03), s, 0.06, L["robe"], n=10, z_scale=zs)
    if L.get("mantle"):
        # a mantle from her neck over her shoulders, rounding down behind into the cloak, its
        # hem torn, a few rags from it
        top, low, r, back = L["mantle"]
        # (a high collar behind her neck, up into her hood leaning forward, so no gap shows there)
        ellipse_frustum(m, 0.6, 0.84, (0, -0.05), (0, -0.07), 0.13, 0.11, L["robe"], n=12,
                        z_scale=1.0)
        ellipse_frustum(m, low, top, (0, -back), (0, -0.03), r, 0.07, L["robe"], n=16,
                        z_scale=0.95, ragged=0.05)
        for k in range(8):
            a = 2 * math.pi * (k + 0.5) / 8
            tatter(m, (r * math.sin(a), low + 0.01, -back + r * 0.95 * math.cos(a)),
                   RNG.uniform(0.06, 0.16), 0.05, L["rag"])
    # a shawl's torn ends hanging over the chest and back
    for k in range(L["tatters"] // 3):
        x = RNG.uniform(-s, s)
        front = k % 2 == 0
        z = 0.10 if front else -0.14
        tatter(m, (x, 0.60, z), RNG.uniform(0.15, 0.38), RNG.uniform(0.03, 0.06), L["rag"])
    for k in range(L["strips"]):
        y = 0.30 + 0.025 * k
        m.cylinder((-L["waist"] - 0.01, y, 0.0), (L["waist"] + 0.01, y, 0.0), 0.008, L["rag"], n=4)


def head(m):
    start = len(m.tris)
    head_parts(m)
    lean = L.get("lean", 0.0)
    if lean:
        # her head and hood leaning forward about the neck (0, 0.72, -0.02): +y toward +z
        c, s_ = math.cos(lean), math.sin(lean)

        def turn(p):
            y, z = p[1] - 0.72, p[2] + 0.02
            return (p[0], 0.72 + y * c - z * s_, -0.02 + y * s_ + z * c)

        m.tris[start:] = [(turn(a), turn(b), turn(c_), col) for (a, b, c_, col) in m.tris[start:]]


def head_parts(m):
    cy = 0.89
    if L["hood"]:
        # the hood: a shell open at the front, its point falling back, its skirt on the shoulders
        def opening(p):
            return p[2] > 0.04 and abs(p[0]) < 0.085 and -0.13 < p[1] - cy < 0.07
        hz = L.get("hood_z", 0.16)
        zc = -0.01 - (hz - 0.16)
        m.shell((0, cy, zc), (0.135, 0.165, hz), L["robe"], hole=opening, n=14, k=9)
        m.shell((0, cy, zc), (0.13, 0.16, hz - 0.005), L["dark"], hole=opening, inward=True, n=14,
                k=9)
        m.cylinder((0, cy + 0.12, zc - 0.07), (0, cy + 0.04, zc - 0.25), 0.05, L["robe"], n=6,
                   r1=0.005)
        ellipse_frustum(m, 0.70, 0.80, (0, -0.02), (0, -0.01), 0.17, 0.12, L["robe"], n=12)
        # the face deep in it: shadow, and the eyes as two faint points
        m.ellipsoid((0, cy - 0.02, 0.02), (0.075, 0.1, 0.06), L["face"])
        if L["eyes"]:
            for sx in (1, -1):
                m.ball((sx * 0.028, cy + 0.0, 0.08), 0.008, L["eye"], n=5, m=3)
        m.box((0, cy - 0.11, 0.07), (0.022, 0.018, 0.02), L["skin"])  # a pale chin
    else:
        m.ellipsoid((0, cy - 0.01, 0.0), (0.085, 0.115, 0.1), L["face"])
        for sx in (1, -1):
            m.ball((sx * 0.03, cy + 0.005, 0.085), 0.016, L["eye"], n=6, m=4)
        m.cylinder((0, 0.70, -0.02), (0, cy - 0.08, 0.0), 0.04, L["skin"], n=6)
        if L["veil"]:
            # a torn veil from the crown over the face and down the back
            for k in range(14):
                a = math.pi * (k / 13.0) - math.pi / 2
                x, z = 0.11 * math.sin(a), 0.11 * math.cos(a)
                tatter(m, (x, cy + 0.11, z), RNG.uniform(0.18, 0.4), 0.045, L["rag"])
        for k in range(18):  # long grey hair down the back and sides
            a = math.pi * (0.25 + 1.5 * k / 17.0)
            x, z = 0.095 * math.cos(a), -abs(0.095 * math.sin(a)) - 0.01
            tatter(m, (x, cy + 0.07, z), L["hair_len"] * RNG.uniform(0.7, 1.0), 0.02, L["hair"],
                   lean=(0.0, -0.04))


def upper_arm(m, s):
    y = 0.53
    m.cylinder((s * 0.19, y, 0), (s * 0.48, y, 0), L["sleeve"] * 0.6, L["robe"], n=8,
               r1=L["sleeve"] * 0.75)


def forearm(m, s):
    y = 0.53
    m.cylinder((s * 0.48, y, 0), (s * 0.70, y, 0), L["sleeve"] * 0.75, L["robe"], n=8,
               r1=L["sleeve"])
    for k in range(5):  # the sleeve's torn end hanging
        z = -0.06 + 0.03 * k
        tatter(m, (s * (0.66 + 0.015 * k), y - L["sleeve"] * 0.6, z), RNG.uniform(0.08, 0.2),
               0.03, L["rag"])
    # a bare bony hand: a thin wrist, a narrow palm, four long fingers and a thumb, dark nails
    m.cylinder((s * 0.70, y, 0), (s * 0.76, y, 0), 0.016, L["skin"], n=6)
    m.box((s * 0.79, y, 0), (0.03, 0.009, 0.03), L["skin"])
    f = L["finger"]
    for k in range(4):
        z = -0.024 + 0.016 * k
        m.cylinder((s * 0.815, y, z), (s * (0.815 + f), y - 0.02, z * 1.2), 0.005, L["skin"], n=4)
        m.ball((s * (0.815 + f), y - 0.02, z * 1.2), 0.006, L["nail"], n=4, m=3)
    m.cylinder((s * 0.78, y, 0.03), (s * 0.82, y - 0.01, 0.07), 0.006, L["skin"], n=4)


def thigh(m, s):
    x = s * 0.10
    if L.get("bell"):
        # her half of the robe's bell, hips to knees
        r0, r1, _ = L["bell"]
        half_bell(m, -0.47, 0.02, r1, r0, s, L["robe"], z_scale=L["bell_z"], zc=-L["bell_back"])
        return
    # the robe's skirt about this leg, its inner side meeting the other leg's
    ellipse_frustum(m, -0.47, -0.02, (x + s * 0.02, 0.0), (x * 0.4, 0.0), L["hip"] + 0.01,
                    L["hip"] - 0.01, L["robe"], n=10, z_scale=0.9)


def shin(m, s):
    x = s * 0.10
    if L.get("bell"):
        # her half of the robe's bell, knees to a torn hem near the floor, rags below it
        _, r1, r2 = L["bell"]
        hem = -L["hem_bell"]
        half_bell(m, hem, -0.46, r2, r1, s, L["robe"], n=10, z_scale=L["bell_z"],
                  zc=-L["bell_back"], ragged=0.08)
        lo, hi = L.get("rag_len", (0.04, 0.16))
        n = L["tatters"] // 2
        for k in range(n):
            a = math.pi * (k + 0.5) / n
            tatter(m, (s * r2 * math.sin(a), hem + 0.02,
                       -L["bell_back"] + r2 * L["bell_z"] * math.cos(a)),
                   RNG.uniform(lo, hi) * 0.3, 0.04, L["rag"])
        return
    hem = -0.47 - (L["hem"] - 0.47) * 0.85
    ellipse_frustum(m, hem, -0.46, (x + s * 0.035, 0.0), (x + s * 0.02, 0.0), L["hip"] + 0.04,
                    L["hip"] + 0.01, L["robe"], n=10, z_scale=0.9, ragged=0.08)
    lo, hi = L.get("rag_len", (0.04, 0.16))
    for k in range(L["tatters"] // 2):  # torn strips below the hem
        a = 2 * math.pi * k / (L["tatters"] // 2)
        r = L["hip"] + 0.035
        tatter(m, (x + s * 0.035 + r * math.sin(a), hem + 0.02, r * 0.9 * math.cos(a)),
               RNG.uniform(lo, hi), 0.035, L["rag"])
    if L.get("legs", True):
        m.cylinder((x, -0.75, 0), (x, -0.93, 0), 0.018, L["skin"], n=5)  # a thin grey shin
    for k in range(L["strips"] // 2):
        y = -0.6 - 0.025 * k
        m.cylinder((x - 0.04, y, 0), (x + 0.04, y, 0), 0.007, L["rag"], n=4)


def foot(m, s):
    x = s * 0.10
    if not L.get("legs", True):
        # no feet (D-213's third addition, the owner: "no feet"): nothing drawn, the robe's hem and
        # its rags hang over where they would be; a part with no mesh the game draws as nothing
        return
    # bare, long and thin, its toes splayed (the collision box is the robots' broad plate)
    m.box((x, -0.99, 0.02), (0.03, 0.022, 0.07), L["skin"], top=L["skin"])
    for k in range(3):
        xx = x + (k - 1) * 0.018
        m.cylinder((xx, -1.0, 0.08), (xx + (k - 1) * 0.01, -1.005, 0.14), 0.006, L["skin"], n=4)
    m.box((x, -0.995, -0.05), (0.022, 0.02, 0.02), L["skin"])


BUILD = {
    "pelvis": pelvis,
    "abdomen": abdomen,
    "chest": chest,
    "head": head,
    "upper_arm_l": lambda m: upper_arm(m, 1),
    "forearm_l": lambda m: forearm(m, 1),
    "upper_arm_r": lambda m: upper_arm(m, -1),
    "forearm_r": lambda m: forearm(m, -1),
    "thigh_l": lambda m: thigh(m, 1),
    "shin_l": lambda m: shin(m, 1),
    "thigh_r": lambda m: thigh(m, -1),
    "shin_r": lambda m: shin(m, -1),
    "foot_l": lambda m: foot(m, 1),
    "foot_r": lambda m: foot(m, -1),
}


def write(path, name):
    out = [f"gmbd 1 name {name} mass {MASS:.3f} pelvis_height {T.PELVIS_HEIGHT:.4f} "
           f"ankle_up {T.ANKLE_UP} hip_back {T.HIP_BACK}"]
    faces_total = 0
    for role in T.ROLES:
        geom, centre, joint, frac, colour, strength = T.PARTS[role]
        m = T.Mesh()
        BUILD[role](m)
        verts, faces = [], []
        for (a, b, c, col) in m.tris:
            base = len(verts)
            for p in (a, b, c):
                verts.append((T.to_local(role, centre, p), col))
            faces.append((base, base + 1, base + 2))
        faces_total += len(faces)
        if geom[0] == "box":
            g = f"box {geom[1]:.4f} {geom[2]:.4f} {geom[3]:.4f}"
        else:
            g = f"capsule {geom[1]:.4f} {geom[2]:.4f}"
        c = " ".join(f"{x:.4f}" for x in centre)
        j = " ".join(f"{x:.4f}" for x in joint)
        out.append(f"part {role} {g} centre {c} joint {j} mass {frac} colour {colour} "
                   f"strength {strength} vertices {len(verts)} faces {len(faces)}")
        for (p, col) in verts:
            out.append(f"v {p[0]:.4f} {p[1]:.4f} {p[2]:.4f} {col[0]} {col[1]} {col[2]}")
        for f in faces:
            out.append(f"f {f[0]} {f[1]} {f[2]}")
    with open(path, "w") as fh:
        fh.write("\n".join(out) + "\n")
    print(f"wrote {path}: {faces_total} faces, {MASS:.0f} kg")


def main():
    global L
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    here = os.path.dirname(os.path.abspath(__file__))
    ap.add_argument("--look", default="hood", choices=sorted(LOOKS))
    ap.add_argument("--out", default="")
    args = ap.parse_args()
    L = LOOKS[args.look]
    name = "witch" if args.look == "hood" else f"witch-{args.look}"
    out = os.path.normpath(args.out or os.path.join(here, "..", "bodies", name + ".gmbd"))
    write(out, name)


if __name__ == "__main__":
    main()
