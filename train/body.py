#!/usr/bin/env python3
"""Cuts a rigged humanoid model (glTF 2.0 `.glb`/`.gltf`, FBX, or a GoldSrc `.mdl`) into the lab's
fourteen rigid parts and writes a body file (`bodies/NAME.gmbd`, `humanoid::Spec`):

    train/.venv/bin/python -I train/body.py model.fbx --out bodies/name.gmbd --height 1.8 --preview name.png

Every vertex goes with the bone that weighs most on it, every bone with one of the fourteen
roles (by its name, or `--map role=bone` for a rig the names do not place), and every face
with the role its corners mostly belong to. The model is re-posed into the lab's bind pose
(standing along +Y, facing +Z, arms out along ±X, pelvis origin at the hips) by turning each
limb from where the rig rests to where the lab's joints expect it, so the clips and joint
conventions carry over unchanged. A capsule is fitted to each part's piece (a box to a foot),
the capsule man's mass fractions are kept, and the whole is scaled to `--height` and weighs
`--mass` (default 80 kg scaled by the cube of the height against 1.80 m). Faces are flat:
each takes one colour, the texture sampled over the face times the material's colour.
Pillow decodes the textures (the one dependency beyond numpy); the FBX reader is this
file's own, no Blender needed.

The pieces are rigid, so the model shows its joints when it bends: the look of the games the
owner named, and the gibs are the parts themselves.
"""
import argparse
import base64
import io
import json
import math
import os
import re
import struct
import sys
import zlib

import numpy as np

ROLES = [
    "pelvis", "abdomen", "chest", "head", "upper_arm_l", "forearm_l", "upper_arm_r",
    "forearm_r", "thigh_l", "shin_l", "thigh_r", "shin_r", "foot_l", "foot_r",
]
PARENT = {
    "pelvis": None, "abdomen": "pelvis", "chest": "abdomen", "head": "chest",
    "upper_arm_l": "chest", "forearm_l": "upper_arm_l", "upper_arm_r": "chest",
    "forearm_r": "upper_arm_r", "thigh_l": "pelvis", "shin_l": "thigh_l",
    "thigh_r": "pelvis", "shin_r": "thigh_r", "foot_l": "shin_l", "foot_r": "shin_r",
}
# The capsule man's shares of the body's mass, by role (humanoid::PARTS).
MASS_FRACTION = {
    "pelvis": 0.142, "abdomen": 0.139, "chest": 0.216, "head": 0.081,
    "upper_arm_l": 0.028, "forearm_l": 0.022, "upper_arm_r": 0.028, "forearm_r": 0.022,
    "thigh_l": 0.100, "shin_l": 0.061, "thigh_r": 0.100, "shin_r": 0.061,
    "foot_l": 0.015, "foot_r": 0.015,
}
# The player's palette index a shape would take; a meshed part is drawn by its mesh.
COLOUR = {
    "head": 3, "forearm_l": 3, "forearm_r": 3, "pelvis": 5, "thigh_l": 5, "thigh_r": 5,
    "shin_l": 5, "shin_r": 5, "foot_l": 6, "foot_r": 6,
}
# The direction each role's capsule runs in the bind pose, root joint to the next.
AXIS = {
    "pelvis": (0, 1, 0), "abdomen": (0, 1, 0), "chest": (0, 1, 0), "head": (0, 1, 0),
    "upper_arm_l": (1, 0, 0), "forearm_l": (1, 0, 0), "upper_arm_r": (-1, 0, 0),
    "forearm_r": (-1, 0, 0), "thigh_l": (0, -1, 0), "shin_l": (0, -1, 0),
    "thigh_r": (0, -1, 0), "shin_r": (0, -1, 0), "foot_l": (0, 0, 1), "foot_r": (0, 0, 1),
}
NEXT = {"abdomen": "chest", "chest": "head", "upper_arm_l": "forearm_l", "upper_arm_r": "forearm_r",
        "thigh_l": "shin_l", "thigh_r": "shin_r", "shin_l": "foot_l", "shin_r": "foot_r"}


# ---- textures and colours ------------------------------------------------------------------

class Palette:
    """Face colours from materials: a flat colour, or a texture sampled over the face."""

    def __init__(self):
        self.images = {}

    def image(self, key, loader):
        if key not in self.images:
            try:
                self.images[key] = loader()
            except Exception as e:   # a texture that will not decode is a flat colour
                print(f"texture {key}: {e}", file=sys.stderr)
                self.images[key] = None
        return self.images[key]

    @staticmethod
    def decode(data):
        from PIL import Image
        return np.asarray(Image.open(io.BytesIO(data)).convert("RGB"), dtype=np.float64) / 255.0

    @staticmethod
    def sample(im, uvs, base, flip_v):
        if im is None or uvs is None:
            return base
        h, w = im.shape[:2]
        samples = list(uvs) + [uvs.mean(axis=0)]
        # Points inside the face too, so a textured face averages its own area.
        for a, b, c in [(0.5, 0.25, 0.25), (0.25, 0.5, 0.25), (0.25, 0.25, 0.5), (1 / 3, 1 / 3, 1 / 3)]:
            samples.append(a * uvs[0] + b * uvs[1] + c * uvs[2])
        cols = []
        for u, v in samples:
            if flip_v:
                v = 1.0 - v
            x = int(math.floor((u % 1.0) * w)) % w
            y = int(math.floor((v % 1.0) * h)) % h
            cols.append(im[y, x])
        return base * np.mean(cols, axis=0)


# ---- glTF --------------------------------------------------------------------------------

COMPONENT = {5120: "i1", 5121: "u1", 5122: "i2", 5123: "u2", 5125: "u4", 5126: "f4"}
WIDTH = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}


class Gltf:
    def __init__(self, path):
        self.dir = os.path.dirname(os.path.abspath(path))
        raw = open(path, "rb").read()
        self.chunks = []
        if raw[:4] == b"glTF":
            _, _, length = struct.unpack("<III", raw[:12])
            at = 12
            while at < length:
                n, kind = struct.unpack("<II", raw[at:at + 8])
                data = raw[at + 8:at + 8 + n]
                at += 8 + n
                if kind == 0x4E4F534A:
                    self.json = json.loads(data.decode("utf-8"))
                else:
                    self.chunks.append(data)
        else:
            self.json = json.loads(raw.decode("utf-8"))
        self.buffers = []
        for i, b in enumerate(self.json.get("buffers", [])):
            uri = b.get("uri")
            if uri is None:
                self.buffers.append(self.chunks[i] if i < len(self.chunks) else self.chunks[0])
            elif uri.startswith("data:"):
                self.buffers.append(base64.b64decode(uri.split(",", 1)[1]))
            else:
                self.buffers.append(open(os.path.join(self.dir, uri), "rb").read())

    def view(self, index):
        v = self.json["bufferViews"][index]
        buf = self.buffers[v["buffer"]]
        at = v.get("byteOffset", 0)
        return buf[at:at + v["byteLength"]], v.get("byteStride")

    def accessor(self, index):
        a = self.json["accessors"][index]
        n, width = a["count"], WIDTH[a["type"]]
        dtype = np.dtype(COMPONENT[a["componentType"]]).newbyteorder("<")
        out = np.zeros((n, width), dtype=np.float64)
        if "bufferView" in a:
            data, stride = self.view(a["bufferView"])
            at = a.get("byteOffset", 0)
            item = dtype.itemsize * width
            if stride and stride != item:
                rows = np.frombuffer(data, dtype=np.uint8)
                for i in range(n):
                    out[i] = np.frombuffer(rows[at + i * stride:at + i * stride + item].tobytes(), dtype=dtype)
            else:
                out[:] = np.frombuffer(data, dtype=dtype, count=n * width, offset=at).reshape(n, width)
        if a.get("normalized"):
            if dtype.kind == "u":
                out /= float(2 ** (8 * dtype.itemsize) - 1)
            elif dtype.kind == "i":
                out = np.maximum(out / float(2 ** (8 * dtype.itemsize - 1) - 1), -1.0)
        return out

    def image_bytes(self, index):
        im = self.json["images"][index]
        if "bufferView" in im:
            return self.view(im["bufferView"])[0]
        if im.get("uri", "").startswith("data:"):
            return base64.b64decode(im["uri"].split(",", 1)[1])
        return open(os.path.join(self.dir, im["uri"]), "rb").read()


def trs(node):
    if "matrix" in node:
        return np.array(node["matrix"], dtype=np.float64).reshape(4, 4).T
    t = np.array(node.get("translation", [0, 0, 0]), dtype=np.float64)
    q = np.array(node.get("rotation", [0, 0, 0, 1]), dtype=np.float64)
    s = np.array(node.get("scale", [1, 1, 1]), dtype=np.float64)
    m = np.eye(4)
    m[:3, :3] = quat_matrix(q) * s[None, :]
    m[:3, 3] = t
    return m


