"""Quake's model format (IDPO, `.mdl`), read for the cutter and the retargeter.

A Quake model has no skeleton: every frame is the whole mesh again, each vertex packed to
a byte per axis. So the body is cut by region, not by bone: the rest frame's vertices are
sorted into the lab's fourteen parts by where they sit (height bands for the trunk and
the legs, a reach from the trunk for the arms, the elbow and the knee at the limb's
middle), a virtual bone is made for each part with its head at the joint, and from there
the cut runs as for a rigged model. An animation is fitted frame by frame: each part's
vertices, moved from the rest frame to the frame at hand, give one rigid rotation and
translation (Kabsch), which is the part's bone in that frame; `train/anim.py` retargets
those like any rig's.

Quake's units: x forward, y left, z up, about 32 to the metre; ten frames a second. The
skin is 8-bit with the game's palette (`gfx/palette.lmp`, 768 bytes), given with
`--palette`; without it, or with `--texture`, a PNG of the same layout colours the faces.
"""

import struct

import numpy as np

HEADER = "<4si3f3ff3f8if"   # ident, version, scale, translate, boundingradius, eye, counts..., size
PARTS = ["pelvis", "abdomen", "chest", "head", "upper_arm_l", "forearm_l", "upper_arm_r", "forearm_r",
         "thigh_l", "shin_l", "thigh_r", "shin_r", "foot_l", "foot_r"]
PARENT = {"pelvis": None, "abdomen": "pelvis", "chest": "abdomen", "head": "chest",
          "upper_arm_l": "chest", "forearm_l": "upper_arm_l", "upper_arm_r": "chest", "forearm_r": "upper_arm_r",
          "thigh_l": "pelvis", "shin_l": "thigh_l", "thigh_r": "pelvis", "shin_r": "thigh_r",
          "foot_l": "shin_l", "foot_r": "shin_r"}

# Where the joints sit, as shares of the standing height from the soles, and how far out
# from the trunk's axis, to the side or to the front, a point has to be to belong to an
# arm (shares of the height).
BANDS = dict(neck=0.84, shoulder=0.78, chest=0.64, waist=0.54, hip=0.49, knee=0.26, ankle=0.07, arm_side=0.13, arm_front=0.10)


class Mdl:
    """The file: skins, texture coordinates, triangles, and frames of vertices (Quake's axes, units)."""

    def __init__(self, path):
        raw = open(path, "rb").read()
        if raw[:4] != b"IDPO":
            raise ValueError(f"{path}: not a Quake model ({raw[:4]!r})")
        fields = struct.unpack_from(HEADER, raw, 0)
        self.scale = np.array(fields[2:5])
        self.translate = np.array(fields[5:8])
        (self.numskins, self.skinwidth, self.skinheight, self.numverts, self.numtris,
         self.numframes, self.synctype, self.flags) = fields[12:20]
        at = struct.calcsize(HEADER)
        self.skins = []
        for _ in range(self.numskins):
            group = struct.unpack_from("<i", raw, at)[0]
            at += 4
            if group == 0:
                self.skins.append(np.frombuffer(raw, dtype=np.uint8, count=self.skinwidth * self.skinheight, offset=at).reshape(self.skinheight, self.skinwidth))
                at += self.skinwidth * self.skinheight
            else:
                n = struct.unpack_from("<i", raw, at)[0]
                at += 4 + 4 * n
                for _ in range(n):
                    self.skins.append(np.frombuffer(raw, dtype=np.uint8, count=self.skinwidth * self.skinheight, offset=at).reshape(self.skinheight, self.skinwidth))
                    at += self.skinwidth * self.skinheight
        st = np.frombuffer(raw, dtype="<i4", count=self.numverts * 3, offset=at).reshape(-1, 3)
        self.onseam, self.s, self.t = st[:, 0].copy(), st[:, 1].copy(), st[:, 2].copy()
        at += self.numverts * 12
        tri = np.frombuffer(raw, dtype="<i4", count=self.numtris * 4, offset=at).reshape(-1, 4)
        self.facesfront, self.tris = tri[:, 0].copy(), tri[:, 1:].copy()
        at += self.numtris * 16
        self.frames = []     # (name, vertices (numverts, 3) in Quake units)
        for _ in range(self.numframes):
            kind = struct.unpack_from("<i", raw, at)[0]
            at += 4
            if kind == 0:
                at = self._simple(raw, at)
            else:
                n = struct.unpack_from("<i", raw, at)[0]
                at += 4 + 8 + 4 * n   # the group's bounds and its frames' times
                for _ in range(n):
                    at = self._simple(raw, at)

    def _simple(self, raw, at):
        at += 8   # bboxmin, bboxmax
        name = raw[at:at + 16].split(b"\0")[0].decode("latin-1")
        at += 16
        packed = np.frombuffer(raw, dtype=np.uint8, count=self.numverts * 4, offset=at).reshape(-1, 4)
        at += self.numverts * 4
        self.frames.append((name, packed[:, :3].astype(np.float64) * self.scale + self.translate))
        return at

    def uv(self, tri, corner):
        """Texture coordinates of a triangle's corner, with the back faces' seam shift, in 0..1."""
        v = self.tris[tri, corner]
        s = self.s[v] + (self.skinwidth / 2 if self.onseam[v] and not self.facesfront[tri] else 0)
        return (s + 0.5) / self.skinwidth, (self.t[v] + 0.5) / self.skinheight


