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


def regions(rest, bands=None):
    """Each rest vertex's part (an index into PARTS) and the joint heads, from a y-up rest
    frame facing +x. Sides: left is -z here (the model's own left)."""
    b = dict(BANDS, **(bands or {}))
    y = rest[:, 1]
    lo, hi = y.min(), y.max()
    height = hi - lo
    h = (y - lo) / height
    trunk = (h > b["hip"]) & (h < b["neck"])
    axis_x = np.median(rest[trunk, 0]) if trunk.any() else np.median(rest[:, 0])
    axis_z = np.median(rest[trunk, 2]) if trunk.any() else np.median(rest[:, 2])
    left = rest[:, 2] < axis_z
    part = np.full(len(rest), -1)
    part[h >= b["neck"]] = PARTS.index("head")
    # An arm is what sits out to the side of the trunk, or out in front of it (a zombie's).
    out_side = np.abs(rest[:, 2] - axis_z) > b["arm_side"] * height
    out_front = (rest[:, 0] - axis_x) > b["arm_front"] * height
    arm = (h > b["hip"] + 0.05) & (h < b["neck"]) & (out_side | out_front)
    torso = (h >= b["hip"]) & (h < b["neck"]) & ~arm
    part[torso & (h >= b["chest"])] = PARTS.index("chest")
    part[torso & (h >= b["waist"]) & (h < b["chest"])] = PARTS.index("abdomen")
    part[torso & (h < b["waist"])] = PARTS.index("pelvis")
    legs = h < b["hip"]
    for side, sel in (("l", left), ("r", ~left)):
        part[legs & sel & (h >= b["knee"])] = PARTS.index(f"thigh_{side}")
        part[legs & sel & (h < b["knee"]) & (h >= b["ankle"])] = PARTS.index(f"shin_{side}")
        part[legs & sel & (h < b["ankle"])] = PARTS.index(f"foot_{side}")
    # A joint's head is the mean of the points around its height (the trunk's on the
    # trunk, a leg's on that leg), so a bent rest pose (a Quake stand is a crouch) reads
    # as bent: the retargeter takes the rest limb directions from these heads.
    def joint(sel, at, width=0.04, fallback=None):
        near = sel & (np.abs(h - at) <= width)
        if near.sum() >= 2:
            return rest[near].mean(axis=0)
        return fallback if fallback is not None else np.array([axis_x, lo + at * height, axis_z])

    trunk_or_head = torso | (h >= b["neck"])
    heads = {}
    heads["pelvis"] = joint(torso | legs, b["hip"])
    heads["abdomen"] = joint(torso, b["waist"])
    heads["chest"] = joint(torso, b["chest"])
    heads["head"] = joint(trunk_or_head, b["neck"])
    for side, sel in (("l", left), ("r", ~left)):
        leg = legs & sel
        zc = np.median(rest[leg, 2]) if leg.any() else axis_z + (-1 if side == "l" else 1) * 0.06 * height
        xc = np.median(rest[leg, 0]) if leg.any() else axis_x
        heads[f"thigh_{side}"] = joint(leg | (torso & sel), b["hip"], 0.03, np.array([xc, lo + b["hip"] * height, zc]))
        heads[f"shin_{side}"] = joint(leg, b["knee"], 0.04, np.array([xc, lo + b["knee"] * height, zc]))
        heads[f"foot_{side}"] = joint(leg, b["ankle"], 0.03, np.array([xc, lo + b["ankle"] * height, zc]))
        a = arm & sel
        if a.any():
            pts = rest[a]
            # The shoulder is the arm's point nearest the trunk's top; the hand the farthest
            # from it; the elbow halfway, and the forearm what lies past it.
            top = np.array([axis_x, lo + b["shoulder"] * height, axis_z])
            shoulder = pts[np.argmin(np.linalg.norm(pts - top, axis=1))]
            hand = pts[np.argmax(np.linalg.norm(pts - shoulder, axis=1))]
            along = hand - shoulder
            length = np.linalg.norm(along)
            if length > 1e-6:
                along = along / length
            t = (pts - shoulder) @ along
            idx = np.flatnonzero(a)
            part[idx[t < 0.5 * length]] = PARTS.index(f"upper_arm_{side}")
            part[idx[t >= 0.5 * length]] = PARTS.index(f"forearm_{side}")
            heads[f"upper_arm_{side}"] = shoulder
            heads[f"forearm_{side}"] = shoulder + along * 0.5 * length
        else:
            zs = axis_z + (-1 if side == "l" else 1) * 0.12 * height
            heads[f"upper_arm_{side}"] = np.array([axis_x, lo + b["shoulder"] * height, zs])
            heads[f"forearm_{side}"] = np.array([axis_x, lo + (b["shoulder"] - 0.16) * height, zs])
    part[part < 0] = PARTS.index("pelvis")
    return part, heads


def kabsch(src, dst):
    """The rotation R and translation t with dst ≈ src @ R.T + t, least squares."""
    cs, cd = src.mean(axis=0), dst.mean(axis=0)
    h = (src - cs).T @ (dst - cd)
    u, _, vt = np.linalg.svd(h)
    d = np.sign(np.linalg.det(vt.T @ u.T))
    r = vt.T @ np.diag([1.0, 1.0, d]) @ u.T
    return r, cd - r @ cs


def fit_frames(mdl, part, heads, rest_index=0):
    """Each frame's world matrix per part (4x4, y-up, +x facing): the rest frame's head
    carried by the rigid fit of the part's vertices from the rest frame to that frame."""
    rest = to_y_up(mdl.frames[rest_index][1])
    out = []
    for _, verts in mdl.frames:
        now = to_y_up(verts)
        worlds = {}
        for k, name in enumerate(PARTS):
            sel = part == k
            m = np.eye(4)
            if sel.sum() >= 3:
                r, t = kabsch(rest[sel], now[sel])
                m[:3, :3] = r
                m[:3, 3] = r @ heads[name] + t
            else:
                m[:3, 3] = heads[name]
            worlds[name] = m
        out.append(worlds)
    return out


def palette_from(path):
    raw = open(path, "rb").read()
    if len(raw) < 768:
        raise ValueError(f"{path}: a Quake palette is 768 bytes")
    return np.frombuffer(raw, dtype=np.uint8, count=768).reshape(256, 3).astype(np.float64) / 255.0