def quat_matrix(q):
    x, y, z, w = q
    return np.array([
        [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
        [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
        [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
    ])


def load_gltf(path, args, say):
    """Bones {id: {name, parent, head}} and faces [(corner bone ids, xyz(3,3), rgb)] in the
    model's world rest space."""
    g = Gltf(path)
    nodes = g.json.get("nodes", [])
    parent = {}
    for i, n in enumerate(nodes):
        for c in n.get("children", []):
            parent[c] = i
    world = [None] * len(nodes)

    def world_of(i):
        if world[i] is None:
            local = trs(nodes[i])
            world[i] = local if i not in parent else world_of(parent[i]) @ local
        return world[i]

    skins = g.json.get("skins", [])
    joint_nodes = sorted({j for s in skins for j in s["joints"]})
    bones = {}
    for i in joint_nodes:
        bones[i] = dict(name=nodes[i].get("name", f"node{i}"), parent=parent.get(i), head=world_of(i)[:3, 3].copy())
    # Nodes carrying rigid meshes under a bone count as that bone.
    for i, n in enumerate(nodes):
        if "mesh" in n and i not in bones:
            bones[i] = dict(name=nodes[i].get("name", f"node{i}"), parent=parent.get(i), head=world_of(i)[:3, 3].copy(), mesh_only=True)
    for i in list(bones):
        p = bones[i]["parent"]
        while p is not None and p not in bones:
            p = parent.get(p)
        bones[i]["parent"] = p

    palette = Palette()
    materials = g.json.get("materials", [])
    textures = g.json.get("textures", [])
    overrides = texture_overrides(args.texture, palette)

    def face_colour(mat_index, uvs):
        base = np.array([0.7, 0.7, 0.7])
        mat_name = materials[mat_index].get("name", "") if mat_index is not None and mat_index < len(materials) else ""
        im = overrides(mat_name)
        if mat_index is not None and mat_index < len(materials):
            pbr = materials[mat_index].get("pbrMetallicRoughness", {})
            base = np.array(pbr.get("baseColorFactor", [1, 1, 1, 1])[:3], dtype=np.float64)
            tex = pbr.get("baseColorTexture")
            if im is None and tex is not None and textures[tex["index"]].get("source") is not None:
                src = textures[tex["index"]]["source"]
                im = palette.image(("gltf", src), lambda: Palette.decode(g.image_bytes(src)))
        return Palette.sample(im, uvs, base, flip_v=False)

    tris = []
    for ni, node in enumerate(nodes):
        if "mesh" not in node:
            continue
        mesh = g.json["meshes"][node["mesh"]]
        say(f"mesh {node.get('name', mesh.get('name', ni))!r}")
        if args.mesh and args.mesh.lower() not in str(node.get("name", mesh.get("name", ""))).lower():
            continue
        skin = node.get("skin")
        if skin is not None:
            s = skins[skin]
            ibm = (g.accessor(s["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1)
                   if "inverseBindMatrices" in s else np.tile(np.eye(4), (len(s["joints"]), 1, 1)))
            mats = [world_of(j) @ ibm[k] for k, j in enumerate(s["joints"])]
            joints = s["joints"]
        for prim in mesh.get("primitives", []):
            if prim.get("mode", 4) != 4:
                continue
            attr = prim["attributes"]
            pos = g.accessor(attr["POSITION"])[:, :3]
            uv = g.accessor(attr["TEXCOORD_0"])[:, :2] if "TEXCOORD_0" in attr else None
            idx = g.accessor(prim["indices"])[:, 0].astype(np.int64) if "indices" in prim else np.arange(len(pos))
            hom = np.concatenate([pos, np.ones((len(pos), 1))], axis=1)
            if skin is not None and "JOINTS_0" in attr:
                jn = g.accessor(attr["JOINTS_0"]).astype(np.int64)
                wt = g.accessor(attr["WEIGHTS_0"])
                out = np.zeros_like(hom)
                for k in range(4):
                    for jj in np.unique(jn[:, k]):
                        sel = jn[:, k] == jj
                        out[sel] += (hom[sel] @ mats[jj].T) * wt[sel, k][:, None]
                wpos = out[:, :3]
                dominant = np.array([joints[jn[v, int(np.argmax(wt[v]))]] for v in range(len(pos))])
            else:
                wpos = (hom @ world_of(ni).T)[:, :3]
                dominant = np.full(len(pos), ni)
            mat_index = prim.get("material")
            for f in range(0, len(idx) - 2, 3):
                a, b, c = idx[f], idx[f + 1], idx[f + 2]
                col = face_colour(mat_index, uv[[a, b, c]] if uv is not None else None)
                tris.append(((int(dominant[a]), int(dominant[b]), int(dominant[c])), wpos[[a, b, c]].copy(), np.clip(col, 0, 1)))
    return bones, tris, up_axis_fix(None)


# ---- FBX (binary 7.x) -------------------------------------------------------------------

class FbxNode:
    __slots__ = ("name", "props", "children")

    def __init__(self, name, props, children):
        self.name, self.props, self.children = name, props, children

    def child(self, name):
        for c in self.children:
            if c.name == name:
                return c
        return None

    def all(self, name):
        return [c for c in self.children if c.name == name]


def read_fbx(path):
    """The node tree of a binary or ASCII FBX file, and its version."""
    raw = open(path, "rb").read()
    if raw.startswith(b"Kaydara FBX Binary"):
        return read_fbx_binary(path)
    return read_fbx_ascii(raw.decode("utf-8", "replace"))


def read_fbx_ascii(text):
    """FBX ASCII (6.1 and 7.x): `Key: a, b, c {` children `}` records; a list may run over
    lines that start with a comma."""
    version = 6100
    m = re.search(r"FBXVersion:\s*(\d+)", text)
    if m:
        version = int(m.group(1))
    lines = text.split("\n")
    stack = [FbxNode("", [], [])]
    i = 0

    def values(src):
        out = []
        for tok in re.findall(r'"[^"]*"|[^,\s][^,]*', src):
            tok = tok.strip()
            if not tok:
                continue
            if tok.startswith('"'):
                out.append(tok[1:-1])
            elif tok.startswith("*"):
                continue   # 7.x ASCII array length `*N`, followed by `{ a: ... }`
            else:
                try:
                    out.append(int(tok))
                except ValueError:
                    try:
                        out.append(float(tok))
                    except ValueError:
                        out.append(tok)
        return out

    while i < len(lines):
        line = lines[i].strip()
        i += 1
        if not line or line.startswith(";"):
            continue
        if line == "}":
            stack.pop()
            continue
        if ":" not in line:
            continue
        key, rest = line.split(":", 1)
        key = key.strip()
        opens = rest.rstrip().endswith("{")
        if opens:
            rest = rest.rstrip()[:-1]
        body = rest.strip()
        # Continuation lines: the next line starts with a comma, or this one ends with one.
        while i < len(lines) and not opens:
            nxt = lines[i].strip()
            if nxt.startswith(",") or (body.endswith(",") and nxt and not re.match(r"^[A-Za-z_]\w*\s*:", nxt) and nxt != "}"):
                if nxt.rstrip().endswith("{"):
                    opens = True
                    nxt = nxt.rstrip()[:-1]
                body += nxt
                i += 1
            else:
                break
        if key == "a" and stack[-1].name in ("Vertices", "PolygonVertexIndex", "UV", "UVIndex", "Materials", "Indexes", "Weights", "Transform", "TransformLink", "Normals"):
            # 7.x ASCII: `Vertices: *N { a: ... }` puts the list under `a`.
            stack[-1].props = [np.array(values(body), dtype=np.float64)]
            continue
        node = FbxNode(key, values(body), [])
        if key in ("Vertices", "PolygonVertexIndex", "UV", "UVIndex", "Materials", "Indexes", "Weights", "Transform", "TransformLink", "Normals") and node.props and not isinstance(node.props[0], str):
            node.props = [np.array(node.props, dtype=np.float64)]
        stack[-1].children.append(node)
        if opens:
            stack.append(node)
    return stack[0], version


def read_fbx_binary(path):
    raw = open(path, "rb").read()
    version = struct.unpack("<I", raw[23:27])[0]
    wide = version >= 7500
    at = 27

    def read_props(count, end):
        nonlocal at
        props = []
        for _ in range(count):
            t = chr(raw[at])
            at += 1
            if t in "YCIFDL":
                fmt, n = {"Y": ("<h", 2), "C": ("<?", 1), "I": ("<i", 4), "F": ("<f", 4), "D": ("<d", 8), "L": ("<q", 8)}[t]
                props.append(struct.unpack(fmt, raw[at:at + n])[0])
                at += n
            elif t in "fdlib":
                n, enc, clen = struct.unpack("<III", raw[at:at + 12])
                at += 12
                data = raw[at:at + clen]
                at += clen
                if enc == 1:
                    data = zlib.decompress(data)
                dt = {"f": "<f4", "d": "<f8", "l": "<i8", "i": "<i4", "b": "<?"}[t]
                props.append(np.frombuffer(data, dtype=dt, count=n).copy())
            elif t in "SR":
                n = struct.unpack("<I", raw[at:at + 4])[0]
                at += 4
                data = raw[at:at + n]
                at += n
                props.append(data.decode("utf-8", "replace") if t == "S" else data)
            else:
                raise ValueError(f"fbx property type {t!r} at {at}")
        return props

    def read_node():
        nonlocal at
        if wide:
            end, nprops, plen = struct.unpack("<QQQ", raw[at:at + 24])
            at += 24
        else:
            end, nprops, plen = struct.unpack("<III", raw[at:at + 12])
            at += 12
        nlen = raw[at]
        at += 1
        if end == 0:
            return None
        name = raw[at:at + nlen].decode("utf-8", "replace")
        at += nlen
        props = read_props(nprops, at + plen)
        children = []
        while at < end:
            c = read_node()
            if c is None:
                break
            children.append(c)
        at = end
        return FbxNode(name, props, children)

    top = []
    while at < len(raw):
        n = read_node()
        if n is None:
            break
        top.append(n)
    return FbxNode("", [], top), version


def fbx_props70(node):
    """The `Properties70` (or 6.1's `Properties60`) of an object as {name: values}."""
    out = {}
    p70 = node.child("Properties70")
    if p70:
        for p in p70.all("P"):
            out[p.props[0]] = p.props[4:]
    p60 = node.child("Properties60")
    if p60:
        for p in p60.all("Property"):
            out[p.props[0]] = p.props[3:]
    return out


def euler_matrix(deg, order=0):
    rx, ry, rz = [math.radians(float(d)) for d in deg]
    cx, sx, cy, sy, cz, sz = math.cos(rx), math.sin(rx), math.cos(ry), math.sin(ry), math.cos(rz), math.sin(rz)
    X = np.array([[1, 0, 0], [0, cx, -sx], [0, sx, cx]])
    Y = np.array([[cy, 0, sy], [0, 1, 0], [-sy, 0, cy]])
    Z = np.array([[cz, -sz, 0], [sz, cz, 0], [0, 0, 1]])
    # FBX eEulerXYZ applies X first, then Y, then Z: M = Z·Y·X. The other orders likewise.
    seq = {0: (Z, Y, X), 1: (Y, Z, X), 2: (Z, X, Y), 3: (X, Z, Y), 4: (Y, X, Z), 5: (X, Y, Z)}.get(int(order), (Z, Y, X))
    return seq[0] @ seq[1] @ seq[2]


def fbx_local(props):
    def vec(name, default):
        v = props.get(name)
        return np.array([float(x) for x in v[:3]], dtype=np.float64) if v is not None and len(v) >= 3 else np.array(default, dtype=np.float64)

    def rot(name):
        r = props.get(name)
        if r is None or len(r) < 3:
            return np.eye(3)
        return euler_matrix(r[:3], props.get("RotationOrder", [0])[0] if props.get("RotationOrder") else 0)

    def trans(v):
        m = np.eye(4)
        m[:3, 3] = v
        return m

    def rot4(r):
        m = np.eye(4)
        m[:3, :3] = r
        return m

    t = vec("Lcl Translation", [0, 0, 0])
    s = vec("Lcl Scaling", [1, 1, 1])
    roff, rp = vec("RotationOffset", [0, 0, 0]), vec("RotationPivot", [0, 0, 0])
    soff, sp = vec("ScalingOffset", [0, 0, 0]), vec("ScalingPivot", [0, 0, 0])
    rpre, r, rpost = rot("PreRotation"), rot("Lcl Rotation"), rot("PostRotation")
    S = np.diag([s[0], s[1], s[2], 1.0])
    return (trans(t) @ trans(roff) @ trans(rp) @ rot4(rpre) @ rot4(r) @ rot4(rpost.T) @ trans(-rp)
            @ trans(soff) @ trans(sp) @ S @ trans(-sp))


def fbx_geometric(props):
    m = fbx_local({"Lcl Translation": props.get("GeometricTranslation", [0, 0, 0]),
                   "Lcl Rotation": props.get("GeometricRotation", [0, 0, 0]),
                   "Lcl Scaling": props.get("GeometricScaling", [1, 1, 1])})
    return m


def up_axis_fix(up_axis):
    """A rotation taking a Z-up file to Y-up; identity for Y-up (glTF always)."""
    if up_axis == 2:
        return np.array([[1, 0, 0], [0, 0, 1], [0, -1, 0]], dtype=np.float64)
    if up_axis == 0:
        return np.array([[0, 1, 0], [-1, 0, 0], [0, 0, 1]], dtype=np.float64)
    return np.eye(3)


def load_fbx(path, args, say):
    root, version = read_fbx(path)
    old = version < 7000
    say(f"fbx {version}")
    settings = fbx_props70(root.child("GlobalSettings")) if root.child("GlobalSettings") else {}
    up = int(settings.get("UpAxis", [1])[0]) if "UpAxis" in settings else 1
    objects = root.child("Objects")
    conns = root.child("Connections")
    by_id = {}
    for o in objects.children:
        if o.props and (isinstance(o.props[0], int) or (old and isinstance(o.props[0], str))):
            by_id[o.props[0]] = o
    children_oo = {}    # parent id -> [child ids] (OO)
    parents_oo = {}     # child id -> [parent ids] (OO), in file order
    prop_links = {}     # (parent id, property) -> [child ids] (OP)
    for c in conns.all("C") + conns.all("Connect"):
        kind, child, parent = c.props[0], c.props[1], c.props[2]
        if kind == "OO":
            children_oo.setdefault(parent, []).append(child)
            parents_oo.setdefault(child, []).append(parent)
        elif kind == "OP":
            prop_links.setdefault((parent, c.props[3]), []).append(child)

    def obj_name(o):
        n = o.props[0 if old else 1] if len(o.props) > (0 if old else 1) else ""
        n = str(n)
        return n.split("\x00\x01")[0] if "\x00\x01" in n else n.split("::", 1)[-1]

    def obj_sub(o):
        k = 1 if old else 2
        return o.props[k] if len(o.props) > k else ""

    models = {i: o for i, o in by_id.items() if o.name == "Model"}
    local = {i: fbx_local(fbx_props70(o)) for i, o in models.items()}
    # A model's parent is its first OO parent that is itself a model (a bone is also the
    # child of its skin cluster, which is not a parent).
    model_parent = {i: next((p for p in parents_oo.get(i, []) if p in models), None) for i in models}
    world = {}

    def world_of(i):
        if i not in world:
            p = model_parent[i]
            world[i] = local[i] if p is None else world_of(p) @ local[i]
        return world[i]

    fix = np.eye(4)
    fix[:3, :3] = up_axis_fix(up)
    for i in models:
        world[i] = fix @ world_of(i)

    # Bones: every model a cluster links, or of class LimbNode; the bind head from the
    # cluster's TransformLink where there is one.
    bones = {}
    cluster_of_model = {}
    for i, o in by_id.items():
        if o.name == "Deformer" and obj_sub(o) == "Cluster":
            for m in children_oo.get(i, []):
                if m in models:
                    cluster_of_model[m] = o
    for i, o in models.items():
        if i in cluster_of_model or obj_sub(o) in ("LimbNode", "Limb", "Root", "Null"):
            head = world[i][:3, 3].copy()
            cl = cluster_of_model.get(i)
            if cl is not None and cl.child("TransformLink") is not None:
                head = (fix @ np.asarray(cl.child("TransformLink").props[0], dtype=np.float64).reshape(4, 4).T)[:3, 3]
            bones[i] = dict(name=obj_name(o), parent=model_parent[i], head=head)
    for i in list(bones):
        p = bones[i]["parent"]
        while p is not None and p not in bones:
            p = model_parent.get(p)
        bones[i]["parent"] = p

    palette = Palette()
    overrides = texture_overrides(args.texture, palette)
    fbx_dir = os.path.dirname(os.path.abspath(path))
    for i, o in by_id.items():
        if o.name == "Material":
            links = [obj_name(by_id[t]) for t in prop_links.get((i, "DiffuseColor"), []) if t in by_id]
            say(f"material {obj_name(o)!r}: textures {links}")

    def texture_image(mat_id, owner=None):
        linked = prop_links.get((mat_id, "DiffuseColor"), []) + prop_links.get((mat_id, "Maya|baseColor"), [])
        if old and owner is not None:
            linked = [t for t in children_oo.get(owner, []) if t in by_id and by_id[t].name == "Texture"]
            if not linked:
                say(f"no texture linked to {obj_name(models[owner])!r}")
        for tex_id in linked:
            tex = by_id.get(tex_id)
            if tex is None or tex.name != "Texture":
                continue

            def load(tex=tex, tex_id=tex_id):
                for vid in children_oo.get(tex_id, []):
                    v = by_id.get(vid)
                    if v is not None and v.name == "Video" and v.child("Content") is not None and len(v.child("Content").props[0]) > 0:
                        return Palette.decode(v.child("Content").props[0])
                names = []
                for key in ("RelativeFilename", "FileName"):
                    c = tex.child(key)
                    if c is not None and c.props:
                        names.append(c.props[0].replace("\\", "/"))
                for n in names:
                    cand = os.path.join(fbx_dir, n)
                    if os.path.exists(cand):
                        return Palette.decode(open(cand, "rb").read())
                    found = find_file(os.path.basename(n), fbx_dir)
                    if found:
                        return Palette.decode(open(found, "rb").read())
                raise FileNotFoundError(f"no file among {names}")
            return palette.image(("fbx", tex_id), load)
        return None

    def material_base(mat_id):
        m = by_id.get(mat_id)
        if m is None:
            return np.array([0.7, 0.7, 0.7])
        p = fbx_props70(m)
        c = p.get("DiffuseColor") or p.get("Maya|baseColor")
        return np.array([float(x) for x in c[:3]]) if c is not None and len(c) >= 3 else np.array([0.8, 0.8, 0.8])

    tris = []
    for gid, g in by_id.items():
        if old:
            if g.name != "Model" or obj_sub(g) != "Mesh" or g.child("Vertices") is None:
                continue
            owner = gid
        else:
            if g.name != "Geometry" or obj_sub(g) != "Mesh":
                continue
            owners = [m for m in models if gid in children_oo.get(m, [])]
            if not owners:
                continue
            owner = owners[0]
        say(f"mesh {obj_name(models[owner])!r}: {len(g.child('PolygonVertexIndex').props[0])} corners")
        if args.mesh and args.mesh.lower() not in obj_name(models[owner]).lower():
            continue
        verts = np.asarray(g.child("Vertices").props[0], dtype=np.float64).reshape(-1, 3)
        pvi = np.asarray(g.child("PolygonVertexIndex").props[0], dtype=np.int64)
        # Skin: dominant bone per vertex, and the mesh's own bind transform from a cluster,
        # which places the vertices where the bones' TransformLinks are (a 6.1 file keeps
        # Z-up vertex data under an identity model and the turn in the clusters).
        dominant = np.full(len(verts), owner, dtype=object)
        best = np.zeros(len(verts))
        bind = None
        for sid in children_oo.get(gid, []):
            sk = by_id.get(sid)
            if sk is None or sk.name != "Deformer" or obj_sub(sk) != "Skin":
                continue
            for cid in children_oo.get(sid, []):
                c = by_id.get(cid)
                if c is None or c.name != "Deformer" or obj_sub(c) != "Cluster":
                    continue
                bone = next((m for m in children_oo.get(cid, []) if m in models), None)
                # (an ASCII 6.1 cluster with no vertices writes `Indexes` with no values)
                if bone is None or c.child("Indexes") is None or not c.child("Indexes").props:
                    continue
                if bind is None and c.child("Transform") is not None and len(c.child("Transform").props[0]) == 16:
                    bind = np.asarray(c.child("Transform").props[0], dtype=np.float64).reshape(4, 4).T
                ix = np.asarray(c.child("Indexes").props[0], dtype=np.int64)
                wt = np.asarray(c.child("Weights").props[0], dtype=np.float64)
                sel = wt > best[ix]
                best[ix[sel]] = wt[sel]
                dominant[ix[sel]] = bone
        # Exporters disagree on what `Transform` holds, so the mesh placement is whichever
        # candidate puts each bone's vertices nearest that bone's head.
        hom = np.concatenate([verts, np.ones((len(verts), 1))], axis=1)
        model_world = world[owner] @ fbx_geometric(fbx_props70(models[owner]))
        candidates = [model_world]
        for turn in (2, 0):   # Z-up or X-up vertex data under a Y-up file
            m = np.eye(4)
            m[:3, :3] = up_axis_fix(turn)
            candidates.append(m @ model_world)
            candidates.append(m.T @ model_world)
        if bind is not None:
            candidates += [fix @ bind, fix @ np.linalg.inv(bind)]
        best_cost, wpos = None, None
        for gm in candidates:
            pos = (hom @ gm.T)[:, :3]
            costs = []
            for b in set(dominant.tolist()):
                if b in bones and b != owner:
                    sel = dominant == b
                    costs.append(np.linalg.norm(pos[sel].mean(axis=0) - bones[b]["head"]))
            cost = float(np.median(costs)) if costs else 0.0
            if best_cost is None or cost < best_cost:
                best_cost, wpos = cost, pos
        say(f"mesh placed with a median bone-to-piece distance of {best_cost:.3f} units")
        # UVs per polygon corner.
        uv_layer = g.child("LayerElementUV")
        corner_uv = None
        if uv_layer is not None and uv_layer.child("UV") is not None:
            uvs = np.asarray(uv_layer.child("UV").props[0], dtype=np.float64).reshape(-1, 2)
            mapping = uv_layer.child("MappingInformationType").props[0]
            ref = uv_layer.child("ReferenceInformationType").props[0]
            if mapping == "ByPolygonVertex":
                if ref == "IndexToDirect" and uv_layer.child("UVIndex") is not None:
                    corner_uv = uvs[np.asarray(uv_layer.child("UVIndex").props[0], dtype=np.int64)]
                else:
                    corner_uv = uvs
            elif mapping == "ByVertice" or mapping == "ByVertex":
                corner_uv = uvs[np.where(pvi < 0, -pvi - 1, pvi)]
        mat_layer = g.child("LayerElementMaterial") or (g.child("Material") if old else None)
        poly_mat = None
        if mat_layer is not None and mat_layer.child("Materials") is not None:
            poly_mat = np.asarray(mat_layer.child("Materials").props[0], dtype=np.int64)
            if mat_layer.child("MappingInformationType").props[0] == "AllSame":
                poly_mat = None if len(poly_mat) == 0 else np.array([poly_mat[0]])
        mat_ids = [m for m in children_oo.get(owner, []) if by_id.get(m) is not None and by_id[m].name == "Material"]
        if owner not in bones:
            bones[owner] = dict(name=obj_name(models[owner]), parent=model_parent[owner], head=world[owner][:3, 3].copy(), mesh_only=True)
            p = bones[owner]["parent"]
            while p is not None and p not in bones:
                p = model_parent.get(p)
            bones[owner]["parent"] = p
        # Polygons, fanned into triangles.
        poly = []
        poly_index = 0
        corner = 0
        for k, v in enumerate(pvi):
            poly.append((int(-v - 1) if v < 0 else int(v), k))
            if v < 0:
                mat_id = None
                if poly_mat is not None and mat_ids:
                    mi = int(poly_mat[poly_index]) if len(poly_mat) > 1 else int(poly_mat[0])
                    mat_id = mat_ids[mi] if mi < len(mat_ids) else mat_ids[0]
                elif mat_ids:
                    mat_id = mat_ids[0]
                base = material_base(mat_id)
                im = overrides(obj_name(by_id[mat_id]) if mat_id in by_id else "")
                if im is None and mat_id is not None:
                    im = texture_image(mat_id, owner)
                for t in range(1, len(poly) - 1):
                    (a, ca), (b, cb), (cc, ccc) = poly[0], poly[t], poly[t + 1]
                    uvs = corner_uv[[ca, cb, ccc]] if corner_uv is not None else None
                    col = Palette.sample(im, uvs, base, flip_v=True)
                    tris.append(((dominant[a], dominant[b], dominant[cc]), wpos[[a, b, cc]].copy(), np.clip(col, 0, 1)))
                poly = []
                poly_index += 1
    say(f"{len(bones)} bones, {len(tris)} faces, up axis {'XYZ'[up]}")
    return bones, tris, None


# ---- roles ----------------------------------------------------------------------------

def side_of(name):
    n = name.lower()
    for pat, side in [(r"(^|[^a-z])(left|l)([^a-z]|$)", "l"), (r"(^|[^a-z])(right|r)([^a-z]|$)", "r"),
                      (r"left", "l"), (r"right", "r")]:
        if re.search(pat, n):
            return side
    if re.search(r"[a-z](l)$", n):
        return "l"
    if re.search(r"[a-z](r)$", n):
        return "r"
    return None


def strip(name):
    n = name.lower()
    for sep in (":", "|"):
        if sep in n:
            n = n.rsplit(sep, 1)[1]
    return n


# (pattern, role without side, needs side) in the order tried; the first match wins.
NAME_RULES = [
    (r"toe", "foot", True),
    (r"foot|ankle|heel", "foot", True),
    (r"upleg|upperleg|upper_leg|leg_upper|thigh|femur|legupper|leg[ _.]?up|up[ _.]?leg", "thigh", True),
    (r"lowerleg|lower_leg|leg_lower|calf|calve|shin|tibia|knee|leglower|leg[ _.]?low|low[ _.]?leg", "shin", True),
    (r"(^|[^a-z])leg([^a-z]|$)", "shin", True),
    (r"hand|finger|thumb|index|middle|ring|pinky|wrist|fist|palm", "forearm", True),
    (r"forearm|lowerarm|lower_arm|arm_lower|elbow|radius|ulna|armlower|arm[ _.]?low|low[ _.]?arm", "forearm", True),
    (r"upperarm|upper_arm|arm_upper|humerus|bicep|armupper|arm[ _.]?up|up[ _.]?arm", "upper_arm", True),
    (r"(^|[^a-z])arm([^a-z]|$)", "upper_arm", True),
    (r"shoulder|clavicle|collar|scapula", "chest", False),
    (r"neck", "chest", False),
    (r"head|skull|jaw|eye|hair|face|mouth|teeth|tongue|ear|nose", "head", False),
    (r"hips|pelvis|(^|[^a-z])hip([^a-z]|$)", "pelvis", False),
    (r"upperchest|upper_chest|chest|thorax|ribs|upperback|backupper|torso_top|spine2|spine02|spine_02|spine3|spine03", "chest", False),
    (r"spine|abdomen|belly|lowerback|backlower|torso|waist|stomach|spine1|spine01|spine_01", "abdomen", False),
]


# 3ds Max Biped names (Half-Life's rigs): `Leg` is the thigh and `Leg1` the calf, `Arm` the
# clavicle, `Arm1` the upper arm and `Arm2` the forearm.
BIPED_RULES = [
    (r"(^|[^a-z])leg1($|[^a-z0-9])", "shin", True), (r"(^|[^a-z])leg($|[^a-z0-9])", "thigh", True),
    (r"(^|[^a-z])arm2($|[^a-z0-9])", "forearm", True), (r"(^|[^a-z])arm1($|[^a-z0-9])", "upper_arm", True),
    (r"(^|[^a-z])arm($|[^a-z0-9])", "chest", False),
]


def role_of_name(name):
    n = strip(name)
    side = side_of(name)
    if "bip" in n:
        m = re.sub(r"(^|[^a-z])(l|r)([^a-z]|$)", r"\1\3", n)
        for pat, role, needs_side in BIPED_RULES:
            if re.search(pat, m):
                if needs_side and side is None:
                    continue
                return f"{role}_{side}" if needs_side else role
    n = re.sub(r"left|right", "", n)   # so `leftarm` reads as `arm`
    for pat, role, needs_side in NAME_RULES:
        if re.search(pat, n):
            if needs_side:
                if side is None:
                    continue
                return f"{role}_{side}"
            return role
    return None


# ---- geometry helpers -------------------------------------------------------------------

def normalize(v):
    n = np.linalg.norm(v)
    return v / n if n > 1e-9 else v


def frame(direction, up):
    """An orthonormal frame with `direction` as its first axis and `up` nearest its second."""
    d = normalize(np.asarray(direction, dtype=np.float64))
    u = np.asarray(up, dtype=np.float64)
    u = normalize(u - d * np.dot(u, d))
    if np.linalg.norm(u) < 1e-6:
        u = normalize(np.cross(d, [1.0, 0.0, 0.0]))
        if np.linalg.norm(u) < 1e-6:
            u = normalize(np.cross(d, [0.0, 0.0, 1.0]))
    return np.stack([d, u, np.cross(d, u)], axis=1)


def align(d_from, up_from, d_to, up_to):
    """The rotation taking the frame (`d_from`, `up_from`) to (`d_to`, `up_to`)."""
    return frame(d_to, up_to) @ frame(d_from, up_from).T


def depth_of(i, bones):
    d = 0
    while bones[i]["parent"] is not None:
        i, d = bones[i]["parent"], d + 1
    return d


# ---- GoldSrc MDL (Half-Life, Counter-Strike; "IDST" version 10) --------------------------

def load_mdl(path, args, say):
    """Bones and faces from a GoldSrc studio model: the bones' default values are the
    reference pose, every vertex belongs to one bone (its coordinates in that bone's frame),
    the textures are 8-bit with a palette and live in the file (or in NAMET.mdl beside it).
    Z-up, X forward, inches; `--mesh` picks a body part's model by name (the first of each
    body part otherwise), `--skin N` a skin family."""
    raw = open(path, "rb").read()
    if raw[:4] != b"IDST":
        sys.exit(f"{path}: not a GoldSrc studio model ({raw[:4]!r})")
    version = struct.unpack_from("<i", raw, 4)[0]
    say(f"mdl {version}: {raw[8:72].split(b'\\0')[0].decode('latin-1')}")
    h = struct.unpack_from("<" + "i" * 24, raw, 140)
    (numbones, boneindex, _, _, _, _, numseq, seqindex, _, _, numtextures, textureindex, _,
     numskinref, numskinfamilies, skinindex, numbodyparts, bodypartindex) = h[:18]
    # The textures of a model shipped as NAME.mdl + NAMET.mdl.
    traw = raw
    if numtextures == 0:
        t_path = os.path.splitext(path)[0] + "t.mdl"
        for cand in (t_path, os.path.splitext(path)[0] + "T.mdl"):
            if os.path.exists(cand):
                traw = open(cand, "rb").read()
                numtextures, textureindex = struct.unpack_from("<ii", traw, 180)
                numskinref, numskinfamilies, skinindex = struct.unpack_from("<iii", traw, 192)
                say(f"textures from {os.path.basename(cand)}")
                break

    def rot_xyz(r):
        cx, sx = math.cos(r[0]), math.sin(r[0])
        cy, sy = math.cos(r[1]), math.sin(r[1])
        cz, sz = math.cos(r[2]), math.sin(r[2])
        rx = np.array([[1, 0, 0], [0, cx, -sx], [0, sx, cx]])
        ry = np.array([[cy, 0, sy], [0, 1, 0], [-sy, 0, cy]])
        rz = np.array([[cz, -sz, 0], [sz, cz, 0], [0, 0, 1]])
        return rz @ ry @ rx

    bones = {}
    world = []
    for i in range(numbones):
        at = boneindex + i * 112
        name = raw[at:at + 32].split(b"\0")[0].decode("latin-1")
        parent = struct.unpack_from("<i", raw, at + 32)[0]
        value = struct.unpack_from("<6f", raw, at + 64)
        local = np.eye(4)
        local[:3, :3] = rot_xyz(value[3:6])
        local[:3, 3] = value[0:3]
        world.append(local if parent < 0 else world[parent] @ local)
        bones[i] = dict(name=name, parent=parent if parent >= 0 else None, head=None)
    fix = np.eye(4)
    fix[:3, :3] = up_axis_fix(2)
    world = [fix @ w for w in world]
    for i in bones:
        bones[i]["head"] = world[i][:3, 3].copy()

    palette = Palette()
    overrides = texture_overrides(args.texture, palette)
    textures = []
    for i in range(numtextures):
        at = textureindex + i * 80
        name = traw[at:at + 64].split(b"\0")[0].decode("latin-1")
        flags, w, hgt, index = struct.unpack_from("<iiii", traw, at + 64)
        textures.append((name, flags, w, hgt, index))

    def texture_image(ti):
        name, flags, w, hgt, index = textures[ti]
        im = overrides(name)
        if im is not None:
            return im

        def decode():
            idx = np.frombuffer(traw, dtype=np.uint8, count=w * hgt, offset=index)
            pal = np.frombuffer(traw, dtype=np.uint8, count=768, offset=index + w * hgt).reshape(256, 3)
            return pal[idx].reshape(hgt, w, 3).astype(np.float64) / 255.0
        return palette.image(("mdl", ti), decode)

    skin = getattr(args, "skin", 0) or 0
    skinrefs = struct.unpack_from("<" + "h" * numskinref, traw, skinindex + skin * numskinref * 2) if numskinref else ()

    tris = []
    for bp in range(numbodyparts):
        at = bodypartindex + bp * 76
        bp_name = raw[at:at + 64].split(b"\0")[0].decode("latin-1")
        nummodels, base, modelindex = struct.unpack_from("<iii", raw, at + 64)
        chosen = 0
        names = []
        for m in range(nummodels):
            mat = modelindex + m * 112
            names.append(raw[mat:mat + 64].split(b"\0")[0].decode("latin-1"))
        if args.mesh:
            hits = [m for m, n in enumerate(names) if args.mesh.lower() in n.lower() or args.mesh.lower() in bp_name.lower()]
            if not hits:
                say(f"body part {bp_name!r}: {names}, none matches --mesh, skipped")
                continue
            chosen = hits[0]
        say(f"body part {bp_name!r}: {names} -> {names[chosen]!r}")
        mat = modelindex + chosen * 112
        nummesh, meshindex, numverts, vertinfoindex, vertindex = struct.unpack_from("<iiiii", raw, mat + 72)
        vbone = np.frombuffer(raw, dtype=np.uint8, count=numverts, offset=vertinfoindex).astype(np.int64)
        vpos = np.frombuffer(raw, dtype="<f4", count=numverts * 3, offset=vertindex).reshape(-1, 3).astype(np.float64)
        wpos = np.zeros_like(vpos)
        for b in np.unique(vbone):
            sel = vbone == b
            hom = np.concatenate([vpos[sel], np.ones((sel.sum(), 1))], axis=1)
            wpos[sel] = (hom @ world[b].T)[:, :3]
        for mi in range(nummesh):
            numtris, triindex, skinref, _, _ = struct.unpack_from("<iiiii", raw, meshindex + mi * 20)
            ti = skinrefs[skinref] if skinref < len(skinrefs) else skinref
            im = texture_image(ti) if ti < len(textures) else None
            _, tflags, tw, th, _ = textures[ti] if ti < len(textures) else ("", 0, 1, 1, 0)
            at = triindex
            while True:
                count = struct.unpack_from("<h", raw, at)[0]
                at += 2
                if count == 0:
                    break
                fan = count < 0
                count = abs(count)
                verts = [struct.unpack_from("<hhhh", raw, at + k * 8) for k in range(count)]
                at += count * 8
                for k in range(count - 2):
                    if fan:
                        a, b, c = verts[0], verts[k + 1], verts[k + 2]
                    else:
                        a, b, c = (verts[k], verts[k + 1], verts[k + 2]) if k % 2 == 0 else (verts[k + 1], verts[k], verts[k + 2])
                    # GoldSrc keeps Quake's clockwise winding; reversed, as the Quake
                    # loader does, so the faces show their outsides (the Half-Life and
                    # Counter-Strike cuts' "inside-out" skins were this).
                    a, b, c = c, b, a
                    ids = [v[0] for v in (a, b, c)]
                    uvs = np.array([[v[2] / tw, v[3] / th] for v in (a, b, c)], dtype=np.float64)
                    col = Palette.sample(im, uvs, np.array([0.7, 0.7, 0.7]), flip_v=False) if im is not None else np.array([0.7, 0.7, 0.7])
                    tris.append(((int(vbone[ids[0]]), int(vbone[ids[1]]), int(vbone[ids[2]])), wpos[ids].copy(), np.clip(col, 0, 1)))
    say(f"{len(bones)} bones, {len(tris)} faces, {numseq} sequences")
    # Which way it faces: from the ankles to the toes, where the rig names them.
    facing = None
    feet = [i for i, b in bones.items() if re.search(r"foot", b["name"].lower())]
    toes = [i for i, b in bones.items() if re.search(r"toe", b["name"].lower())]
    if feet and toes:
        d = np.mean([bones[t]["head"] for t in toes], axis=0) - np.mean([bones[f]["head"] for f in feet], axis=0)
        d[1] = 0.0
        if np.linalg.norm(d) > 1e-6:
            facing = ("+x", "-x")[int(d[0] < 0)] if abs(d[0]) > abs(d[2]) else ("+z", "-z")[int(d[2] < 0)]
    return bones, tris, facing


def load_idpo(path, args, say):
    """A Quake model (IDPO): no bones, so the rest frame's vertices are sorted into the
    fourteen parts by region (`train/idpo.py`) and each part gets a virtual bone named for
    its role, with its head at the joint; a face goes to the part whose motion over the
    frames explains it (`idpo.Regions.face_part`). The skin
    is coloured through the game's palette (`--palette`), or a PNG given with `--texture`."""
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    import idpo
    mdl = idpo.Mdl(path)
    say(f"idpo: {mdl.numverts} vertices, {mdl.numtris} faces, {mdl.numframes} frames, {mdl.numskins} skin(s) {mdl.skinwidth}x{mdl.skinheight}")
    rest_index = getattr(args, "rest_frame", 0) or 0
    rest = idpo.to_y_up(mdl.frames[rest_index][1])
    bands = {}
    for item in getattr(args, "band", None) or []:
        k, v = item.split("=", 1)
        bands[k] = float(v)
    regions = idpo.regions(rest, bands, [idpo.to_y_up(v) for _, v in mdl.frames], mdl.tris)
    part, heads = regions.part, regions.heads
    bones = {k: dict(name=name, parent=(idpo.PARTS.index(idpo.PARENT[name]) if idpo.PARENT[name] else None), head=heads[name].copy())
             for k, name in enumerate(idpo.PARTS)}
    counts = np.bincount(part, minlength=len(idpo.PARTS))
    say("regions (rest frame %r): %s" % (mdl.frames[rest_index][0], ", ".join(f"{n} {c}" for n, c in zip(idpo.PARTS, counts))))
    palette = Palette()
    overrides = texture_overrides(args.texture, palette)
    im = overrides("skin")
    if im is None and getattr(args, "palette", ""):
        pal = idpo.palette_from(args.palette)
        skin = mdl.skins[getattr(args, "skin", 0) or 0]
        im = pal[skin]
    if im is None:
        say("no --palette and no --texture: the faces are grey")
    tris = []
    for t in range(mdl.numtris):
        # Quake winds its triangles clockwise seen from outside (the engine culls front
        # faces); the lab and the page take counter-clockwise as outward, so the corners
        # are reversed, or every face shows its back (the Quake zombie's "inside-out" skin).
        ids = mdl.tris[t][::-1]
        uvs = np.array([mdl.uv(t, c) for c in (2, 1, 0)], dtype=np.float64)
        col = Palette.sample(im, uvs, np.array([0.7, 0.7, 0.7]), flip_v=False) if im is not None else np.array([0.7, 0.7, 0.7])
        # Every corner carries the face's part, the one whose motion explains the face.
        k = int(regions.face_part[t]) if regions.face_part is not None else int(part[ids[0]])
        tris.append(((k, k, k), rest[ids].copy(), np.clip(col, 0, 1)))
    say("faces by motion: %s" % ", ".join(f"{n} {c}" for n, c in zip(idpo.PARTS, np.bincount(regions.face_part, minlength=len(idpo.PARTS)))) if regions.face_part is not None else "faces by their first corner")
    return bones, tris, "+x"


# ---- the cut ----------------------------------------------------------------------------

def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("model")
    ap.add_argument("--out", required=True, help="the GMBD file to write, under bodies/")
    ap.add_argument("--name", default="", help="the body's name (default: the file's stem)")
    ap.add_argument("--height", type=float, default=1.8, help="standing height to scale to, metres")
    ap.add_argument("--mass", type=float, default=0.0, help="kg (default 80 × (height/1.8)³)")
    ap.add_argument("--map", action="append", default=[], help="role=bone for a bone the names do not place, e.g. chest=Spine2; may repeat")
    ap.add_argument("--drop", action="append", default=[], help="leave out bones whose name contains this (IK targets, a held prop); their faces go with the nearest placed bone, faces mostly theirs are cut away; may repeat")
    ap.add_argument("--forward", default=None, help="which way the model faces at rest: +z (glTF's usual, the default), -z, +x, -x; a GoldSrc model's is read from its feet unless given")
    ap.add_argument("--texture", action="append", default=[], help="a texture to sample from, over the file's own: FILE for every face (a pack's skins), or MATERIAL=FILE for the faces of a material whose name contains MATERIAL; may repeat")
    ap.add_argument("--mesh", default="", help="only meshes whose node name contains this (a file holding several figures; a GoldSrc body part's model)")
    ap.add_argument("--skin", type=int, default=0, help="GoldSrc: the skin family to colour from; Quake: the skin")
    ap.add_argument("--palette", default="", help="Quake: the game's palette (gfx/palette.lmp) to colour the skin with")
    ap.add_argument("--band", action="append", default=[], help="Quake: a region band as a share of the height (neck, shoulder, chest, waist, hip, knee, ankle, arm_reach), e.g. knee=0.28; may repeat")
    ap.add_argument("--rest-frame", type=int, default=0, help="Quake: the frame the body is cut in (the stand)")
    ap.add_argument("--radius-percentile", type=float, default=85.0, help="the capsule radius is this percentile of the piece's distance from its axis")
    ap.add_argument("--preview", default="", help="also draw the cut body, front and side, to this PNG")
    ap.add_argument("--quiet", action="store_true")
    args = ap.parse_args()
    say = (lambda *a: None) if args.quiet else (lambda *a: print(*a, file=sys.stderr))

    ext = os.path.splitext(args.model)[1].lower()
    if args.forward is None:
        args.forward = "auto" if ext == ".mdl" else "+z"
    if ext == ".fbx":
        bones, tris, _ = load_fbx(args.model, args, say)
    elif ext == ".mdl" and open(args.model, "rb").read(4) == b"IDPO":
        bones, tris, facing = load_idpo(args.model, args, say)
        if args.forward == "auto":
            args.forward = facing
    elif ext == ".mdl":
        bones, tris, facing = load_mdl(args.model, args, say)
        if args.forward == "auto":
            args.forward = facing or "+x"
            say(f"faces {args.forward} (the toes' way from the ankles)")
    else:
        bones, tris, _ = load_gltf(args.model, args, say)
    if not tris:
        sys.exit("no triangles found")
    forward = np.array({"+z": [0, 0, 1], "-z": [0, 0, -1], "+x": [1, 0, 0], "-x": [-1, 0, 0]}[args.forward], dtype=np.float64)
    # Everything turns to face +Z first, so the model's sides are ±X from here on.
    if args.forward != "+z":
        turn = align(forward, [0, 1, 0], [0, 0, 1], [0, 1, 0])
        for b in bones.values():
            b["head"] = turn @ b["head"]
        tris = [(c, q @ turn.T, col) for c, q, col in tris]
        forward = np.array([0.0, 0.0, 1.0])
    # Bones to leave out (IK targets, a prop, the guts): their faces go with the nearest
    # placed bone instead.
    dropped = {i for i, b in bones.items() if any(d.lower() in b["name"].lower() for d in args.drop)}
    for i in dropped:
        say(f"  {bones[i]['name']}: dropped")

    overrides = {}
    for m in args.map:
        role, bone = m.split("=", 1)
        if role not in ROLES:
            sys.exit(f"--map: {role} is not a role ({', '.join(ROLES)})")
        overrides[bone] = role
    role_of_bone = {}
    for i, b in bones.items():
        if i in dropped:
            continue
        if b["name"] in overrides:
            role_of_bone[i] = overrides[b["name"]]
        elif not b.get("mesh_only"):
            r = role_of_name(b["name"])
            if r is not None:
                role_of_bone[i] = r
    # The spine chain between the hips and the head: with several `Spine` bones the first is
    # the abdomen and the rest the chest.
    spine_named = [i for i, b in bones.items() if re.search(r"spine", strip(b["name"])) and b["name"] not in overrides]
    spine_named.sort(key=lambda i: depth_of(i, bones))
    if len(spine_named) >= 2:
        role_of_bone[spine_named[0]] = "abdomen"
        for i in spine_named[1:]:
            role_of_bone[i] = "chest"

    def role_up(i):
        while i is not None:
            if i in role_of_bone:
                return role_of_bone[i]
            i = bones[i]["parent"] if i in bones else None
        return None

    primary = {}
    for i in bones:
        r = role_of_bone.get(i)
        if r is not None and (r not in primary or depth_of(i, bones) < depth_of(primary[r], bones)):
            primary[r] = i
    missing = [r for r in ROLES if r not in primary]
    if "pelvis" not in primary:
        # The bones by height, with how many faces hang on each, to write the --map from.
        on = {i: 0 for i in bones}
        for corners, _, _ in tris:
            for c in corners:
                on[c] = on.get(c, 0) + 1
        say("no hips bone found; the bones, highest first (x, y, z; faces):")
        for i, b in sorted(bones.items(), key=lambda kv: -kv[1]["head"][1]):
            p = bones[b["parent"]]["name"] if b["parent"] is not None else "-"
            say(f"  {b['name']:24} under {p:24} {b['head'][0]:7.1f} {b['head'][1]:7.1f} {b['head'][2]:7.1f}  faces {on[i]}")
        sys.exit("no hips bone found; give one with --map pelvis=BONE")
    say("bones placed:")
    for i in sorted(bones, key=lambda i: depth_of(i, bones)):
        placed = role_of_bone.get(i) or f"(its parent's: {role_up(i)})"
        say(f"  {bones[i]['name']:28} -> {placed}")
    for r in missing:
        say(f"no bone placed as {r}; its piece is cut by position")

    # Faces to roles by their corners' bones; a face whose corners hang off no placed bone
    # (an IK target, a loose root) goes with the placed bone nearest its centre.
    placed_ids = [i for i in bones if i in role_of_bone]
    placed_heads = np.array([bones[i]["head"] for i in placed_ids])

    def nearest_role(q):
        c = q.mean(axis=0)
        return role_of_bone[placed_ids[int(np.argmin(np.linalg.norm(placed_heads - c, axis=1)))]]

    def role_up_or_none(c):
        return None if c in dropped else role_up(c)

    if args.drop:
        tris = [(corners, q, col) for corners, q, col in tris if majority([c in dropped for c in corners]) is not True]
    tris = [(majority([role_up_or_none(c) for c in corners]) or nearest_role(q), q, col) for corners, q, col in tris]
    all_pos = np.concatenate([q for _, q, _ in tris])

    def piece(role):
        ps = [q for r, q, _ in tris if r == role]
        return np.concatenate(ps) if ps else np.zeros((0, 3))

    # Joint heads in the rest pose by role; a role with no bone gets a point along its
    # parent's.
    head = {r: bones[i]["head"].copy() for r, i in primary.items()}
    up_m = np.array([0.0, 1.0, 0.0])
    raw_height = all_pos[:, 1].max() - all_pos[:, 1].min()
    for r in ROLES:
        if r in head:
            continue
        if r == "chest" and "abdomen" in head:
            top = head.get("head", head.get("upper_arm_l", head["abdomen"] + up_m * 0.25 * raw_height))
            head[r] = head["abdomen"] + (top - head["abdomen"]) * 0.5
        elif r == "abdomen":
            top = head.get("chest", head["pelvis"] + up_m * 0.2 * raw_height)
            head[r] = head["pelvis"] + (top - head["pelvis"]) * 0.4
        elif r == "head":
            head[r] = np.array([head["chest"][0], head["chest"][1] + (all_pos[:, 1].max() - head["chest"][1]) * 0.55, head["chest"][2]])
        elif r.startswith("foot"):
            shin = head[f"shin_{r[-1]}"]
            head[r] = np.array([shin[0], all_pos[:, 1].min() + 0.03 * raw_height, shin[2]])
        elif r.startswith("shin"):
            th = head[f"thigh_{r[-1]}"]
            head[r] = np.array([th[0], (th[1] + all_pos[:, 1].min()) * 0.5, th[2]])
        elif r.startswith("forearm"):
            ua = head[f"upper_arm_{r[-1]}"]
            pc = piece(f"upper_arm_{r[-1]}")
            far = pc[np.argmax(np.linalg.norm(pc - ua, axis=1))] if len(pc) else ua + np.array([0.15 * raw_height, 0, 0])
            head[r] = ua + (far - ua) * 0.5
        else:
            sys.exit(f"cannot place {r}; give its bone with --map {r}=BONE")
    # A missing abdomen or chest splits its neighbour's faces by height at the joint; a
    # missing head splits the chest's.
    for lower, upper in [("abdomen", "chest")]:
        if (upper in missing) != (lower in missing):
            keep = lower if upper in missing else upper
            y_cut = head[upper][1]
            for k, (r, q, col) in enumerate(tris):
                if r == keep:
                    want = upper if q[:, 1].mean() >= y_cut else lower
                    if want != r:
                        tris[k] = (want, q, col)
    # A one-bone torso (abdomen and chest both missing) splits the pelvis's faces by height at
    # the two joints.
    if "abdomen" in missing and "chest" in missing:
        say("abdomen and chest: no bones; the pelvis's faces split by height at their joints")
        for k, (r, q, col) in enumerate(tris):
            if r == "pelvis":
                y = q[:, 1].mean()
                want = "chest" if y >= head["chest"][1] else "abdomen" if y >= head["abdomen"][1] else "pelvis"
                if want != r:
                    tris[k] = (want, q, col)
    if "head" in missing:
        y_cut = head["head"][1]
        for k, (r, q, col) in enumerate(tris):
            if r == "chest" and q[:, 1].mean() >= y_cut:
                tris[k] = ("head", q, col)

    # A rig whose knee or elbow bone sits on the hip or shoulder (the whole limb weighted to
    # one bone), or has none at all, gets the joint from the limb's length instead, and the
    # faces split there; a missing foot is the shin's faces under the ankle.
    for side in "lr":
        for root_r, mid_r, end_r, far in [(f"thigh_{side}", f"shin_{side}", f"foot_{side}", None),
                                           (f"upper_arm_{side}", f"forearm_{side}", None, True)]:
            a = head[root_r]
            if end_r is not None:
                c = head[end_r]
            else:
                pc = np.concatenate([piece(root_r), piece(mid_r)]) if len(piece(root_r)) + len(piece(mid_r)) else None
                if pc is None:
                    continue
                c = pc[np.argmax(np.linalg.norm(pc - a, axis=1))]
            whole = np.linalg.norm(c - a)
            if whole < 1e-6:
                continue
            if mid_r in missing:
                say(f"{mid_r}: no bone; the joint is set halfway to {end_r or 'the hand'} and the faces split there")
            elif np.linalg.norm(head[mid_r] - a) > 0.2 * whole:
                continue
            else:
                say(f"{mid_r}: its bone sits on {root_r}'s; the joint is set halfway to {end_r or 'the hand'} and the faces split there")
            knee = a + (c - a) * 0.5
            head[mid_r] = knee
            axis = normalize(c - a)
            for k, (r, q, col) in enumerate(tris):
                if r in (root_r, mid_r):
                    want = mid_r if np.dot(q.mean(axis=0) - knee, axis) > 0 else root_r
                    if want != r:
                        tris[k] = (want, q, col)
            if end_r is not None and end_r in missing:
                y_cut = head[end_r][1]
                for k, (r, q, col) in enumerate(tris):
                    if r == mid_r and q[:, 1].mean() < y_cut:
                        tris[k] = (end_r, q, col)

    # Model units to metres, the pelvis (the hips bone's head) to the origin.
    scale = args.height / raw_height
    say(f"model height {raw_height:.3f} units -> {args.height} m (scale {scale:.4f})")
    pelvis_m = head["pelvis"].copy()
    for r in head:
        head[r] = (head[r] - pelvis_m) * scale
    tris = [(r, (q - pelvis_m) * scale, col) for r, q, col in tris]

    # Hips or shoulders that the rig keeps on the midline (both thigh bones at the pelvis
    # origin) go out to their pieces' own centres, or both legs would share one axis.
    for l, r in [("thigh_l", "thigh_r"), ("upper_arm_l", "upper_arm_r")]:
        if abs(head[l][0] - head[r][0]) < 0.06 * args.height:
            for side in (l, r):
                pc = piece(side)
                if len(pc):
                    head[side] = np.array([float(pc[:, 0].mean()), head[side][1], head[side][2]])
            say(f"{l} and {r}: the rig puts both on the midline; set apart to their pieces' centres")

    def rest_dir(r):
        nxt = NEXT.get(r)
        if nxt and not r.startswith(("abdomen", "chest")):
            return head[nxt] - head[r]
        if r.startswith("forearm"):
            # To the fingertips, but no further than 1.6 upper arms: a sword or a gun in
            # the hand is not the arm.
            pc = piece(r)
            upper = head[r] - head[f"upper_arm_{r[-1]}"]
            along = normalize(upper)
            if len(pc):
                reach = min(np.max(np.dot(pc - head[r], along)), 1.6 * np.linalg.norm(upper))
                return along * reach
            return along
        if r.startswith("foot"):
            pc = piece(r)
            if len(pc):
                ahead = pc[np.argmax(np.dot(pc - head[r], forward))]
                d = ahead - head[r]
                d[1] = 0.0
                return d if np.linalg.norm(d) > 1e-6 else forward
            return forward
        return None

    rot = {}
    for r in ROLES:
        d = rest_dir(r)
        if d is None:
            # The torso and head keep the model's upright; only the facing turns to +Z.
            rot[r] = align(forward, [0, 1, 0], [0, 0, 1], [0, 1, 0])
        elif r.startswith("foot"):
            rot[r] = align(d, [0, 1, 0], AXIS[r], [0, 1, 0])
        else:
            rot[r] = align(d, forward, AXIS[r], [0, 0, 1])

    # Canonical joints: the torso as modelled (turned to face +Z), the limbs straight along
    # their axes at their rest lengths, hips and shoulders in the pelvis's plane.
    canon = {}
    torso_turn = rot["pelvis"]
    for r in ["pelvis", "abdomen", "chest", "head", "upper_arm_l", "upper_arm_r", "thigh_l", "thigh_r"]:
        canon[r] = torso_turn @ head[r]
    for r in ("thigh_l", "thigh_r", "upper_arm_l", "upper_arm_r"):
        canon[r][2] = 0.0
    for r, p in [("shin_l", "thigh_l"), ("shin_r", "thigh_r"), ("foot_l", "shin_l"), ("foot_r", "shin_r"),
                 ("forearm_l", "upper_arm_l"), ("forearm_r", "upper_arm_r")]:
        canon[r] = canon[p] + np.array(AXIS[p], dtype=np.float64) * np.linalg.norm(head[r] - head[p])

    posed = []
    for r, q, col in tris:
        posed.append((r, (rot[r] @ (q - head[r]).T).T + canon[r], col))
    tris = posed
    pieces = {r: piece(r) for r in ROLES}

    # Part ends along the axis, centres, shapes.
    ends = {}
    for r in ROLES:
        a = canon[r].copy()
        axis = np.array(AXIS[r], dtype=np.float64)
        pc = pieces[r]
        nxt = NEXT.get(r)
        if nxt:
            b = canon[nxt]
        elif r == "pelvis":
            a = np.array([0.0, min(canon["thigh_l"][1], canon["thigh_r"][1]), 0.0])
            b = np.array([0.0, canon["abdomen"][1], 0.0])
        elif len(pc):
            b = a + axis * max(np.percentile(np.dot(pc - a, axis), 98), 0.05)
        else:
            b = a + axis * 0.15
        ends[r] = (a, b)

    parts = {}
    total_mass = args.mass if args.mass > 0 else 80.0 * (args.height / 1.8) ** 3
    sole = 0.0
    for r in ROLES:
        a, b = ends[r]
        axis = np.array(AXIS[r], dtype=np.float64)
        pc = pieces[r]
        centre = (a + b) / 2
        length = float(np.linalg.norm(b - a))
        if r.startswith("foot"):
            if len(pc):
                lo, hi = pc.min(axis=0), pc.max(axis=0)
                lo[0], hi[0] = np.percentile(pc[:, 0], 3), np.percentile(pc[:, 0], 97)
                lo[2], hi[2] = np.percentile(pc[:, 2], 2), np.percentile(pc[:, 2], 98)
                hi[1] = min(hi[1], a[1] + 0.02)
            else:
                lo = a + np.array([-0.045, -0.06, -0.07])
                hi = a + np.array([0.045, 0.0, 0.15])
            centre = (lo + hi) / 2
            half = np.maximum((hi - lo) / 2, [0.02, 0.015, 0.03])
            shape = ("box", half)
            sole = max(sole, -(centre[1] - half[1]))
        else:
            if len(pc):
                rel = pc - centre
                along = np.dot(rel, axis)
                radial = np.linalg.norm(rel - np.outer(along, axis), axis=1)
                radius = float(np.clip(np.percentile(radial, args.radius_percentile), 0.025, 0.22))
            else:
                radius = 0.05
            half_height = max(0.005, length / 2 - radius)
            shape = ("capsule", (half_height, radius))
        parts[r] = dict(centre=centre, shape=shape, joint=canon[r], mass=MASS_FRACTION[r])
    pelvis_height = sole
    say(f"pelvis {pelvis_height:.3f} m over the soles; mass {total_mass:.1f} kg")
    for r in ROLES:
        s = parts[r]["shape"]
        dims = " ".join(f"{x:.3f}" for x in s[1])
        say(f"  {r:12} {s[0]:7} {dims:22} centre {' '.join(f'{x:+.3f}' for x in parts[r]['centre'])}  faces {len(pieces[r]) // 3}")

    # Write: vertices in each part's own frame (the arms' Y runs along world X).
    name = args.name or os.path.splitext(os.path.basename(args.out))[0]
    lines = [f"gmbd 1 name {name} mass {total_mass:.3f} pelvis_height {pelvis_height:.4f}"]
    for r in ROLES:
        p = parts[r]
        shape = p["shape"]
        shape_text = (f"capsule {shape[1][0]:.4f} {shape[1][1]:.4f}" if shape[0] == "capsule"
                      else f"box {shape[1][0]:.4f} {shape[1][1]:.4f} {shape[1][2]:.4f}")
        faces = [(q, col) for rr, q, col in tris if rr == r]
        c, j = p["centre"], p["joint"]
        lines.append(
            f"part {r} {shape_text} centre {c[0]:.4f} {c[1]:.4f} {c[2]:.4f} joint {j[0]:.4f} {j[1]:.4f} {j[2]:.4f} "
            f"mass {p['mass']} colour {COLOUR.get(r, 4)} vertices {3 * len(faces)} faces {len(faces)}"
        )
        arm = r.startswith("upper_arm") or r.startswith("forearm")
        for q, col in faces:
            rgb = [int(round(float(x) * 255)) for x in col]
            for v in q:
                d = v - c
                if arm:
                    d = np.array([-d[1], d[0], d[2]])   # Rz(+90°): local Y is world X
                lines.append(f"v {d[0]:.4f} {d[1]:.4f} {d[2]:.4f} {rgb[0]} {rgb[1]} {rgb[2]}")
        for k in range(len(faces)):
            lines.append(f"f {3 * k} {3 * k + 1} {3 * k + 2}")
    os.makedirs(os.path.dirname(os.path.abspath(args.out)), exist_ok=True)
    with open(args.out, "w") as f:
        f.write("\n".join(lines) + "\n")
    say(f"wrote {args.out}: {len(tris)} faces, {len(lines)} lines")
    if args.preview:
        preview(tris, parts, pelvis_height, args.preview)
        say(f"drew {args.preview}")


def texture_overrides(specs, palette):
    """`--texture` as a function of a material's name: the image to use, or None."""
    rules = []
    for spec in specs:
        if "=" in spec:
            key, file = spec.split("=", 1)
        else:
            key, file = "", spec
        rules.append((key.lower(), file))

    def lookup(material_name):
        for key, file in rules:
            if key in (material_name or "").lower():
                return palette.image(("override", file), lambda file=file: Palette.decode(open(file, "rb").read()))
        return None
    return lookup


def find_file(basename, near):
    """A file by name in the model's folder, its parent or grandparent, any depth below; the
    same stem in another image format counts (a pack that ships `.tga` for its `.png`)."""
    root = os.path.abspath(near)
    stem = os.path.splitext(basename)[0].lower()
    for exact in (True, False):
        r = root
        for _ in range(3):
            for d, _, files in os.walk(r):
                for f in files:
                    if (f.lower() == basename.lower() if exact else
                            os.path.splitext(f)[0].lower() == stem and f.lower().endswith((".png", ".tga", ".jpg", ".jpeg", ".bmp"))):
                        return os.path.join(d, f)
            r = os.path.dirname(r)
    return None


def majority(items):
    items = [i for i in items if i is not None]
    if not items:
        return None
    return max(set(items), key=items.count)


def preview(tris, parts, pelvis_height, path):
    """The bind pose, front and side by side, flat shaded, each part's shape as an outline:
    a painter's render for a look without a browser."""
    from PIL import Image, ImageDraw
    w, h = 720, 760
    im = Image.new("RGB", (w, h), (24, 22, 30))
    draw = ImageDraw.Draw(im)
    top = max(float(q[:, 1].max()) for _, q, _ in tris)
    span = top + pelvis_height + 0.2
    ppm = (h - 40) / span
    light = normalize(np.array([0.4, 0.8, 0.6]))
    for k in range(2):
        ox = w * (0.25 + 0.5 * k)
        oy = h - 20 - pelvis_height * ppm
        faces = []
        for _, q, col in tris:
            n = np.cross(q[1] - q[0], q[2] - q[0])
            if np.linalg.norm(n) < 1e-12:
                continue
            n = normalize(n)
            shade = 0.35 + 0.65 * max(0.0, float(np.dot(n, light)))
            d = float(q[:, 2].mean()) if k == 0 else -float(q[:, 0].mean())
            pts = [(ox + (v[0] if k == 0 else v[2]) * ppm, oy - v[1] * ppm) for v in q]
            faces.append((d, pts, tuple(int(c * 255 * shade) for c in col)))
        faces.sort(key=lambda f: f[0])
        for _, pts, c in faces:
            draw.polygon(pts, fill=c)
        for r, p in parts.items():
            c = p["centre"]
            cx = ox + (c[0] if k == 0 else c[2]) * ppm
            cy = oy - c[1] * ppm
            shape = p["shape"]
            if shape[0] == "box":
                hx = (shape[1][0] if k == 0 else shape[1][2]) * ppm
                hy = shape[1][1] * ppm
                draw.rectangle([cx - hx, cy - hy, cx + hx, cy + hy], outline=(255, 90, 60))
            else:
                hh, rad = shape[1][0] * ppm, shape[1][1] * ppm
                along_x = r.startswith("upper_arm") or r.startswith("forearm")
                if along_x and k == 0:
                    draw.rounded_rectangle([cx - hh - rad, cy - rad, cx + hh + rad, cy + rad], radius=rad, outline=(255, 90, 60))
                elif along_x:
                    draw.ellipse([cx - rad, cy - rad, cx + rad, cy + rad], outline=(255, 90, 60))
                else:
                    draw.rounded_rectangle([cx - rad, cy - hh - rad, cx + rad, cy + hh + rad], radius=rad, outline=(255, 90, 60))
        draw.line([(ox - 150, oy + pelvis_height * ppm), (ox + 150, oy + pelvis_height * ppm)], fill=(120, 120, 140))
    draw.text((10, 10), "front", fill=(220, 220, 220))
    draw.text((w / 2 + 10, 10), "side (facing right)", fill=(220, 220, 220))
    im.save(path)


if __name__ == "__main__":
    main()