def to_y_up(p):
    """Quake's x forward, y left, z up to the lab's y up with x forward kept (+x facing)."""
    q = np.asarray(p, dtype=np.float64)
    out = np.empty_like(q)
    out[..., 0] = q[..., 0]
    out[..., 1] = q[..., 2]
    out[..., 2] = -q[..., 1]
    return out


class Regions:
    """The sorting of a model's rest vertices into the fourteen parts.

    `part`: each vertex's part (an index into PARTS). `heads`: the joint heads by part
    name. `sets`: per part, the vertices its rigid motion is fitted from: its own and the
    ring vertices it shares with its neighbours (a low-poly thigh is a hip ring and a knee
    ring with nothing between; the two rings together move as the thigh). `face_part`: each
    triangle's part, the one whose motion over the frames explains its corners best (a face
    spanning the hip ring and the knee ring is a thigh face though no corner is labelled
    thigh); None without triangles or frames."""

    def __init__(self, part, heads, sets, face_part):
        self.part, self.heads, self.sets, self.face_part = part, heads, sets, face_part

    def __iter__(self):   # the old pair, for `part, heads = regions(...)`
        return iter((self.part, self.heads))


def regions(rest, bands=None, frames=None, tris=None):
    """The rest vertices sorted into parts (a Regions), from a y-up rest frame facing +x.
    Sides: left is -z here (the model's own left).

    With `frames` (the model's frames, y-up), the doubtful vertices, the band out to the
    side where a hanging hand and an outer thigh, or an arm and the chest's edge, sit at
    the same reach, are given to the part whose rigid motion over the frames explains them
    best: fit every part from its sure vertices, assign each doubtful vertex to the
    candidate with the least residual, and go again. A model of a few hundred vertices
    (Quake's zombie has 177) cannot be sorted by position alone. With `tris` as well, each
    part is fitted from its vertices and the ring it shares with its neighbours, and the
    faces are sorted by the same motion test."""
    b = dict(BANDS, **(bands or {}))
    y = rest[:, 1]
    lo, hi = y.min(), y.max()
    height = hi - lo
    h = (y - lo) / height
    trunk = (h > b["hip"]) & (h < b["neck"])
    axis_x = np.median(rest[trunk, 0]) if trunk.any() else np.median(rest[:, 0])
    axis_z = np.median(rest[trunk, 2]) if trunk.any() else np.median(rest[:, 2])
    left = rest[:, 2] < axis_z
    side = np.abs(rest[:, 2] - axis_z) / height
    part = np.full(len(rest), -1)
    part[h >= b["neck"]] = PARTS.index("head")
    # An arm is what sits out to the side of the trunk, or out in front of it (a zombie's).
    # Hanging arms reach below the hip, so the side test runs down to the knee (a leg sits
    # nearer the axis than a hand does); the front test only above the hip, where a bent
    # knee cannot reach.
    out_side = side > b["arm_side"]
    out_front = (rest[:, 0] - axis_x) > b["arm_front"] * height
    arm = (h < b["neck"]) & (((h > b["knee"]) & out_side) | ((h > b["hip"] + 0.05) & out_front))
    torso = (h >= b["hip"]) & (h < b["neck"]) & ~arm
    part[torso & (h >= b["chest"])] = PARTS.index("chest")
    part[torso & (h >= b["waist"]) & (h < b["chest"])] = PARTS.index("abdomen")
    part[torso & (h < b["waist"])] = PARTS.index("pelvis")
    legs = (h < b["hip"]) & ~arm
    for s, sel in (("l", left), ("r", ~left)):
        part[legs & sel & (h >= b["knee"])] = PARTS.index(f"thigh_{s}")
        part[legs & sel & (h < b["knee"]) & (h >= b["ankle"])] = PARTS.index(f"shin_{s}")
        part[legs & sel & (h < b["ankle"])] = PARTS.index(f"foot_{s}")
        split_arm(rest, part, arm & sel, s, axis_x, axis_z, lo, height, b)
    part[part < 0] = PARTS.index("pelvis")
    geo = Geo(rest, h, left, axis_x, axis_z, lo, height, b)
    face_part = None
    if frames is not None and len(frames) > 1:
        doubtful = (h > b["knee"]) & (h < b["neck"]) & (side > b["arm_side"] - 0.06) & (side < b["arm_side"] + 0.09)
        part = refine(rest, part, doubtful, left, frames, geo)
        # The arm's halves are split by reach again: a zombie's arm swings from the
        # shoulder with the elbow hardly bending, so its halves move alike and the motion
        # test would sort them by chance, with the elbow landing anywhere.
        for s_, sel in (("l", left), ("r", ~left)):
            split_arm(rest, part, np.isin(part, [PARTS.index(f"upper_arm_{s_}"), PARTS.index(f"forearm_{s_}")]), s_, axis_x, axis_z, lo, height, b)
        if tris is not None:
            face_part = sort_faces(rest, part, adjacency(len(rest), tris), frames, tris, geo)
    return Regions(part, heads_of(rest, part, h, left, axis_x, axis_z, lo, height, b), fit_sets(part, geo), face_part)


