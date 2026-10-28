#!/usr/bin/env python3
"""Retargets a rigged model's own animation onto the lab humanoid, as `train/retarget.py`
does for motion capture: a walk cycle the model's author made, as a clip the lab can track.

    train/.venv/bin/python -I train/anim.py Walking.fbx --loop --out clips/walk-city-zombie.gmcl
    train/.venv/bin/python -I train/anim.py lq-zombie-anim.glb --start 8 --end 27 --loop --out clips/walk-lq-zombie.gmcl

The file is an FBX (a Mixamo clip: the skeleton with its curves, no mesh needed) or a glTF
with animations (a `.blend` exported by `train/blend2glb.py --anim`). Bones take roles by
their names as the cutter gives them (`train/body.py`, `--map`, `--drop`), the animation is
sampled at the file's own rate, and every frame's rotation of each bone from the rig's rest
pose becomes the matching part's rotation from the lab's bind pose, the rig's rest limb
directions turned to the lab's axes the same way the cutter turned the mesh, so a clip from
a model's animation plays on the body cut from that model (and on every other body).

The rest pose: a glTF's node transforms (the armature's rest, as the cutter saw it); an
FBX's bones with their `Lcl Rotation` zeroed and their `PreRotation` kept (Mixamo's rigs
keep the T-pose there; the file's own values are the first frame of the clip).

The clip's speed is read from the feet, so a walk animated in place reads the same as one
that travels: per frame the lower foot is the stance foot, and the body's speed is the
hips' speed less that foot's, along the hips' facing. `--loop` takes the frames given (or
all) as one cycle, dropping a last frame that repeats the first; `--cycle` finds one stride
by the left hip's flexion as `retarget.py` does; neither writes the frames once through.
"""
import argparse
import math
import os
import re
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import body  # noqa: E402
from retarget import HINGES, bind_rotation, rot_z, to_scaled_axis  # noqa: E402

# The parts in the clip's order (`learn::joint_angles`): role, parent role, along X.
PARTS = [(r, body.PARENT[r], r.startswith(("upper_arm", "forearm"))) for r in body.ROLES]
FBX_TICKS = 46_186_158_000.0
FBX_RATES = {1: 120.0, 2: 100.0, 3: 60.0, 4: 50.0, 5: 48.0, 6: 30.0, 7: 30.0, 8: 29.97, 9: 29.97, 10: 25.0, 11: 24.0, 12: 1000.0}


# ---- the rig and its frames --------------------------------------------------------------

class Rig:
    """Bones {id: name, parent, rest (4x4 local)}, frames [{id: 4x4 local}] at `rate`."""

    def __init__(self):
        self.bones = {}
        self.frames = []
        self.rate = 30.0
        self.fix = np.eye(3)

    def world(self, locals_, i):
        p = self.bones[i]["parent"]
        m = locals_[i] if i in locals_ else self.bones[i]["rest"]
        return m if p is None else self.world(locals_, p) @ m

    def worlds(self, locals_):
        out = {}
        for i in self.bones:
            w = self.world(locals_, i)
            r = w[:3, :3].copy()
            for k in range(3):
                n = np.linalg.norm(r[:, k])
                if n > 1e-9:
                    r[:, k] /= n
            out[i] = (self.fix @ r, self.fix @ w[:3, 3])
        return out


def fbx_interp(times, values, t):
    if t <= times[0]:
        return values[0]
    if t >= times[-1]:
        return values[-1]
    k = int(np.searchsorted(times, t)) - 1
    a, b = times[k], times[k + 1]
    f = (t - a) / (b - a) if b > a else 0.0
    return values[k] + (values[k + 1] - values[k]) * f


