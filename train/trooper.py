#!/usr/bin/env python3
"""The black robots' body (D-183): an original metal skeleton built from primitives, written as a
GMBD body file (`bodies/trooper.gmbd`, `humanoid::Spec`). No model is cut: every part's collision
shape, place, mass, joint anchor, strength and flat-shaded mesh is made here.

    python3 -I train/trooper.py [--out bodies/trooper.gmbd]

The proportions follow the evil cyborg's cut (bodies/evil-cyborg.gmbd: pelvis 0.96 m over the
soles, head top 1.94 m; D-13), slimmed to a skeleton and stood a little taller: pelvis 1.02 m
(legs of 0.47 and 0.47 m, hip to knee to ankle), head top about 1.95 m. Mass 200 kg, two and a half players (PLAYER_MASS 80 kg). Its feet are
long and broad metal plates (26 by 15 cm against a person's 22 by 9) and its joints' motors
stronger than a person's for its weight (`strength`): a machine, not a person.

The look: black and gunmetal, a skull-like helmet with a narrow eye slit, an open ribcage on a
spine, rods and pistons for bones, plated feet. Nothing is copied from any film's robot.
No dependencies beyond Python 3.
"""

import argparse
import math
import os

# Palette (0..255): almost black, two gunmetals, a dull steel for the joints, the eye slit.
BLACK = (16, 16, 18)
DARK = (28, 29, 32)
GUN = (46, 48, 53)
STEEL = (74, 76, 82)
# The eyes unlit (D-183, the owner: "black by default, red when berserk"): nearly black, and a
# colour no other vertex has, so the game finds them and lays its glow over them.
EYE = (14, 6, 6)
# Where the cyborg's eyes sit on its face (over its neck joint, m): down in the sockets under its
# brow (the owner, 2026-11-16: "the red eyes need to be lowered to fit into the eye sockets right
# under them"; they were at 0.095 up and 0.072 forward, on the brow).
EYE_X, EYE_Y, EYE_Z = 0.032, 0.07, 0.066

MASS = 200.0
PELVIS_HEIGHT = 1.02
# The neck stands higher than the skeleton was first drawn (the cyborg's long chest fits): the
# heads of the looks drawn for the old neck go up by this.
NECK_RAISE = 0.055
# A machine's joints (humanoid::Spec's `ankle_up`, `hip_back`): the ankle bends 37 degrees toes
# up where a person's bends 20, the hip 26 degrees back where a person's goes 15, so it stands and
# walks with its knees bent and its feet flat.
ANKLE_UP = 0.65
HIP_BACK = 0.45
# The legs drawn at 0.90 m from hip to ankle, built at 0.94; the trunk lowered 3 cm.
LEG_STRETCH = 0.94 / 0.90
TRUNK_DROP = -0.03

# Role order of humanoid::PARTS.
ROLES = [
    "pelvis", "abdomen", "chest", "head",
    "upper_arm_l", "forearm_l", "upper_arm_r", "forearm_r",
    "thigh_l", "shin_l", "thigh_r", "shin_r", "foot_l", "foot_r",
]
ARMS = {"upper_arm_l", "forearm_l", "upper_arm_r", "forearm_r"}


def v_add(a, b):
    return (a[0] + b[0], a[1] + b[1], a[2] + b[2])


def v_sub(a, b):
    return (a[0] - b[0], a[1] - b[1], a[2] - b[2])


def v_mul(a, s):
    return (a[0] * s, a[1] * s, a[2] * s)


def v_len(a):
    return math.sqrt(a[0] * a[0] + a[1] * a[1] + a[2] * a[2])


def v_norm(a):
    n = v_len(a)
    return (a[0] / n, a[1] / n, a[2] / n)


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