class Geo:
    """The rest frame's measures the fitters need: each vertex's share of the height `h`,
    its side, the trunk's axis, the floor, the height and the bands."""

    def __init__(self, rest, h, left, axis_x, axis_z, lo, height, b):
        self.rest, self.h, self.left, self.axis_x, self.axis_z, self.lo, self.height, self.b = rest, h, left, axis_x, axis_z, lo, height, b


def adjacency(n, tris):
    """Each vertex's neighbours over the triangles' edges, as a list of sets."""
    adj = [set() for _ in range(n)]
    for a, b_, c in np.asarray(tris).reshape(-1, 3):
        adj[a].update((int(b_), int(c)))
        adj[b_].update((int(a), int(c)))
        adj[c].update((int(a), int(b_)))
    return adj


def fit_sets(part, geo):
    """Per part, the vertices its rigid motion is fitted from: its own and the rings of
    vertices at its joints, shared with its neighbours. A coarse mesh's shin is a knee ring
    and an ankle ring with nothing between, and it is the two rings that move as the shin;
    an arm's rings are the vertices around the shoulder and the elbow."""
    h, b, left, rest, height = geo.h, geo.b, geo.left, geo.rest, geo.height
    of = lambda *names: np.isin(part, [PARTS.index(n) for n in names])
    ring = lambda sel, at, width=0.05: sel & (np.abs(h - at) <= width)
    torso = of("pelvis", "abdomen", "chest")
    legs = of("thigh_l", "shin_l", "foot_l", "thigh_r", "shin_r", "foot_r")
    heads = heads_of(rest, part, h, left, geo.axis_x, geo.axis_z, geo.lo, height, b)
    around = lambda sel, at, radius=0.06: sel & (np.linalg.norm(rest - at, axis=1) <= radius * height)
    rings = {
        "pelvis": ring(torso | legs, b["hip"]) | ring(torso, b["waist"]),
        "abdomen": ring(torso, b["waist"]) | ring(torso, b["chest"]),
        "chest": ring(torso, b["chest"]) | ring(torso | of("head"), b["neck"]),
        "head": ring(torso | of("head"), b["neck"]),
    }
    for s_, sel in (("l", left), ("r", ~left)):
        leg = of(f"thigh_{s_}", f"shin_{s_}", f"foot_{s_}")
        arm = of(f"upper_arm_{s_}", f"forearm_{s_}")
        rings[f"thigh_{s_}"] = ring(leg | (torso & sel), b["hip"]) | ring(leg, b["knee"])
        rings[f"shin_{s_}"] = ring(leg, b["knee"]) | ring(leg, b["ankle"])
        rings[f"foot_{s_}"] = ring(leg, b["ankle"])
        rings[f"upper_arm_{s_}"] = around(arm | torso, heads[f"upper_arm_{s_}"]) | around(arm, heads[f"forearm_{s_}"])
        rings[f"forearm_{s_}"] = around(arm, heads[f"forearm_{s_}"])
        rings["chest"] = rings["chest"] | around(arm | torso, heads[f"upper_arm_{s_}"])
    return [(part == k) | rings[name] for k, name in enumerate(PARTS)]