def read_fbx_rig(path, say):
    root, version = body.read_fbx(path)
    if version < 7000:
        sys.exit("FBX 6.1 animation files are not read; export a 7.x binary")
    settings = body.fbx_props70(root.child("GlobalSettings")) if root.child("GlobalSettings") else {}
    up = int(settings.get("UpAxis", [1])[0]) if "UpAxis" in settings else 1
    mode = int(settings.get("TimeMode", [6])[0]) if "TimeMode" in settings else 6
    rate = FBX_RATES.get(mode, 30.0)
    if mode == 14 and "CustomFrameRate" in settings and float(settings["CustomFrameRate"][0]) > 0:
        rate = float(settings["CustomFrameRate"][0])
    objects = root.child("Objects")
    conns = root.child("Connections")
    by_id = {o.props[0]: o for o in objects.children if o.props and isinstance(o.props[0], int)}
    parents_oo, op = {}, {}
    for c in conns.all("C"):
        if c.props[0] == "OO":
            parents_oo.setdefault(c.props[1], []).append(c.props[2])
        elif c.props[0] == "OP":
            op.setdefault(c.props[2], []).append((c.props[1], c.props[3]))
    models = {i: o for i, o in by_id.items() if o.name == "Model"}

    def obj_name(o):
        n = str(o.props[1])
        return n.split("\x00\x01")[0] if "\x00\x01" in n else n.split("::", 1)[-1]

    rig = Rig()
    rig.rate = rate
    rig.fix = body.up_axis_fix(up)
    props = {}
    for i, o in models.items():
        p = body.fbx_props70(o)
        props[i] = p
        rest = dict(p)
        rest["Lcl Rotation"] = [0.0, 0.0, 0.0]
        parent = next((q for q in parents_oo.get(i, []) if q in models), None)
        rig.bones[i] = dict(name=obj_name(o), parent=parent, rest=body.fbx_local(rest))
    # Curves: a curve node on a model's property, with a curve per channel.
    curves = {}   # (model, property) -> {channel: (times, values)}
    stop = 0.0
    for mid in models:
        for cid, prop in op.get(mid, []):
            cn = by_id.get(cid)
            if cn is None or cn.name != "AnimationCurveNode" or prop not in ("Lcl Rotation", "Lcl Translation"):
                continue
            chans = {}
            for cv, ch in op.get(cid, []):
                c = by_id.get(cv)
                if c is None or c.name != "AnimationCurve":
                    continue
                kt = np.asarray(c.child("KeyTime").props[0], dtype=np.float64) / FBX_TICKS
                kv = np.asarray(c.child("KeyValueFloat").props[0], dtype=np.float64)
                chans[ch] = (kt, kv)
                stop = max(stop, float(kt[-1]))
            if chans:
                curves[(mid, prop)] = chans
    if not curves:
        sys.exit("no animation curves in the file")
    n = int(round(stop * rate)) + 1
    say(f"fbx {version}, {rate:g} frames a second, {stop:.2f} s: {n} frames, {len(curves)} animated properties")
    for k in range(n):
        t = k / rate
        locals_ = {}
        for i in models:
            p = props[i]
            changed = False
            frame = dict(p)
            frame["Lcl Rotation"] = [0.0, 0.0, 0.0]
            for prop in ("Lcl Rotation", "Lcl Translation"):
                ch = curves.get((i, prop))
                if ch is None:
                    continue
                base = list(p.get(prop, [0.0, 0.0, 0.0])[:3]) if prop == "Lcl Translation" else [0.0, 0.0, 0.0]
                for k_, axis in enumerate(("d|X", "d|Y", "d|Z")):
                    if axis in ch:
                        base[k_] = float(fbx_interp(ch[axis][0], ch[axis][1], t))
                frame[prop] = base
                changed = True
            if changed:
                locals_[i] = body.fbx_local(frame)
        rig.frames.append(locals_)
    return rig


def read_idpo_rig(path, args, say):
    """A Quake model's frames as a rig: a virtual bone per part from the rest frame's
    regions (`train/idpo.py`), each frame's bone the rigid fit of its vertices. The rig
    comes out y-up facing +x, at Quake's ten frames a second unless `--rate` says."""
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    import idpo
    mdl = idpo.Mdl(path)
    rest_index = getattr(args, "rest_frame", 0) or 0
    bands = {}
    for item in getattr(args, "band", None) or []:
        k, v = item.split("=", 1)
        bands[k] = float(v)
    rest = idpo.to_y_up(mdl.frames[rest_index][1])
    regions = idpo.regions(rest, bands, [idpo.to_y_up(v) for _, v in mdl.frames], mdl.tris)
    heads = regions.heads
    say(f"idpo: {mdl.numverts} vertices, {mdl.numframes} frames; regions from frame {rest_index} ({mdl.frames[rest_index][0]!r})")
    rig = Rig()
    for k, name in enumerate(idpo.PARTS):
        m = np.eye(4)
        m[:3, 3] = heads[name]
        rig.bones[k] = dict(name=name, parent=None, rest=m)
    for worlds in idpo.fit_frames(mdl, regions, rest_index):
        rig.frames.append({k: worlds[name] for k, name in enumerate(idpo.PARTS)})
    rig.rate = 10.0
    say(f"{len(rig.frames)} frames: " + ", ".join(n for n, _ in mdl.frames[:12]) + (" ..." if len(mdl.frames) > 12 else ""))
    return rig