class Mesh:
    """Triangles in the bind pose's world frame, each with its own colour. The part builders
    below were drawn for a 0.90 m leg; `ky` and `dy` stretch and shift every point they make
    (the legs' 0.94 m and the trunk lowered to keep the height)."""

    def __init__(self, ky=1.0, dy=0.0):
        self.tris = []
        self.ky = ky
        self.dy = dy

    def tri(self, a, b, c, col):
        f = lambda p: (p[0], p[1] * self.ky + self.dy, p[2])
        self.tris.append((f(a), f(b), f(c), col))

    def quad(self, a, b, c, d, col):
        self.tri(a, b, c, col)
        self.tri(a, c, d, col)

    def box(self, centre, half, col, top=None, yaw=0.0):
        """A box, its top face (+Y) coloured `top` if given; turned `yaw` about Y."""
        cx, cy, cz = centre
        hx, hy, hz = half
        cs, sn = math.cos(yaw), math.sin(yaw)

        def p(x, y, z):
            return (cx + x * cs + z * sn, cy + y, cz - x * sn + z * cs)

        c = [p(sx * hx, sy * hy, sz * hz) for sx in (-1, 1) for sy in (-1, 1) for sz in (-1, 1)]
        # index: (sx, sy, sz) -> ((sx+1)/2)*4 + ((sy+1)/2)*2 + (sz+1)/2
        def i(sx, sy, sz):
            return c[((sx + 1) // 2) * 4 + ((sy + 1) // 2) * 2 + (sz + 1) // 2]

        self.quad(i(1, -1, -1), i(1, 1, -1), i(1, 1, 1), i(1, -1, 1), col)  # +x
        self.quad(i(-1, -1, 1), i(-1, 1, 1), i(-1, 1, -1), i(-1, -1, -1), col)  # -x
        self.quad(i(-1, 1, -1), i(-1, 1, 1), i(1, 1, 1), i(1, 1, -1), top or col)  # +y
        self.quad(i(-1, -1, 1), i(-1, -1, -1), i(1, -1, -1), i(1, -1, 1), col)  # -y
        self.quad(i(-1, -1, 1), i(1, -1, 1), i(1, 1, 1), i(-1, 1, 1), col)  # +z
        self.quad(i(1, -1, -1), i(-1, -1, -1), i(-1, 1, -1), i(1, 1, -1), col)  # -z

    def cylinder(self, p0, p1, r, col, n=8, caps=True, r1=None):
        """A cylinder (a cone frustum when `r1` is given) from p0 to p1."""
        r1 = r if r1 is None else r1
        axis = v_norm(v_sub(p1, p0))
        ref = (0.0, 0.0, 1.0) if abs(axis[2]) < 0.9 else (1.0, 0.0, 0.0)
        u = v_norm(cross(axis, ref))
        w = cross(axis, u)
        ring0, ring1 = [], []
        for k in range(n):
            a = 2 * math.pi * (k + 0.5) / n
            d = v_add(v_mul(u, math.cos(a)), v_mul(w, math.sin(a)))
            ring0.append(v_add(p0, v_mul(d, r)))
            ring1.append(v_add(p1, v_mul(d, r1)))
        for k in range(n):
            j = (k + 1) % n
            self.quad(ring0[k], ring0[j], ring1[j], ring1[k], col)
        if caps:
            for k in range(1, n - 1):
                self.tri(ring0[0], ring0[k + 1], ring0[k], col)
                self.tri(ring1[0], ring1[k], ring1[k + 1], col)

    def ball(self, c, r, col, n=8, m=5):
        """A low-poly sphere: `n` round, `m` from pole to pole."""
        pts = []
        for i in range(m + 1):
            th = math.pi * i / m
            row = []
            for k in range(n):
                ph = 2 * math.pi * k / n
                row.append((c[0] + r * math.sin(th) * math.cos(ph), c[1] + r * math.cos(th),
                            c[2] + r * math.sin(th) * math.sin(ph)))
            pts.append(row)
        for i in range(m):
            for k in range(n):
                j = (k + 1) % n
                a, b, cc, d = pts[i][k], pts[i][j], pts[i + 1][j], pts[i + 1][k]
                if i == 0:
                    self.tri(a, cc, d, col)
                elif i == m - 1:
                    self.tri(a, b, d, col)
                else:
                    self.quad(a, b, cc, d, col)

    def ellipsoid(self, c, r, col, n=10, m=6):
        """A low-poly ellipsoid with radii `r` (x, y, z)."""
        start = len(self.tris)
        self.ball((0.0, 0.0, 0.0), 1.0, col, n=n, m=m)
        f = lambda p: (c[0] + p[0] * r[0], c[1] + p[1] * r[1], c[2] + p[2] * r[2])
        # (the ball's points were already stretched and shifted by `tri`; undo, scale, redo)
        out = []
        for (a, b, cc, col2) in self.tris[start:]:
            pts = [((q[0]), (q[1] - self.dy) / self.ky, q[2]) for q in (a, b, cc)]
            pts = [f(q) for q in pts]
            pts = [(q[0], q[1] * self.ky + self.dy, q[2]) for q in pts]
            out.append((pts[0], pts[1], pts[2], col2))
        self.tris[start:] = out

    def shell(self, c, r, col, hole=None, inward=False, n=18, k=11):
        """An ellipsoid of radii `r` at `c`, leaving out the faces whose middle `hole(p)` says (a
        socket cut through it); `inward` faces its inside, to be seen through such holes."""
        tmp = Mesh(self.ky, self.dy)
        tmp.ball((0.0, 0.0, 0.0), 1.0, col, n=n, m=k)
        for (a, b, cc, col2) in tmp.tris:
            pts = []
            for q in (a, b, cc):
                q = (q[0], (q[1] - self.dy) / self.ky, q[2])
                pts.append((c[0] + q[0] * r[0], c[1] + q[1] * r[1], c[2] + q[2] * r[2]))
            mid = tuple(sum(pt[i] for pt in pts) / 3.0 for i in range(3))
            if hole and hole(mid):
                continue
            if inward:
                pts = [pts[0], pts[2], pts[1]]
            self.tri(pts[0], pts[1], pts[2], col2)

    def bone(self, p0, p1, r, col=DARK, knob=STEEL):
        """A bone: a shaft with a knob at each end."""
        self.cylinder(p0, p1, r, col, n=6, caps=False)
        self.ball(p0, r * 1.7, knob, n=6, m=4)
        self.ball(p1, r * 1.7, knob, n=6, m=4)

    def piston(self, p0, p1, r, col_body=GUN, col_rod=STEEL):
        """A hydraulic piston: a fat barrel for 60% of the way, a thin rod for the rest."""
        mid = v_add(p0, v_mul(v_sub(p1, p0), 0.6))
        self.cylinder(p0, mid, r, col_body, n=6)
        self.cylinder(mid, p1, r * 0.5, col_rod, n=6)


# --- the parts, in the bind pose (pelvis origin at 0, +Y up, facing +Z, arms out along +-X) ---

def pelvis(m):
    # the hip girdle: a broad plate, a lower crest, the hip joints' housings
    m.box((0, 0.0, -0.01), (0.12, 0.05, 0.075), DARK, top=GUN)
    m.box((0, -0.055, 0.0), (0.07, 0.025, 0.06), BLACK)
    m.box((0, 0.045, -0.06), (0.05, 0.03, 0.03), GUN)  # the spine's socket
    for s in (1, -1):
        m.ball((s * 0.10, -0.01, 0.0), 0.06, STEEL, n=8, m=5)
        m.box((s * 0.125, 0.02, 0.0), (0.03, 0.04, 0.06), BLACK)


def abdomen(m):
    # a spine of four vertebrae and two pistons either side
    for k in range(4):
        y = 0.10 + 0.045 * k
        m.cylinder((0, y - 0.016, -0.03), (0, y + 0.016, -0.03), 0.045, GUN, n=8)
        m.box((0, y, -0.075), (0.012, 0.012, 0.03), BLACK)
    m.cylinder((0, 0.08, -0.03), (0, 0.27, -0.03), 0.022, STEEL, n=6)
    for s in (1, -1):
        m.piston((s * 0.07, 0.07, 0.01), (s * 0.08, 0.29, 0.0), 0.016)


def chest(m):
    # the ribcage: a spine at the back, four ribs round the front, a sternum, the shoulder yoke
    # and the collar; a dark core plate behind the ribs
    m.box((0, 0.46, -0.085), (0.03, 0.15, 0.03), DARK)
    m.box((0, 0.45, -0.02), (0.08, 0.1, 0.02), BLACK)  # core plate
    m.box((0, 0.45, 0.0), (0.025, 0.025, 0.012), (120, 22, 18))  # a dim red core
    for k in range(4):
        y = 0.34 + 0.065 * k
        half_w = 0.13 + 0.012 * k
        # each rib: back, side and front segments, a polygon round the cage
        pts = []
        for j in range(9):
            a = math.pi * (j / 8.0)
            pts.append((half_w * math.cos(a), y, -0.06 + 0.15 * math.sin(a)))
        for j in range(8):
            a, b = pts[j], pts[j + 1]
            m.cylinder(a, b, 0.013, GUN if k % 2 == 0 else DARK, n=5, caps=False)
        for s in (1, -1):
            m.cylinder((s * half_w, y, -0.06), (s * 0.03, y, -0.085), 0.012, DARK, n=5, caps=False)
    m.box((0, 0.45, 0.09), (0.022, 0.11, 0.012), STEEL)  # sternum
    m.box((0, 0.6, -0.03), (0.19, 0.03, 0.06), DARK, top=GUN)  # shoulder yoke
    for s in (1, -1):
        m.ball((s * 0.205, 0.56, 0.0), 0.06, STEEL, n=8, m=5)
        m.box((s * 0.15, 0.62, -0.02), (0.05, 0.02, 0.07), GUN)
        m.piston((s * 0.06, 0.3, 0.05), (s * 0.12, 0.58, 0.02), 0.012)
    m.cylinder((0, 0.6, -0.04), (0, 0.69, -0.03), 0.035, GUN, n=6)  # neck base


def head(m):
    # a faceted skull-helmet: an eight-sided dome tapering up, a brow ridge over a narrow eye
    # slit, cheek plates, a jaw with a row of teeth bars; two neck pistons
    cy = 0.83
    n = 8
    rings = [(-0.07, 0.085, 0.095), (-0.02, 0.105, 0.115), (0.04, 0.11, 0.12), (0.09, 0.085, 0.1),
             (0.12, 0.05, 0.06)]
    pts = []
    for (dy, rx, rz) in rings:
        row = []
        for k in range(n):
            a = 2 * math.pi * (k + 0.5) / n
            row.append((rx * math.sin(a), cy + dy, 0.01 + rz * math.cos(a)))
        pts.append(row)
    for i in range(len(rings) - 1):
        for k in range(n):
            j = (k + 1) % n
            col = DARK if i % 2 == 0 else BLACK
            m.quad(pts[i][k], pts[i][j], pts[i + 1][j], pts[i + 1][k], col)
    top = (0, cy + 0.125, 0.01)
    for k in range(n):
        m.tri(pts[-1][(k + 1) % n], pts[-1][k], top, GUN)
    for k in range(1, n - 1):
        m.tri(pts[0][0], pts[0][k], pts[0][k + 1], BLACK)
    # face: brow ridge, eye slit, cheeks, nose ridge
    m.box((0, cy + 0.035, 0.115), (0.085, 0.014, 0.02), GUN)
    m.box((0, cy + 0.005, 0.118), (0.07, 0.008, 0.012), EYE)
    m.box((0, cy - 0.025, 0.12), (0.012, 0.03, 0.01), DARK)
    for s in (1, -1):
        m.box((s * 0.062, cy - 0.03, 0.1), (0.028, 0.03, 0.02), BLACK, top=GUN)
    # jaw and teeth
    m.box((0, cy - 0.085, 0.07), (0.07, 0.022, 0.05), DARK, top=GUN)
    for k in range(6):
        x = -0.05 + 0.02 * k
        m.box((x, cy - 0.06, 0.112), (0.006, 0.012, 0.006), STEEL)
    for s in (1, -1):
        m.box((s * 0.085, cy - 0.06, 0.03), (0.012, 0.035, 0.04), GUN)  # jaw hinges
        m.piston((s * 0.03, 0.70, -0.04), (s * 0.04, cy - 0.06, -0.02), 0.012)


def upper_arm(m, s):
    x0, x1, y = s * 0.21, s * 0.48, 0.56
    m.cylinder((x0 + s * 0.04, y, 0), (x1 - s * 0.03, y, 0), 0.03, DARK, n=8)
    m.piston((x0 + s * 0.05, y + 0.045, 0.01), (x1 - s * 0.05, y + 0.04, 0.01), 0.014)
    m.box((x0 + s * 0.08, y, -0.02), (0.04, 0.035, 0.02), GUN)
    m.ball((x1, y, 0), 0.045, STEEL, n=8, m=5)  # elbow


def forearm(m, s):
    x0, y = s * 0.48, 0.56
    # radius and ulna: two rods; a wrist block; the hand: a palm and four fingers, a thumb
    m.cylinder((x0 + s * 0.03, y + 0.02, 0.012), (s * 0.71, y + 0.015, 0.012), 0.018, DARK, n=6)
    m.cylinder((x0 + s * 0.03, y - 0.02, -0.012), (s * 0.71, y - 0.015, -0.012), 0.018, GUN, n=6)
    m.piston((x0 + s * 0.04, y, 0.04), (s * 0.68, y, 0.03), 0.012)
    m.box((s * 0.725, y, 0), (0.02, 0.03, 0.03), STEEL)  # wrist
    m.box((s * 0.785, y, 0), (0.04, 0.012, 0.042), DARK, top=GUN)  # palm
    for k in range(4):
        z = -0.03 + 0.02 * k
        m.box((s * 0.85, y - 0.004, z), (0.028, 0.008, 0.007), BLACK)
        m.box((s * 0.895, y - 0.012, z), (0.018, 0.007, 0.006), GUN)
    m.box((s * 0.775, y - 0.01, 0.055), (0.02, 0.008, 0.008), GUN)  # thumb


def thigh(m, s):
    x = s * 0.10
    m.cylinder((x, -0.04, 0), (x, -0.42, 0), 0.034, DARK, n=8)
    m.piston((x + s * 0.045, -0.06, -0.01), (x + s * 0.04, -0.4, -0.02), 0.017)
    m.piston((x - s * 0.03, -0.08, 0.04), (x - s * 0.02, -0.38, 0.045), 0.013)
    m.box((x, -0.16, 0.035), (0.03, 0.08, 0.012), GUN)  # a plate on the front
    m.ball((x, -0.46, 0), 0.05, STEEL, n=8, m=5)  # knee
    m.box((x, -0.46, 0.05), (0.035, 0.04, 0.012), GUN)  # knee cap


def shin(m, s):
    x = s * 0.10
    m.cylinder((x + s * 0.018, -0.5, -0.01), (x + s * 0.015, -0.86, -0.01), 0.022, DARK, n=6)
    m.cylinder((x - s * 0.018, -0.5, -0.01), (x - s * 0.015, -0.86, -0.01), 0.022, GUN, n=6)
    m.piston((x, -0.52, -0.05), (x, -0.85, -0.045), 0.016)
    m.box((x, -0.62, 0.035), (0.032, 0.1, 0.012), DARK, top=GUN)  # shin guard
    m.ball((x, -0.9, 0), 0.04, STEEL, n=8, m=5)  # ankle


def foot(m, s):
    x = s * 0.10
    # a plated foot: sole plate 26 x 13 cm, an upper plate, three toe segments, a heel spur
    m.box((x, -0.965, 0.05), (0.074, 0.015, 0.13), BLACK, top=DARK)
    m.box((x, -0.935, 0.02), (0.05, 0.02, 0.07), GUN)
    for k in range(3):
        xx = x + (k - 1) * 0.04
        m.box((xx, -0.945, 0.15), (0.017, 0.016, 0.03), DARK, top=GUN)
    m.box((x, -0.95, -0.08), (0.03, 0.02, 0.02), GUN)
    m.piston((x, -0.9, -0.03), (x, -0.95, -0.075), 0.01)


# --- collision shapes and the rest of each part's build ---
# (role, geometry, centre, joint, mass fraction, colour index, strength)
PARTS = {
    "pelvis": (("box", 0.13, 0.065, 0.085), (0, 0, 0), (0, 0, 0), 0.13, 5, 2.0),
    "abdomen": (("capsule", 0.06, 0.06), (0, 0.17, -0.02), (0, 0.07, -0.02), 0.09, 4, 2.0),
    "chest": (("box", 0.16, 0.16, 0.1), (0, 0.45, -0.02), (0, 0.28, -0.02), 0.20, 4, 2.0),
    "head": (("capsule", 0.03, 0.11), (0, 0.855, 0.01), (0, 0.72, -0.02), 0.06, 3, 2.0),
    "upper_arm_l": (("capsule", 0.10, 0.045), (0.345, 0.53, 0), (0.21, 0.53, 0), 0.03, 4, 2.5),
    "forearm_l": (("capsule", 0.17, 0.045), (0.70, 0.53, 0), (0.48, 0.53, 0), 0.03, 3, 2.5),
    "upper_arm_r": (("capsule", 0.10, 0.045), (-0.345, 0.53, 0), (-0.21, 0.53, 0), 0.03, 4, 2.5),
    "forearm_r": (("capsule", 0.17, 0.045), (-0.70, 0.53, 0), (-0.48, 0.53, 0), 0.03, 3, 2.5),
    "thigh_l": (("capsule", 0.17, 0.065), (0.10, -0.235, 0), (0.10, 0, 0), 0.10, 5, 2.0),
    "shin_l": (("capsule", 0.175, 0.055), (0.10, -0.705, -0.01), (0.10, -0.47, 0), 0.07, 5, 2.0),
    "thigh_r": (("capsule", 0.17, 0.065), (-0.10, -0.235, 0), (-0.10, 0, 0), 0.10, 5, 2.0),
    "shin_r": (("capsule", 0.175, 0.055), (-0.10, -0.705, -0.01), (-0.10, -0.47, 0), 0.07, 5, 2.0),
    "foot_l": (("box", 0.075, 0.04, 0.13), (0.10, -0.98, 0.05), (0.10, -0.94, 0), 0.03, 6, 2.5),
    "foot_r": (("box", 0.075, 0.04, 0.13), (-0.10, -0.98, 0.05), (-0.10, -0.94, 0), 0.03, 6, 2.5),
}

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


# --- the second look, "bones": an anatomical skeleton in black metal, thin and menacing, drawn in
# the final frame (pelvis 1.02 m over the soles, the parts' anchors as in PARTS; the head's own
# points raised by NECK_RAISE when it is built) ---

def ring(m, c, r, col, n=10, t=0.006, normal="z"):
    """A ring of thin bars round `c` (an orbit's rim), in the plane square to `normal`."""
    pts = []
    for k in range(n + 1):
        a = 2 * math.pi * k / n
        if normal == "z":
            pts.append((c[0] + r * math.cos(a), c[1] + r * 0.85 * math.sin(a), c[2]))
        else:
            pts.append((c[0], c[1] + r * math.sin(a), c[2] + r * math.cos(a)))
    for k in range(n):
        m.cylinder(pts[k], pts[k + 1], t, col, n=4, caps=False)


def vertebra(m, y, z, r, col=DARK, spine=0.03):
    """A vertebra: its body, the spine behind it pointing down and its two side processes."""
    m.cylinder((0, y - 0.008, z), (0, y + 0.008, z), r, col, n=8)
    m.cylinder((0, y, z - r), (0, y - 0.012, z - r - spine), 0.005, GUN, n=4)
    for s in (1, -1):
        m.cylinder((s * r * 0.6, y, z - r * 0.5), (s * (r + 0.02), y + 0.004, z - r * 0.6), 0.004, GUN, n=4)


def long_bone(m, p0, p1, r, col=DARK, knob=STEEL, condyles=True):
    """A long bone: a thin shaft swelling to a knob at the top and two condyles at the bottom."""
    m.cylinder(p0, p1, r, col, n=6, caps=False)
    m.ball(p0, r * 1.9, knob, n=7, m=5)
    if condyles:
        d = v_norm(v_sub(p1, p0))
        side = v_norm(cross(d, (0.0, 0.0, 1.0))) if abs(d[2]) < 0.9 else (1.0, 0.0, 0.0)
        for sg in (1, -1):
            m.ball(v_add(p1, v_mul(side, sg * r * 0.9)), r * 1.3, knob, n=6, m=4)
    else:
        m.ball(p1, r * 1.6, knob, n=6, m=4)


def pelvis_b(m):
    # the iliac wings (thin plates flaring up and out), the sacrum, the pubic arch, the sockets
    for s in (1, -1):
        m.box((s * 0.09, 0.045, -0.015), (0.045, 0.04, 0.006), DARK, top=GUN, yaw=s * 0.45)
        m.box((s * 0.115, 0.075, -0.02), (0.02, 0.012, 0.03), GUN, yaw=s * 0.3)
        m.ball((s * 0.10, 0.0, 0.0), 0.04, STEEL, n=8, m=5)
        m.cylinder((s * 0.08, -0.01, 0.025), (s * 0.02, -0.045, 0.04), 0.008, DARK, n=5)
    m.box((0, 0.02, -0.055), (0.035, 0.05, 0.012), DARK)  # sacrum
    m.cylinder((0, 0.05, -0.05), (0, 0.09, -0.045), 0.026, GUN, n=6)


def abdomen_b(m):
    # the lumbar spine bare: five vertebrae, nothing in front of them but two cables
    for k in range(5):
        vertebra(m, 0.085 + 0.042 * k, -0.04, 0.03, DARK if k % 2 else GUN, spine=0.035)
    for s in (1, -1):
        m.cylinder((s * 0.04, 0.06, 0.0), (s * 0.05, 0.29, -0.015), 0.005, STEEL, n=4)
        m.cylinder((s * 0.06, 0.07, -0.02), (s * 0.03, 0.28, -0.05), 0.004, GUN, n=4)


def chest_b(m):
    # the thoracic spine, seven rib pairs curving down to a narrow sternum (the last two floating),
    # clavicles, shoulder blades; open, nothing inside
    for k in range(11):
        vertebra(m, 0.30 + 0.026 * k, -0.085, 0.022, DARK if k % 2 else GUN, spine=0.025)
    for k in range(7):
        y = 0.33 + 0.038 * k
        hw = 0.085 + 0.012 * min(k, 4) - 0.012 * max(0, k - 4)
        hw = 0.105 + 0.012 * min(k, 3) if k > 0 else 0.09
        depth = 0.115 + 0.006 * k
        pts = []
        for j in range(11):
            a = math.pi * (j / 10.0)
            pts.append((hw * math.cos(a), y - 0.045 * math.sin(a) ** 2, -0.07 + depth * math.sin(a)))
        floating = k < 2
        for j in range(10):
            if j in (4, 5) or (floating and j in (3, 6)):
                continue
            m.cylinder(pts[j], pts[j + 1], 0.0075, GUN if k % 2 == 0 else DARK, n=4, caps=False)
        for s in (1, -1):
            end = pts[0] if s > 0 else pts[10]
            m.cylinder(end, (s * 0.022, y + 0.005, -0.085), 0.0075, DARK, n=4, caps=False)
    m.box((0, 0.48, 0.05), (0.013, 0.1, 0.006), STEEL)  # sternum
    for s in (1, -1):
        m.cylinder((s * 0.015, 0.575, 0.045), (s * 0.19, 0.56, 0.0), 0.009, GUN, n=5)  # clavicle
        m.box((s * 0.1, 0.47, -0.11), (0.048, 0.075, 0.006), DARK, top=GUN, yaw=s * 0.35)  # blade
        m.ball((s * 0.205, 0.53, 0.0), 0.04, STEEL, n=8, m=5)
        m.cylinder((s * 0.05, 0.33, -0.02), (s * 0.18, 0.55, -0.02), 0.006, STEEL, n=4)
    m.cylinder((0, 0.58, -0.055), (0, 0.67, -0.035), 0.02, DARK, n=6)


def head_b(m):
    # a metal skull with depth: a long cranium with a ridge down its middle and hollow temples, an
    # arched brow over two big sunken orbits, a small unlit eye deep in each, a bridge between them,
    # thin cheekbones, a nasal cavity, an upper row of teeth and a separate jaw hanging from its
    # hinges with its own; the neck's vertebrae and cables below, down to the neck's joint
    cy = 0.80
    sockets = [(sx * 0.03, cy + 0.012) for sx in (1, -1)]

    def holes(p):
        # the orbits and the nose cut through the skull's front
        if p[2] < 0.035:
            return False
        for (ox, oy) in sockets:
            if ((p[0] - ox) / 0.022) ** 2 + ((p[1] - oy) / 0.021) ** 2 < 1.0:
                return True
        return abs(p[0]) < 0.011 * (1.0 - (p[1] - (cy - 0.035)) / 0.03) and cy - 0.035 < p[1] < cy - 0.008
    skull_c, skull_r = (0, cy + 0.03, -0.02), (0.068, 0.085, 0.1)
    m.shell(skull_c, skull_r, DARK, hole=holes)
    m.shell(skull_c, (skull_r[0] * 0.9, skull_r[1] * 0.9, skull_r[2] * 0.9), (5, 5, 6), inward=True)
    m.box((0, cy + 0.108, -0.03), (0.005, 0.006, 0.06), GUN)  # the ridge
    # the face under the orbits: the upper jaw's bone narrowing down to the teeth
    m.ellipsoid((0, cy - 0.04, 0.052), (0.037, 0.024, 0.034), DARK, n=12, m=7)
    for s in (1, -1):
        m.ellipsoid((s * 0.064, cy + 0.008, -0.012), (0.01, 0.032, 0.042), BLACK, n=8, m=5)
        ox, oy = sockets[0 if s > 0 else 1]
        m.ball((ox, oy - 0.003, 0.05), 0.006, EYE, n=6, m=4)  # the eye, deep in the orbit
        m.box((s * 0.029, cy + 0.038, 0.088), (0.025, 0.006, 0.011), GUN, yaw=s * 0.3)  # brow arch
        m.box((s * 0.036, cy - 0.013, 0.083), (0.019, 0.004, 0.008), DARK, yaw=-s * 0.2)  # cheek
        m.cylinder((s * 0.052, cy - 0.016, 0.06), (s * 0.063, cy - 0.012, -0.012), 0.0045, DARK, n=4)
    for k in range(9):
        a = math.radians(-50 + 12.5 * k)
        tx, tz = 0.038 * math.sin(a), 0.045 + 0.04 * math.cos(a)
        m.box((tx, cy - 0.061, tz), (0.0042, 0.009, 0.0033), STEEL, yaw=a)
        m.box((tx * 0.96, cy - 0.079, tz - 0.004), (0.004, 0.008, 0.0031), STEEL, yaw=a)
    jaw = []
    for k in range(9):
        a = math.radians(-70 + 17.5 * k)
        jaw.append((0.04 * math.sin(a), cy - 0.093, 0.035 + 0.045 * math.cos(a)))
    for k in range(8):
        m.cylinder(jaw[k], jaw[k + 1], 0.008, DARK, n=5, caps=False)
    for s in (1, -1):
        end = jaw[8] if s > 0 else jaw[0]
        m.cylinder(end, (s * 0.052, cy - 0.04, -0.012), 0.007, DARK, n=5)
        m.ball((s * 0.052, cy - 0.04, -0.012), 0.009, STEEL, n=6, m=4)
    for k in range(6):
        y = 0.62 + 0.022 * k
        m.cylinder((0, y - 0.007, -0.035), (0, y + 0.007, -0.035), 0.019, GUN if k % 2 else DARK, n=6)
        m.box((0, y, -0.06), (0.005, 0.005, 0.014), BLACK)
    for s in (1, -1):
        m.cylinder((s * 0.022, 0.615, -0.012), (s * 0.028, cy - 0.07, -0.005), 0.005, STEEL, n=4)


def upper_arm_b(m, s):
    y = 0.53
    long_bone(m, (s * 0.235, y, 0), (s * 0.46, y, 0), 0.015)
    m.piston((s * 0.25, y + 0.03, -0.02), (s * 0.45, y + 0.022, -0.02), 0.009)
    m.cylinder((s * 0.26, y - 0.02, 0.012), (s * 0.44, y - 0.018, 0.01), 0.004, STEEL, n=4)


def forearm_b(m, s):
    y = 0.53
    long_bone(m, (s * 0.5, y + 0.012, 0.008), (s * 0.71, y + 0.01, 0.01), 0.01, condyles=False)
    long_bone(m, (s * 0.5, y - 0.012, -0.008), (s * 0.71, y - 0.01, -0.01), 0.0085, col=GUN,
              condyles=False)
    for k in range(3):
        m.box((s * (0.722 + 0.012 * k), y, -0.01 + 0.01 * k), (0.006, 0.012, 0.01), STEEL)  # carpals
    # long fingers: a metacarpal and three joints each, curled a little; a thumb
    for k in range(4):
        z = -0.026 + 0.017 * k
        pts = [(s * 0.74, y, z * 0.5), (s * 0.795, y - 0.002, z), (s * 0.84, y - 0.012, z * 1.05),
               (s * 0.875, y - 0.03, z * 1.05), (s * 0.895, y - 0.055, z * 1.05)]
        for a, b in zip(pts, pts[1:]):
            m.cylinder(a, b, 0.0045, DARK, n=4)
            m.ball(b, 0.0055, STEEL, n=4, m=3)
    m.cylinder((s * 0.74, y - 0.006, 0.02), (s * 0.77, y - 0.022, 0.05), 0.0045, DARK, n=4)
    m.cylinder((s * 0.77, y - 0.022, 0.05), (s * 0.795, y - 0.04, 0.062), 0.004, GUN, n=4)


def thigh_b(m, s):
    x = s * 0.10
    m.cylinder((x, 0.0, 0.0), (x - s * 0.02, -0.06, 0.0), 0.016, DARK, n=5)  # the femur's neck
    long_bone(m, (x - s * 0.02, -0.06, 0.0), (x, -0.43, 0.0), 0.019)
    m.piston((x + s * 0.03, -0.07, 0.035), (x + s * 0.01, -0.41, 0.04), 0.01)
    m.piston((x - s * 0.03, -0.09, -0.035), (x - s * 0.01, -0.4, -0.035), 0.008)
    m.ellipsoid((x, -0.47, 0.04), (0.022, 0.028, 0.012), GUN, n=8, m=5)  # knee cap


def shin_b(m, s):
    x = s * 0.10
    long_bone(m, (x + s * 0.008, -0.5, 0.0), (x + s * 0.008, -0.9, 0.0), 0.016)
    m.cylinder((x - s * 0.025, -0.52, -0.01), (x - s * 0.018, -0.9, -0.005), 0.007, GUN, n=4)
    m.piston((x, -0.54, -0.04), (x, -0.88, -0.035), 0.009)
    m.ball((x, -0.94, 0), 0.03, STEEL, n=8, m=5)


def foot_b(m, s):
    x = s * 0.10
    # a sole plate under a skeletal foot: heel bone, five metatarsals fanning out, toes
    m.box((x, -1.007, 0.05), (0.073, 0.013, 0.128), BLACK, top=DARK)
    m.ellipsoid((x, -0.975, -0.05), (0.025, 0.022, 0.035), GUN, n=8, m=5)
    m.box((x, -0.962, -0.005), (0.03, 0.016, 0.035), DARK)
    for k in range(5):
        xx = x + (k - 2) * 0.026
        m.cylinder((x + (k - 2) * 0.01, -0.968, 0.025), (xx, -0.985, 0.12), 0.006, DARK, n=4)
        m.ball((xx, -0.985, 0.12), 0.007, STEEL, n=4, m=3)
        m.cylinder((xx, -0.985, 0.122), (xx, -0.99, 0.16), 0.0055, GUN, n=4)
        m.cylinder((xx, -0.99, 0.162), (xx, -0.993, 0.18), 0.005, DARK, n=4)


BUILD_BONES = {
    "pelvis": pelvis_b,
    "abdomen": abdomen_b,
    "chest": chest_b,
    "head": head_b,
    "upper_arm_l": lambda m: upper_arm_b(m, 1),
    "forearm_l": lambda m: forearm_b(m, 1),
    "upper_arm_r": lambda m: upper_arm_b(m, -1),
    "forearm_r": lambda m: forearm_b(m, -1),
    "thigh_l": lambda m: thigh_b(m, 1),
    "shin_l": lambda m: shin_b(m, 1),
    "thigh_r": lambda m: thigh_b(m, -1),
    "shin_r": lambda m: shin_b(m, -1),
    "foot_l": lambda m: foot_b(m, 1),
    "foot_r": lambda m: foot_b(m, -1),
}


def to_local(role, centre, p):
    """A bind-pose world point into the part's own frame: less its centre, and for an arm turned
    back from its bind rotation (a quarter turn about Z, -90 degrees: local Y is world +X)."""
    d = v_sub(p, centre)
    if role in ARMS:
        # inverse of rot_z(-pi/2): rot_z(+pi/2): (x, y) -> (-y, x)
        return (-d[1], d[0], d[2])
    return d


def write(path, look, name):
    out = []
    out.append(f"gmbd 1 name {name} mass {MASS:.3f} pelvis_height {PELVIS_HEIGHT:.4f} "
               f"ankle_up {ANKLE_UP} hip_back {HIP_BACK}")
    faces_total = 0
    for role in ROLES:
        geom, centre, joint, frac, colour, strength = PARTS[role]
        if look == "bones":
            m = Mesh(dy=NECK_RAISE if role == "head" else 0.0)
        elif role in ("thigh_l", "shin_l", "thigh_r", "shin_r"):
            m = Mesh(ky=LEG_STRETCH)
        elif role in ("foot_l", "foot_r"):
            # (the foot keeps its thickness: moved down with the ankle, not stretched)
            m = Mesh(dy=-0.94 * (LEG_STRETCH - 1.0) - 0.0)
        elif role == "pelvis":
            m = Mesh()
        elif role == "abdomen":
            m = Mesh(ky=0.88)
        elif role == "head":
            m = Mesh(dy=TRUNK_DROP + NECK_RAISE)
        else:
            m = Mesh(dy=TRUNK_DROP)
        (BUILD_BONES if look == "bones" else BUILD)[role](m)
        verts, faces = [], []
        for (a, b, c, col) in m.tris:
            base = len(verts)
            for p in (a, b, c):
                verts.append((to_local(role, centre, p), col))
            faces.append((base, base + 1, base + 2))
        faces_total += len(faces)
        if geom[0] == "box":
            g = f"box {geom[1]:.4f} {geom[2]:.4f} {geom[3]:.4f}"
        else:
            g = f"capsule {geom[1]:.4f} {geom[2]:.4f}"
        c = " ".join(f"{x:.4f}" for x in centre)
        j = " ".join(f"{x:.4f}" for x in joint)
        out.append(
            f"part {role} {g} centre {c} joint {j} mass {frac} colour {colour} strength {strength} "
            f"vertices {len(verts)} faces {len(faces)}")
        for (p, col) in verts:
            out.append(f"v {p[0]:.4f} {p[1]:.4f} {p[2]:.4f} {col[0]} {col[1]} {col[2]}")
        for f in faces:
            out.append(f"f {f[0]} {f[1]} {f[2]}")
    with open(path, "w") as fh:
        fh.write("\n".join(out) + "\n")
    total = sum(PARTS[r][3] for r in ROLES)
    print(f"wrote {path}: {faces_total} faces, mass fractions sum {total:.3f}")


def read_gmbd(path):
    """A body file's parts: role -> (centre, joint, [(x, y, z, (r, g, b))] in the part's frame)."""
    lines = open(path).read().split("\n")
    parts = {}
    i = 1
    while i < len(lines):
        w = lines[i].split()
        if not w or w[0] != "part":
            i += 1
            continue
        at = lambda k: tuple(float(x) for x in w[w.index(k) + 1:w.index(k) + 4])
        geom = (w[2],) + tuple(float(x) for x in w[3:6 if w[2] == "box" else 5])
        nv, nf = int(w[w.index("vertices") + 1]), int(w[w.index("faces") + 1])
        verts = []
        for line in lines[i + 1:i + 1 + nv]:
            q = line.split()
            verts.append((float(q[1]), float(q[2]), float(q[3]), (int(q[4]), int(q[5]), int(q[6]))))
        faces = [tuple(int(x) for x in line.split()[1:4]) for line in lines[i + 1 + nv:i + 1 + nv + nf]]
        parts[w[1]] = (at("centre"), at("joint"), verts, faces, geom)
        i += 1 + nv + nf
    return parts


def to_world(role, centre, p):
    """A point in a part's own frame into the bind pose's world (`to_local` undone)."""
    if role in ARMS:
        # rot_z(-pi/2): (x, y) -> (y, -x)
        p = (p[1], -p[0], p[2])
    return v_add(centre, p)


def to_world_local(role, centre, p):
    """A part's own-frame point back into the bind pose's world (`to_local` undone)."""
    return to_world(role, centre, p)


def tone(col):
    """A model's vertex colour in the robots' black and gunmetal, by its brightness."""
    r, g, b = col
    lum = 0.3 * r + 0.59 * g + 0.11 * b
    if lum > 150:
        return STEEL
    if lum > 90:
        return GUN
    if lum > 45:
        return DARK
    return BLACK


def refit(src, path, name, eyes=True, black=False, skull_eyes=False, face_eyes=False):
    """The evil cyborg's mesh (Irondust, CC0) refitted onto the robots' own skeleton (`PARTS`: the
    shapes, joints and masses every look shares, so one walk fits them all): each part's points
    taken from the cyborg's bind pose to the robot's by a map along its bone (the legs stretched
    from the cyborg's 0.88 m to 0.94, the trunk fitted between the hips, the chest's joint and the
    neck, the arms along their length), its colours toned black and gunmetal, two dark eye sockets
    added on its face for the game's glow."""
    cy = read_gmbd(src)
    sh = lambda a, b: (a, b)
    # the cyborg's landmarks over its pelvis, and the robot's
    c_chest, c_neck = cy["chest"][1][1], cy["head"][1][1]
    t_chest, t_neck = PARTS["chest"][2][1], PARTS["head"][2][1]
    c_knee, c_ankle = cy["shin_l"][1][1], cy["foot_l"][1][1]
    t_knee, t_ankle = PARTS["shin_l"][2][1], PARTS["foot_l"][2][1]
    c_elbow, c_shoulder = cy["forearm_l"][1][0], cy["upper_arm_l"][1][0]
    t_elbow, t_shoulder = PARTS["forearm_l"][2][0], PARTS["upper_arm_l"][2][0]
    fg = cy["forearm_l"][4]
    c_tip = cy["forearm_l"][0][0] + fg[1] + fg[2]
    t_tip = PARTS["forearm_l"][1][0] + PARTS["forearm_l"][0][1] + PARTS["forearm_l"][0][2]
    c_arm_y, t_arm_y = cy["upper_arm_l"][1][1], PARTS["upper_arm_l"][2][1]
    c_foot_hw, t_foot_hw = cy["foot_l"][4][1], PARTS["foot_l"][0][1]

    # (a cut whose chest joint sits at its hips, its abdomen cut by position: a real skeleton's
    # short trunk, fitted by anchors instead: the lumbar spine stretched up to the shoulders'
    # height difference, the ribcage kept, the neck stretched to the robots' neck)
    # (the owner on G, 2026-11-16: "the fingers are way too long, rib cage way too long, the ankles
    # don't align with the feet": the trunk mapped evenly (below); the arm mapped from its own elbow
    # and hand (below); each leg moved
    # across, down its length, from the model's hip, knee and ankle onto the robots' upright legs)
    skeleton = c_chest < 0.05
    c_hip_y = cy["thigh_l"][1][1]
    lumbar = 0.16
    pieces = None
    rib_dz = 0.0
    if skeleton:
        # (a real skeleton keeps its own proportions, the owner, 2026-11-16: "not anatomically
        # correct": its trunk from its hip joints to its shoulders and on to its neck mapped evenly
        # onto the robots' (Manny's 0.56 m hips to shoulders onto 0.53), so its ribcage, most of
        # it in the cut's pelvis, keeps its height; the shoulder girdle widened from mid-trunk)
        pieces = [(c_hip_y, 0.0), (c_arm_y, t_arm_y), (c_neck, t_neck)]
        lumbar = 0.5 * (c_hip_y + c_arm_y)
        # (its trunk's depth, hips to shoulders, centred on the robots' chest)
        trunk = [to_world(r, cy[r][0], v[:3]) for r in ("pelvis", "abdomen", "chest")
                 if r in cy for v in cy[r][2]]
        trunk = [q for q in trunk if c_hip_y < q[1] < c_arm_y]
        if trunk:
            rib_dz = PARTS["chest"][1][2] - 0.5 * (min(q[2] for q in trunk) + max(q[2] for q in trunk))
    if skeleton:
        # (a cut that put its forearm's joint at the wrist, its radius in the upper arm's span: the
        # elbow where the upper arm's bone ends and the forearm's begins, the tip the hand's end,
        # from the meshes themselves, so neither the forearm nor the hand is stretched)
        up = [to_world("upper_arm_l", cy["upper_arm_l"][0], v[:3])[0] for v in cy["upper_arm_l"][2]]
        fore = [to_world("forearm_l", cy["forearm_l"][0], v[:3])[0] for v in cy["forearm_l"][2]]
        if up and fore:
            c_elbow = 0.5 * (max(up) + min(fore))
            c_tip = max(fore)
    c_hip_x = cy["thigh_l"][1][0]
    c_knee_x = cy["shin_l"][1][0]
    c_ankle_x = cy["foot_l"][1][0]

    def trunk_y(y):
        if pieces:
            (a0, b0), (a1, b1) = pieces[0], pieces[1]
            if y <= a0:
                return b0 + (y - a0) * (b1 - b0) / max(a1 - a0, 1e-6)
            for (a0, b0), (a1, b1) in zip(pieces, pieces[1:]):
                if y <= a1:
                    return b0 + (y - a0) * (b1 - b0) / max(a1 - a0, 1e-6)
            return y + (t_neck - c_neck)
        if y < c_chest:
            return y * (t_chest / c_chest)
        return t_chest + (y - c_chest) * ((t_neck - t_chest) / (c_neck - c_chest))

    def leg_y(y):
        # (from the model's hip joint: a cut whose pelvis sits above its hips, as Manny's, keeps its
        # thigh's length; the cyborg's hip joint is at its pelvis, as before)
        if y > c_knee:
            return (y - c_hip_y) * (t_knee / (c_knee - c_hip_y))
        if y > c_ankle:
            return t_knee + (y - c_knee) * ((t_ankle - t_knee) / (c_ankle - c_knee))
        return y + (t_ankle - c_ankle)

    def arm_x(x):
        s = 1.0 if x >= 0 else -1.0
        a = abs(x)
        if a < c_elbow:
            b = t_shoulder + (a - c_shoulder) * ((t_elbow - t_shoulder) / (c_elbow - c_shoulder))
        else:
            b = t_elbow + (a - c_elbow) * ((t_tip - t_elbow) / (c_tip - c_elbow))
        return s * b

    def leg_x(x, y):
        # (the model's leg line at this height: hip to knee to ankle, its x)
        if y > c_knee:
            line = c_hip_x + (c_knee_x - c_hip_x) * ((y - c_hip_y) / (c_knee - c_hip_y))
        elif y > c_ankle:
            line = c_knee_x + (c_ankle_x - c_knee_x) * ((y - c_knee) / (c_ankle - c_knee))
        else:
            line = c_ankle_x
        return x - line + 0.10

    def girdle(x, y):
        # (a real skeleton's narrow shoulders, its shoulder joints inside the robots' 0.21 m: the
        # ribcage widened toward the shoulders' height so the arms hang from the girdle's ends,
        # not beside it; nothing for a body whose own shoulders are as wide)
        if not pieces or c_shoulder >= t_shoulder:
            return x
        k = min(max((y - lumbar) / max(c_arm_y - lumbar, 1e-6), 0.0), 1.0)
        k = k * k * (3.0 - 2.0 * k)
        return x * (1.0 + (t_shoulder / c_shoulder - 1.0) * k)

    def place(role, p):
        x, y, z = p
        if role == "chest":
            return (girdle(x, y), trunk_y(y), z + rib_dz)
        if role in ("pelvis", "abdomen"):
            return (girdle(x, y) if skeleton else x, trunk_y(y), z + rib_dz)
        if role == "head":
            return (x, y + (t_neck - c_neck), z)
        if role in ARMS:
            return (arm_x(x), y + (t_arm_y - c_arm_y), z)
        if role.startswith("foot"):
            cx = cy[role][0][0]
            tx = PARTS[role][1][0]
            if skeleton:
                # (the foot under its ankle: across about the model's ankle, not the foot's middle)
                side = 1.0 if role.endswith("_l") else -1.0
                return (side * 0.10 + (x - side * c_ankle_x) * (t_foot_hw / c_foot_hw), leg_y(y), z)
            return (tx + (x - cx) * (t_foot_hw / c_foot_hw), leg_y(y), z)
        # thighs and shins
        side = 1.0 if role.endswith("_l") else -1.0
        if skeleton:
            return (side * leg_x(side * x, y), leg_y(y), z)
        return (x + side * (0.10 - 0.0985), leg_y(y), z)

    out = [f"gmbd 1 name {name} mass {MASS:.3f} pelvis_height {PELVIS_HEIGHT:.4f} "
           f"ankle_up {ANKLE_UP} hip_back {HIP_BACK}"]
    faces_total = 0
    for role in ROLES:
        geom, centre, joint, frac, colour, strength = PARTS[role]
        c_centre, _, verts, faces, _ = cy[role]
        tris = []
        for f in faces:
            pts = []
            for k in f:
                vx, vy, vz, col = verts[k]
                w = place(role, to_world(role, c_centre, (vx, vy, vz)))
                pts.append((to_local(role, centre, w), DARK if black else tone(col)))
            tris.append(pts)
        if role == "head" and face_eyes and tris:
            # two eye sockets on a helmet's face, found from the head's own extent (the chin to the
            # crown, its width, its face): the unlit eye's colour, just behind the face's front
            pts = [to_world_local(role, centre, p) for t in tris for (p, _) in t]
            ys = [p[1] for p in pts]
            lo, hi = min(ys), max(ys)
            front = max(p[2] for p in pts)
            halfw = max(abs(p[0]) for p in pts)
            ey = lo + 0.62 * (hi - lo)
            m = Mesh()
            for sx in (1, -1):
                m.box((sx * 0.3 * halfw, ey, front - 0.01), (0.016, 0.007, 0.012), EYE)
            for (a, b, c, col) in m.tris:
                tris.append([(to_local(role, centre, a), col), (to_local(role, centre, b), col),
                             (to_local(role, centre, c), col)])
        if role == "head" and skull_eyes and tris:
            # a skull's eyes: deep in its orbits, found from the skull's own extent (the chin to the
            # crown, its width, its face), each a small ball of the unlit eye's colour
            pts = [to_world_local(role, centre, p) for t in tris for (p, _) in t]
            ys = [p[1] for p in pts]
            lo, hi = min(ys), max(ys)
            front = max(p[2] for p in pts)
            halfw = max(abs(p[0]) for p in pts)
            ey = lo + 0.6 * (hi - lo)
            m = Mesh()
            for sx in (1, -1):
                m.ball((sx * 0.3 * halfw, ey, front - 0.025), 0.009, EYE, n=6, m=4)
            for (a, b, c, col) in m.tris:
                tris.append([(to_local(role, centre, a), col), (to_local(role, centre, b), col),
                             (to_local(role, centre, c), col)])
        if role == "head" and eyes:
            # two eye sockets on the face, at the brow's height (the cyborg's own has none lit)
            m = Mesh()
            for sx in (1, -1):
                m.box((sx * EYE_X, t_neck + EYE_Y, EYE_Z), (0.016, 0.007, 0.012), EYE)
            for (a, b, c, col) in m.tris:
                tris.append([(to_local(role, centre, a), col), (to_local(role, centre, b), col),
                             (to_local(role, centre, c), col)])
        g = (f"box {geom[1]:.4f} {geom[2]:.4f} {geom[3]:.4f}" if geom[0] == "box"
             else f"capsule {geom[1]:.4f} {geom[2]:.4f}")
        cs = " ".join(f"{x:.4f}" for x in centre)
        js = " ".join(f"{x:.4f}" for x in joint)
        out.append(f"part {role} {g} centre {cs} joint {js} mass {frac} colour {colour} "
                   f"strength {strength} vertices {3 * len(tris)} faces {len(tris)}")
        for t in tris:
            for (p, col) in t:
                out.append(f"v {p[0]:.4f} {p[1]:.4f} {p[2]:.4f} {col[0]} {col[1]} {col[2]}")
        for n in range(len(tris)):
            out.append(f"f {3 * n} {3 * n + 1} {3 * n + 2}")
        faces_total += len(tris)
    with open(path, "w") as fh:
        fh.write("\n".join(out) + "\n")
    print(f"wrote {path} from {src}: {faces_total} faces")


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    here = os.path.dirname(os.path.abspath(__file__))
    bodies = os.path.join(here, "..", "bodies")
    ap.add_argument("--look", default="skeleton", choices=["skeleton", "bones", "cyborg"],
                    help="skeleton: rods, pistons and a helmet; bones: an anatomical skeleton; "
                    "cyborg: the evil cyborg's mesh refitted onto the robots' skeleton")
    ap.add_argument("--out", default="")
    ap.add_argument("--model", default="", help="refit this cut body (a .gmbd) onto the robots' "
                    "skeleton instead of the evil cyborg, without eye sockets: a candidate's still")
    ap.add_argument("--black", action="store_true", help="with --model: every point black metal")
    ap.add_argument("--skull", action="store_true", help="with --model: eyes deep in a skull's orbits")
    ap.add_argument("--eyes", action="store_true", help="with --model: two eye sockets on its face")
    args = ap.parse_args()
    if args.model:
        out = os.path.normpath(args.out or os.path.join(bodies, "trooper-candidate.gmbd"))
        refit(args.model, out, os.path.splitext(os.path.basename(out))[0], eyes=False,
              black=args.black, skull_eyes=args.skull, face_eyes=args.eyes)
        return
    name = {"skeleton": "trooper", "bones": "trooper-bones", "cyborg": "trooper-cyborg"}[args.look]
    out = os.path.normpath(args.out or os.path.join(bodies, name + ".gmbd"))
    if args.look == "cyborg":
        refit(os.path.join(bodies, "evil-cyborg.gmbd"), out, name)
    else:
        write(out, args.look, name)


if __name__ == "__main__":
    main()