def motions_of(rest, part, frames, geo, doubtful=None):
    """Each part's rigid motion per frame, (R, t), from its fit set; a part short of three
    vertices borrows the doubtful ones nearest its own. Parts with nothing to fit are
    left out."""
    motions = {}
    for k, sel in enumerate(fit_sets(part, geo)):
        if sel.sum() < 4 and sel.any() and doubtful is not None:
            centre = rest[sel].mean(axis=0)
            pool = np.flatnonzero(doubtful & ~sel)
            nearest = pool[np.argsort(np.linalg.norm(rest[pool] - centre, axis=1))[: 4 - sel.sum()]]
            sel = sel.copy()
            sel[nearest] = True
        if sel.sum() < 3:
            continue
        motions[k] = [kabsch(rest[sel], f[sel]) for f in frames]
    return motions


def residual(motion, rest, frames, ids):
    """The median over the frames of a motion's error on the given vertices."""
    return np.median([np.linalg.norm(rest[ids] @ r.T + t - f[ids], axis=1).sum() for (r, t), f in zip(motion, frames)])


def sort_faces(rest, part, adj, frames, tris, geo):
    """Each triangle's part: among the parts of its corners and their mesh neighbours, the
    one whose motion explains the three corners best."""
    motions = motions_of(rest, part, frames, geo)
    out = np.zeros(len(tris), dtype=int)
    for i, ids in enumerate(np.asarray(tris).reshape(-1, 3)):
        own = set(int(part[v]) for v in ids)
        cands = set(own)
        for v in ids:
            cands.update(int(part[n]) for n in adj[v])
        cands = [k for k in cands if k in motions]
        if not cands:
            out[i] = part[ids[0]]
            continue
        # A neighbour's motion has to explain the face clearly better than a corner's own
        # part's does to take it: two parts about a joint that hardly bends (a shuffling
        # zombie's ankle) move alike, and a tie goes to the corners.
        out[i] = min(cands, key=lambda k: residual(motions[k], rest, frames, ids) * (0.75 if k in own else 1.0))
    return out


def split_arm(rest, part, a, s, axis_x, axis_z, lo, height, b):
    """The arm's vertices into the upper arm and the forearm, halfway from the shoulder (the
    arm's point nearest the trunk's top) to the hand (the farthest from the shoulder)."""
    if not a.any():
        return
    pts = rest[a]
    top = np.array([axis_x, lo + b["shoulder"] * height, axis_z])
    shoulder = pts[np.argmin(np.linalg.norm(pts - top, axis=1))]
    hand = pts[np.argmax(np.linalg.norm(pts - shoulder, axis=1))]
    along = hand - shoulder
    length = np.linalg.norm(along)
    if length > 1e-6:
        along = along / length
    t = (pts - shoulder) @ along
    idx = np.flatnonzero(a)
    part[idx[t < 0.5 * length]] = PARTS.index(f"upper_arm_{s}")
    part[idx[t >= 0.5 * length]] = PARTS.index(f"forearm_{s}")


def refine(rest, part, doubtful, left, frames, geo, rounds=3):
    """The doubtful vertices re-sorted by which part's rigid motion over the frames fits
    them best (the median residual over the frames), among the parts on their side and the
    trunk's."""
    frames = [np.asarray(f, dtype=np.float64) for f in frames]
    trunk = [PARTS.index(n) for n in ("pelvis", "abdomen", "chest")]
    limbs = {s: [PARTS.index(f"{n}_{s}") for n in ("thigh", "upper_arm", "forearm")] for s in "lr"}
    for _ in range(rounds):
        motions = motions_of(rest, part, frames, geo, doubtful)
        for v in np.flatnonzero(doubtful):
            cands = [k for k in trunk + limbs["l" if left[v] else "r"] if k in motions]
            if cands:
                part[v] = min(cands, key=lambda k: residual(motions[k], rest, frames, [v]))
    return part