def read_gltf_rig(path, action, say):
    g = body.Gltf(path)
    nodes = g.json.get("nodes", [])
    parent = {}
    for i, nd in enumerate(nodes):
        for c in nd.get("children", []):
            parent[c] = i
    skins = g.json.get("skins", [])
    joints = sorted({j for s in skins for j in s["joints"]})
    if not joints:
        sys.exit("no skin in the file: nothing to take bones from")
    rig = Rig()
    for i in joints:
        p = parent.get(i)
        while p is not None and p not in joints:
            p = parent.get(p)
        rig.bones[i] = dict(name=nodes[i].get("name", f"node{i}"), parent=p, rest=body.trs(nodes[i]))
    # A joint under a non-joint node (the armature object) carries that node's transform.
    for i in joints:
        p = parent.get(i)
        above = np.eye(4)
        while p is not None and p not in joints:
            above = body.trs(nodes[p]) @ above
            p = parent.get(p)
        rig.bones[i]["rest"] = above @ rig.bones[i]["rest"]
    # A file from `blend2glb.py --anim` has its armature in pose position, so the nodes'
    # transforms are a pose, whichever frame the scene was on. The bind matrices are the
    # rest the mesh was cut in; a joint's rest is its bind pose relative to its parent's.
    for s in skins:
        if "inverseBindMatrices" not in s:
            continue
        ibm = g.accessor(s["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1)
        world = {j: np.linalg.inv(ibm[k]) for k, j in enumerate(s["joints"])}
        for j in s["joints"]:
            p = rig.bones[j]["parent"]
            rig.bones[j]["rest"] = np.linalg.inv(world[p]) @ world[j] if p in world else world[j]
    anims = g.json.get("animations", [])
    if not anims:
        sys.exit("no animations in the file (export with `blend2glb.py --anim`)")
    names = [a.get("name", str(k)) for k, a in enumerate(anims)]
    say(f"animations: {', '.join(names)}")
    pick = None
    if action:
        pick = next((a for a in anims if action.lower() in a.get("name", "").lower()), None)
        if pick is None:
            sys.exit(f"no animation named like {action!r}")
    else:
        pick = anims[0]
    tracks = {}   # (node, path) -> (times, values)
    stop = 0.0
    steps = []
    for ch in pick["channels"]:
        s = pick["samplers"][ch["sampler"]]
        t = g.accessor(s["input"])[:, 0]
        v = g.accessor(s["output"])
        if s.get("interpolation") == "CUBICSPLINE":
            v = v.reshape(len(t), 3, -1)[:, 1, :]
        tracks[(ch["target"]["node"], ch["target"]["path"])] = (t, v)
        stop = max(stop, float(t[-1]))
        if len(t) > 1:
            steps.append(float(np.median(np.diff(t))))
    # The finest sampler sets the rate: Blender writes a bone that never moves with two
    # keys, first and last, and most bones of a Quake rig are that.
    rate = 1.0 / float(min(steps)) if steps else 24.0
    rate = float(round(rate, 3))
    n = int(round(stop * rate)) + 1
    say(f"{pick.get('name', '?')}: {rate:g} frames a second, {stop:.2f} s: {n} frames")

    def sample(track, t):
        times, values = track
        if t <= times[0]:
            return values[0]
        if t >= times[-1]:
            return values[-1]
        k = int(np.searchsorted(times, t)) - 1
        a, b = times[k], times[k + 1]
        f = (t - a) / (b - a) if b > a else 0.0
        return values[k] + (values[k + 1] - values[k]) * f

    for k in range(n):
        t = k / rate
        locals_ = {}
        for i in joints:
            nd = nodes[i]
            node = dict(nd)
            node.pop("matrix", None)
            changed = False
            for path in ("translation", "rotation", "scale"):
                tr = tracks.get((i, path))
                if tr is not None:
                    v = sample(tr, t)
                    if path == "rotation":
                        v = v / max(np.linalg.norm(v), 1e-9)
                    node[path] = list(v)
                    changed = True
            if changed:
                local = body.trs(node)
                p = parent.get(i)
                while p is not None and p not in joints:
                    local = body.trs(nodes[p]) @ local
                    p = parent.get(p)
                locals_[i] = local
        rig.frames.append(locals_)
    rig.rate = rate
    return rig


# ---- roles ----------------------------------------------------------------------------------

def place(rig, args, say):
    bones = rig.bones
    dropped = {i for i, b in bones.items() if any(d.lower() in b["name"].lower() for d in args.drop)}
    overrides = {}
    for m in args.map:
        role, bone = m.split("=", 1)
        if role not in body.ROLES:
            sys.exit(f"--map: {role} is not a role")
        overrides[bone] = role
    role_of_bone = {}
    for i, b in bones.items():
        if i in dropped:
            continue
        if b["name"] in overrides:
            role_of_bone[i] = overrides[b["name"]]
        else:
            r = body.role_of_name(b["name"])
            if r is not None:
                role_of_bone[i] = r
    spine = [i for i, b in bones.items() if re.search(r"spine", body.strip(b["name"])) and b["name"] not in overrides]
    spine.sort(key=lambda i: body.depth_of(i, bones))
    if len(spine) >= 2:
        role_of_bone[spine[0]] = "abdomen"
        for i in spine[1:]:
            role_of_bone[i] = "chest"
    primary = {}
    for i in bones:
        r = role_of_bone.get(i)
        if r is not None and (r not in primary or body.depth_of(i, bones) < body.depth_of(primary[r], bones)):
            primary[r] = i
    if "pelvis" not in primary:
        say("the bones:")
        for i, b in sorted(bones.items(), key=lambda kv: body.depth_of(kv[0], bones)):
            say(f"  {b['name']}")
        sys.exit("no hips bone found; give one with --map pelvis=BONE")
    say("bones placed:")
    for r in body.ROLES:
        say(f"  {r:14} <- {bones[primary[r]]['name'] if r in primary else '(its parent, no bone)'}")
    return primary, role_of_bone


def child_named(rig, i, pattern):
    """The first child of bone i whose name matches, else the first child, else None."""
    kids = [k for k, b in rig.bones.items() if b["parent"] == i]
    for k in kids:
        if re.search(pattern, body.strip(rig.bones[k]["name"])):
            return k
    return kids[0] if kids else None


# ---- the retarget --------------------------------------------------------------------------

def retarget(rig, primary, args, say):
    forward = np.array({"+z": [0, 0, 1], "-z": [0, 0, -1], "+x": [1, 0, 0], "-x": [-1, 0, 0]}[args.forward], dtype=np.float64)
    turn = body.align(forward, [0, 1, 0], [0, 0, 1], [0, 1, 0])
    rest = rig.worlds({})
    rest = {i: (turn @ r, turn @ p) for i, (r, p) in rest.items()}
    up = np.array([0.0, 1.0, 0.0])
    fwd = np.array([0.0, 0.0, 1.0])

    def head(r):
        return rest[primary[r]][1]

    # The rig's rest limb directions, as the cutter reads them.
    def rest_dir(r):
        nxt = body.NEXT.get(r)
        if nxt and nxt in primary and r in primary and not r.startswith(("abdomen", "chest")):
            return head(nxt) - head(r)
        if r not in primary:
            return None
        if r.startswith("forearm"):
            hand = child_named(rig, primary[r], r"hand|wrist|palm")
            if hand is not None:
                return rest[hand][1] - head(r)
            ua = f"upper_arm_{r[-1]}"
            return head(r) - head(ua) if ua in primary else None
        if r.startswith("foot"):
            toe = child_named(rig, primary[r], r"toe|ball")
            if toe is not None:
                d = rest[toe][1] - head(r)
                d[1] = 0.0
                return d if np.linalg.norm(d) > 1e-6 else fwd
            return fwd
        if r.startswith(("thigh", "upper_arm")) and r in primary:
            # No child placed: the bone's own child, or straight along the lab's axis.
            kid = child_named(rig, primary[r], r".")
            return rest[kid][1] - head(r) if kid is not None else np.array(body.AXIS[r], dtype=np.float64)
        return None

    q = {}
    for r in body.ROLES:
        d = rest_dir(r)
        if d is None or np.linalg.norm(d) < 1e-9:
            rot = np.eye(3)
        elif r.startswith("foot"):
            rot = body.align(d, up, body.AXIS[r], up)
        else:
            rot = body.align(d, fwd, body.AXIS[r], fwd)
        q[r] = rot.T   # the rig's rest from the lab's

    def bone_of(r):
        while r is not None and r not in primary:
            r = body.PARENT[r]
        return primary[r] if r is not None else None

    rows, hips, feet = [], [], []
    for locals_ in rig.frames:
        now = rig.worlds(locals_)
        now = {i: (turn @ r, turn @ p) for i, (r, p) in now.items()}
        ours = []
        for r, parent, along_x in PARTS:
            b = bone_of(r)
            d = now[b][0] @ rest[b][0].T
            ours.append(d @ q[r] @ bind_rotation(along_x))
        out = []
        for k, (r, parent, along_x) in enumerate(PARTS):
            if parent is None:
                continue
            pk = body.ROLES.index(parent)
            bind_p = bind_rotation(PARTS[pk][2])
            bind_i = bind_rotation(along_x)
            rel = ours[pk].T @ ours[k] @ (bind_p.T @ bind_i).T
            v = to_scaled_axis(rel)
            if r in HINGES:
                out.append(float(np.dot(v, bind_p.T @ HINGES[r])))
            else:
                out.extend(float(x) for x in v)
        rows.append(out)
        hb = primary["pelvis"]
        facing = now[hb][0] @ rest[hb][0].T @ fwd
        facing[1] = 0.0
        facing = facing / max(np.linalg.norm(facing), 1e-9)
        hips.append((now[hb][1].copy(), facing))
        feet.append([now[bone_of(f)][1].copy() for f in ("foot_l", "foot_r")])
    return np.array(rows), hips, feet, rest


def rig_height(rest):
    ys = [p[1] for _, p in rest.values()]
    return max(ys) - min(ys)


def speed_from_feet(hips, feet, lo, hi, rate, scale, cyclic):
    """The hips' speed less the stance foot's, along the facing, over frames lo..hi."""
    n = hi - lo
    if n < 2:
        return 0.0
    total = 0.0
    count = 0
    for k in range(lo, hi):
        prev = lo + (k - lo - 1) % n if cyclic else max(k - 1, lo)
        nxt = lo + (k - lo + 1) % n if cyclic else min(k + 1, hi - 1)
        span = (2.0 if cyclic or (prev != k and nxt != k) else 1.0) / rate
        stance = 0 if feet[k][0][1] < feet[k][1][1] else 1
        v_hips = (hips[nxt][0] - hips[prev][0]) / span
        v_foot = (feet[nxt][stance] - feet[prev][stance]) / span
        total += float(np.dot(v_hips - v_foot, hips[k][1]))
        count += 1
    return total / max(count, 1) * scale


def find_cycle(hip_flex, rate):
    x = np.array(hip_flex) - np.mean(hip_flex)
    n = len(x)
    best, best_lag = -1.0, None
    for lag in range(max(int(0.6 * rate), 2), max(min(int(2.0 * rate), n // 2), 3)):
        if lag >= n:
            break
        c = float(np.dot(x[:-lag], x[lag:]) / (np.linalg.norm(x[:-lag]) * np.linalg.norm(x[lag:]) + 1e-9))
        if c > best:
            best, best_lag = c, lag
    if best_lag is None:
        sys.exit("too short for a stride; try --loop")
    start = int(np.argmin(x[: best_lag + 1]))
    while start + best_lag >= n:
        start -= best_lag
    return max(start, 0), best_lag, best


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("anim", help="an FBX with curves, or a glTF with animations")
    ap.add_argument("--out", required=True)
    ap.add_argument("--name", default=None)
    ap.add_argument("--action", default=None, help="glTF: the animation to take, by part of its name (default the first)")
    ap.add_argument("--forward", default="+z", help="which way the rig faces at rest: +z, -z, +x, -x (as the cut)")
    ap.add_argument("--height", type=float, default=1.8, help="the rig's standing height in metres, for the speed")
    ap.add_argument("--map", action="append", default=[], help="role=bone, as the cut")
    ap.add_argument("--drop", action="append", default=[], help="bones to leave out by name, as the cut")
    ap.add_argument("--rate", type=float, default=None,
                    help="frames a second the keys are meant to play at, when the file's scene rate is not it (Quake: 10)")
    ap.add_argument("--start", type=int, default=0, help="first frame to use")
    ap.add_argument("--end", type=int, default=None, help="frame after the last to use")
    ap.add_argument("--loop", action="store_true", help="the frames are one cycle (a last frame repeating the first is dropped)")
    ap.add_argument("--cycle", action="store_true", help="cut one stride by the left hip's flexion")
    ap.add_argument("--band", action="append", default=[], help="Quake: a region band as a share of the height, as the cut")
    ap.add_argument("--rest-frame", type=int, default=0, help="Quake: the frame the regions are cut in, as the cut")
    ap.add_argument("--quiet", action="store_true")
    args = ap.parse_args()
    if args.forward in ("-x", "+x", "-z", "+z"):
        pass
    else:
        sys.exit("--forward: +z, -z, +x or -x (write --forward=-x)")
    say = (lambda *a: None) if args.quiet else (lambda *a: print(*a, file=sys.stderr))

    ext = os.path.splitext(args.anim)[1].lower()
    if ext == ".fbx":
        rig = read_fbx_rig(args.anim, say)
    elif ext == ".mdl":
        rig = read_idpo_rig(args.anim, args, say)
    else:
        rig = read_gltf_rig(args.anim, args.action, say)
    if args.rate:
        say(f"played at {args.rate:g} frames a second, not the file's {rig.rate:g}")
        rig.rate = args.rate
    primary, _ = place(rig, args, say)
    rows, hips, feet, rest = retarget(rig, primary, args, say)
    raw_height = rig_height(rest)
    scale = args.height / raw_height if raw_height > 1e-9 else 1.0
    say(f"rig {raw_height:.3f} units tall -> {args.height} m")
    lo, hi = args.start, args.end if args.end is not None else len(rows)
    lo, hi = max(lo, 0), min(hi, len(rows))
    if hi - lo < 2:
        sys.exit(f"frames {lo}..{hi}: nothing to write")
    rate = rig.rate
    if args.cycle:
        start, period, score = find_cycle(rows[lo:hi, 17], rate)
        lo, hi = lo + start, lo + start + period
        cyclic = 1
        say(f"stride: {period} frames ({period / rate:.2f} s), autocorrelation {score:.2f}, from frame {lo}")
    elif args.loop:
        if hi - lo > 2 and np.max(np.abs(rows[hi - 1] - rows[lo])) < 2e-3:
            hi -= 1
            say("the last frame repeats the first: dropped")
        cyclic = 1
    else:
        cyclic = 0
    speed = speed_from_feet(hips, feet, lo, hi, rate, scale, cyclic == 1)
    travel = float(np.dot(hips[hi - 1][0] - hips[lo][0], hips[lo][1])) * scale
    say(f"frames {lo}..{hi} ({(hi - lo) / rate:.2f} s): speed from the feet {speed:.2f} m/s; the hips travel {travel:.2f} m")
    out = rows[lo:hi]
    name = args.name or re.sub(r"\.(fbx|glb|gltf)$", "", os.path.basename(args.anim), flags=re.I)
    with open(args.out, "w") as f:
        f.write(f"gmcl 1 name {name} frames {len(out)} rate {rate:g} speed {speed:.3f} cyclic {cyclic}\n")
        for r in out:
            f.write(" ".join(f"{v:.4f}" for v in r) + "\n")
    labels = []
    for r, parent, along_x in PARTS[1:]:
        if r in HINGES:
            labels.append(r)
        else:
            labels += [f"{r}.x", f"{r}.y", f"{r}.z"]
    deg = np.rad2deg(out)
    say(f"{len(out)} frames to {args.out}; ranges in degrees:")
    for k, l in enumerate(labels):
        say(f"  {l:14s} {deg[:, k].min():7.1f} .. {deg[:, k].max():7.1f}")


if __name__ == "__main__":
    main()