def heads_of(rest, part, h, left, axis_x, axis_z, lo, height, b):
    """The joint heads from the final regions: each the mean of its part's points around
    the joint's height (the trunk's on the trunk, a leg's on that leg), so a bent rest pose
    (a Quake stand is a crouch) reads as bent: the retargeter takes the rest limb
    directions from these heads."""
    of = lambda *names: np.isin(part, [PARTS.index(n) for n in names])
    torso = of("pelvis", "abdomen", "chest")
    legs = of("thigh_l", "shin_l", "foot_l", "thigh_r", "shin_r", "foot_r")

    def joint(sel, at, width=0.04, fallback=None):
        near = sel & (np.abs(h - at) <= width)
        if near.sum() >= 2:
            return rest[near].mean(axis=0)
        return fallback if fallback is not None else np.array([axis_x, lo + at * height, axis_z])

    heads = {}
    heads["pelvis"] = joint(torso | legs, b["hip"])
    heads["abdomen"] = joint(torso, b["waist"])
    heads["chest"] = joint(torso, b["chest"])
    heads["head"] = joint(torso | of("head"), b["neck"])
    for s, sel in (("l", left), ("r", ~left)):
        leg = of(f"thigh_{s}", f"shin_{s}", f"foot_{s}")
        zc = np.median(rest[leg, 2]) if leg.any() else axis_z + (-1 if s == "l" else 1) * 0.06 * height
        xc = np.median(rest[leg, 0]) if leg.any() else axis_x
        heads[f"thigh_{s}"] = joint(leg | (torso & sel), b["hip"], 0.03, np.array([xc, lo + b["hip"] * height, zc]))
        heads[f"shin_{s}"] = joint(leg, b["knee"], 0.04, np.array([xc, lo + b["knee"] * height, zc]))
        heads[f"foot_{s}"] = joint(leg, b["ankle"], 0.03, np.array([xc, lo + b["ankle"] * height, zc]))
        upper, fore = of(f"upper_arm_{s}"), of(f"forearm_{s}")
        if upper.any() and fore.any():
            pts = rest[upper | fore]
            top = np.array([axis_x, lo + b["shoulder"] * height, axis_z])
            shoulder = pts[np.argmin(np.linalg.norm(pts - top, axis=1))]
            # The elbow sits where the two parts meet: between the forearm's point nearest
            # the shoulder and the upper arm's point farthest from it.
            heads[f"upper_arm_{s}"] = shoulder
            near = rest[fore][np.argmin(np.linalg.norm(rest[fore] - shoulder, axis=1))]
            far = rest[upper][np.argmax(np.linalg.norm(rest[upper] - shoulder, axis=1))]
            heads[f"forearm_{s}"] = 0.5 * (near + far)
        elif upper.any() or fore.any():
            pts = rest[upper | fore]
            top = np.array([axis_x, lo + b["shoulder"] * height, axis_z])
            shoulder = pts[np.argmin(np.linalg.norm(pts - top, axis=1))]
            hand = pts[np.argmax(np.linalg.norm(pts - shoulder, axis=1))]
            heads[f"upper_arm_{s}"] = shoulder
            heads[f"forearm_{s}"] = 0.5 * (shoulder + hand)
        else:
            zs = axis_z + (-1 if s == "l" else 1) * 0.12 * height
            heads[f"upper_arm_{s}"] = np.array([axis_x, lo + b["shoulder"] * height, zs])
            heads[f"forearm_{s}"] = np.array([axis_x, lo + (b["shoulder"] - 0.16) * height, zs])
    return heads


def kabsch(src, dst):
    """The rotation R and translation t with dst ≈ src @ R.T + t, least squares."""
    cs, cd = src.mean(axis=0), dst.mean(axis=0)
    h = (src - cs).T @ (dst - cd)
    u, _, vt = np.linalg.svd(h)
    d = np.sign(np.linalg.det(vt.T @ u.T))
    r = vt.T @ np.diag([1.0, 1.0, d]) @ u.T
    return r, cd - r @ cs


def fit_frames(mdl, regions, rest_index=0):
    """Each frame's world matrix per part (4x4, y-up, +x facing): the rest frame's head
    carried by the rigid fit of the part's fit set from the rest frame to that frame."""
    rest = to_y_up(mdl.frames[rest_index][1])
    out = []
    for _, verts in mdl.frames:
        now = to_y_up(verts)
        worlds = {}
        for k, name in enumerate(PARTS):
            sel = regions.sets[k]
            m = np.eye(4)
            if sel.sum() >= 3:
                r, t = kabsch(rest[sel], now[sel])
                m[:3, :3] = r
                m[:3, 3] = r @ regions.heads[name] + t
            else:
                m[:3, 3] = regions.heads[name]
            worlds[name] = m
        out.append(worlds)
    return out


def palette_from(path):
    raw = open(path, "rb").read()
    if len(raw) < 768:
        raise ValueError(f"{path}: a Quake palette is 768 bytes")
    return np.frombuffer(raw, dtype=np.uint8, count=768).reshape(256, 3).astype(np.float64) / 255.0
