#!/usr/bin/env python3
"""Retargets a CMU motion-capture trial (ASF skeleton + AMC frames) onto the lab humanoid.

    train/.venv/bin/python train/retarget.py 07.asf 07_01.amc --cycle --out clips/walk-07_01.gmcl
    train/.venv/bin/python train/retarget.py 13.asf 13_35.amc --out clips/stairs-13_35.gmcl

The output is a GMCL file: one line of header, then one line per frame of 31 numbers, the
radians on every action axis in `learn::joint_angles`' order (the child's rotation against
its parent, bind zero, as a scaled axis for a free joint and an angle for a hinge). The lab
turns radians into the action's units with each joint's own bounds (`motion::unspan`), so
the body's limits live in one place and a clip the body cannot reach is clamped there.

How: forward kinematics on the ASF/AMC skeleton gives each bone's world rotation from its
rest pose. Both skeletons rest in a T-pose, upright, facing +Z with the left side at +X, so
a bone's rotation from rest is handed to the matching part as its rotation from the bind
pose. The CMU rest pose splays the legs 20 degrees; a correction turns our vertical thigh
and shin to that rest direction first, so an adduction in the data is an adduction here.
The feet take the shin's correction: their bone frames carry the shin's rest roll (the same
`axis` line in the ASF), and the sole is flat in both rest poses.

--cycle cuts one gait cycle, left heel strike to left heel strike, found from the left hip's
flexion, resampled to a whole number of frames, and writes the forward speed as the root's
mean speed along its own heading over that cycle. Without it the whole trial is written,
not cyclic. Lengths are CMU units × 2.54 / 45 metres; frames are 120 a second unless
--rate says otherwise (CMU's subjects 77 to 86 are 60).

--root writes how the pelvis lies, turns and travels (`lie`, `root 3`), for a clip that starts
upright too: a crawl or an all-fours gait whose pelvis tips over, previewed or tracked
turned and moving as the capture was.

--nowarm writes `warm 0`: the clip is tracked at full amplitude from its first frame instead
of scaled in over the tracker's first second, for a once-through move that starts standing
(the step up, D-108: scaled in, the step itself would come at nine tenths of its height).
"""
import argparse
import math
import re
import sys

import numpy as np

SCALE = 2.54 / 45.0  # metres per CMU length unit
RATE = 120.0

# The lab's parts, in skeleton order, each with the CMU bone it takes its rotation from, its
# parent part, whether its capsule lies along X (the arms: bind rotation -90 degrees about
# Z), and the CMU bone whose rest direction is corrected for (None: no correction).
PARTS = [
    ("pelvis", "root", None, False, None),
    ("abdomen", "upperback", 0, False, None),
    ("chest", "thorax", 1, False, None),
    ("head", "head", 2, False, None),
    ("upper_arm_l", "lhumerus", 2, True, None),
    ("forearm_l", "lradius", 4, True, None),
    ("upper_arm_r", "rhumerus", 2, True, None),
    ("forearm_r", "rradius", 6, True, None),
    ("thigh_l", "lfemur", 0, False, "lfemur"),
    ("shin_l", "ltibia", 8, False, "ltibia"),
    ("thigh_r", "rfemur", 0, False, "rfemur"),
    ("shin_r", "rtibia", 10, False, "rtibia"),
    ("foot_l", "lfoot", 9, False, "ltibia"),
    ("foot_r", "rfoot", 11, False, "rtibia"),
]
# Which parts are hinges, and the hinge axis in the parent's bind frame (`humanoid::joint_kind`,
# `learn::joint_angles`: local = bind_rotation(parent)^-1 * axis).
HINGES = {
    "forearm_l": np.array([0.0, -1.0, 0.0]),
    "forearm_r": np.array([0.0, 1.0, 0.0]),
    "shin_l": np.array([-1.0, 0.0, 0.0]),
    "shin_r": np.array([-1.0, 0.0, 0.0]),
}
# The rest direction of our limbs, for the correction.
OUR_REST = np.array([0.0, -1.0, 0.0])


def rot_x(a):
    c, s = math.cos(a), math.sin(a)
    return np.array([[1, 0, 0], [0, c, -s], [0, s, c]])


def rot_y(a):
    c, s = math.cos(a), math.sin(a)
    return np.array([[c, 0, s], [0, 1, 0], [-s, 0, c]])


def rot_z(a):
    c, s = math.cos(a), math.sin(a)
    return np.array([[c, -s, 0], [s, c, 0], [0, 0, 1]])


def euler_xyz(degrees):
    """ASF's XYZ: X first, then Y, then Z, about the fixed axes."""
    x, y, z = np.deg2rad(degrees)
    return rot_z(z) @ rot_y(y) @ rot_x(x)


def to_quaternion(m):
    """A rotation matrix as (x, y, z, w), glam's order."""
    v = to_scaled_axis(m)
    angle = float(np.linalg.norm(v))
    if angle < 1e-9:
        return 0.0, 0.0, 0.0, 1.0
    axis = v / angle * math.sin(angle / 2.0)
    return float(axis[0]), float(axis[1]), float(axis[2]), math.cos(angle / 2.0)


def to_scaled_axis(m):
    """The rotation vector of a rotation matrix (glam's `to_scaled_axis`)."""
    cos = (np.trace(m) - 1.0) / 2.0
    cos = min(1.0, max(-1.0, cos))
    angle = math.acos(cos)
    if angle < 1e-7:
        return np.zeros(3)
    if abs(angle - math.pi) < 1e-5:
        # Near a half turn: the axis from the symmetric part.
        a = np.sqrt(np.maximum(np.diag(m) + 1.0, 0.0) / 2.0)
        # Signs from the off-diagonal terms.
        if a[0] >= a[1] and a[0] >= a[2]:
            a[1] = math.copysign(a[1], m[0, 1])
            a[2] = math.copysign(a[2], m[0, 2])
        elif a[1] >= a[2]:
            a[0] = math.copysign(a[0], m[0, 1])
            a[2] = math.copysign(a[2], m[1, 2])
        else:
            a[0] = math.copysign(a[0], m[0, 2])
            a[1] = math.copysign(a[1], m[1, 2])
        return a / np.linalg.norm(a) * angle
    axis = np.array([m[2, 1] - m[1, 2], m[0, 2] - m[2, 0], m[1, 0] - m[0, 1]]) / (2.0 * math.sin(angle))
    return axis * angle


def rotation_between(a, b):
    """The smallest rotation taking unit vector a to unit vector b."""
    a = a / np.linalg.norm(a)
    b = b / np.linalg.norm(b)
    v = np.cross(a, b)
    c = float(np.dot(a, b))
    if np.linalg.norm(v) < 1e-9:
        if c > 0:
            return np.eye(3)
        # Opposite: any perpendicular axis.
        p = np.array([1.0, 0, 0]) if abs(a[0]) < 0.9 else np.array([0, 1.0, 0])
        v = np.cross(a, p)
        v /= np.linalg.norm(v)
        return 2 * np.outer(v, v) - np.eye(3)
    vx = np.array([[0, -v[2], v[1]], [v[2], 0, -v[0]], [-v[1], v[0], 0]])
    return np.eye(3) + vx + vx @ vx * (1.0 / (1.0 + c))


class Bone:
    def __init__(self, name):
        self.name = name
        self.direction = np.zeros(3)
        self.length = 0.0
        self.axis = np.zeros(3)
        self.dof = []
        self.parent = None
        self.children = []
        self.C = np.eye(3)
        self.Cinv = np.eye(3)


def read_asf(path):
    bones = {"root": Bone("root")}
    text = open(path, errors="replace").read()
    bonedata = re.search(r":bonedata(.*?):hierarchy", text, re.S).group(1)
    for block in re.findall(r"begin(.*?)end", bonedata, re.S):
        b = None
        for line in block.strip().splitlines():
            parts = line.split()
            if not parts:
                continue
            if parts[0] == "name":
                b = Bone(parts[1])
                bones[b.name] = b
            elif parts[0] == "direction":
                b.direction = np.array([float(v) for v in parts[1:4]])
            elif parts[0] == "length":
                b.length = float(parts[1])
            elif parts[0] == "axis":
                b.axis = np.array([float(v) for v in parts[1:4]])
                assert parts[4].upper() == "XYZ", f"{b.name}: axis order {parts[4]}"
            elif parts[0] == "dof":
                b.dof = parts[1:]
    root_axis = re.search(r":root(.*?):bonedata", text, re.S).group(1)
    m = re.search(r"axis\s+(\S+)", root_axis)
    assert m and m.group(1).upper() == "XYZ", "root axis order"
    bones["root"].dof = ["tx", "ty", "tz", "rx", "ry", "rz"]
    hierarchy = re.search(r":hierarchy\s*begin(.*?)end", text, re.S).group(1)
    for line in hierarchy.strip().splitlines():
        parts = line.split()
        if len(parts) < 2:
            continue
        parent = bones[parts[0]]
        for child in parts[1:]:
            bones[child].parent = parent
            parent.children.append(bones[child])
    for b in bones.values():
        b.C = euler_xyz(b.axis)
        b.Cinv = b.C.T
    return bones


def read_amc(path):
    frames = []
    cur = None
    for line in open(path, errors="replace"):
        line = line.strip()
        if not line or line[0] in "#:":
            continue
        if re.fullmatch(r"\d+", line):
            cur = {}
            frames.append(cur)
            continue
        parts = line.split()
        cur[parts[0]] = [float(v) for v in parts[1:]]
    return frames


def forward(bones, frame):
    """World rotation (from rest) and the end position of every bone for one frame."""
    rot = {}
    pos = {}

    def visit(b, parent_rot, parent_end):
        vals = frame.get(b.name, [])
        deg = {d: v for d, v in zip(b.dof, vals)}
        M = euler_xyz([deg.get("rx", 0.0), deg.get("ry", 0.0), deg.get("rz", 0.0)])
        local = b.C @ M @ b.Cinv
        w = parent_rot @ local
        rot[b.name] = w
        if b.name == "root":
            end = np.array([deg.get("tx", 0.0), deg.get("ty", 0.0), deg.get("tz", 0.0)]) * SCALE
        else:
            end = parent_end + w @ b.direction * b.length * SCALE
        pos[b.name] = end
        for c in b.children:
            visit(c, w, end)

    visit(bones["root"], np.eye(3), np.zeros(3))
    return rot, pos


def bind_rotation(along_x):
    return rot_z(-math.pi / 2) if along_x else np.eye(3)


def retarget_frame(bones, rot):
    """Our 31 radians for one frame of bone rotations."""
    ours = []
    for name, bone, parent, along_x, correct in PARTS:
        q = np.eye(3)
        if correct is not None:
            q = rotation_between(OUR_REST, bones[correct].direction)
        ours.append(rot[bone] @ q @ bind_rotation(along_x))
    out = []
    for i, (name, bone, parent, along_x, _) in enumerate(PARTS):
        if parent is None:
            continue
        bind_p = bind_rotation(PARTS[parent][3])
        bind_i = bind_rotation(along_x)
        bind_rel = bind_p.T @ bind_i
        rel = ours[parent].T @ ours[i] @ bind_rel.T
        v = to_scaled_axis(rel)
        if name in HINGES:
            local = bind_p.T @ HINGES[name]
            out.append(float(np.dot(v, local)))
        else:
            out.extend(float(x) for x in v)
    assert len(out) == 31, len(out)
    return out


def heading_speed(bones, frames, lo, hi):
    """Mean speed of the root along its own facing (+Z of the root frame) over frames lo..hi."""
    total = 0.0
    prev = None
    for k in range(lo, hi):
        rot, pos = forward(bones, frames[k])
        facing = rot["root"] @ np.array([0.0, 0.0, 1.0])
        facing[1] = 0.0
        facing /= max(np.linalg.norm(facing), 1e-9)
        if prev is not None:
            total += float(np.dot(pos["root"] - prev, facing))
        prev = pos["root"]
    return total / max(hi - lo - 1, 1) * RATE


def find_cycle(hip_flex):
    """One stride from the left hip's flexion: its period by autocorrelation, and a start at
    a peak of flexion (the leg furthest forward, about heel strike)."""
    x = np.array(hip_flex) - np.mean(hip_flex)
    n = len(x)
    best, best_lag = -1.0, None
    for lag in range(int(0.6 * RATE), min(int(2.0 * RATE), n // 2)):
        c = float(np.dot(x[:-lag], x[lag:]) / (np.linalg.norm(x[:-lag]) * np.linalg.norm(x[lag:]) + 1e-9))
        if c > best:
            best, best_lag = c, lag
    if best_lag is None:
        sys.exit("too short for a stride")
    # The most-flexed frame in the first period (hip flexion is a negative turn about X).
    start = int(np.argmin(x[: best_lag + 1]))
    # Prefer a start that leaves a whole cycle, and that is not the first frame (settling).
    while start + best_lag >= n:
        start -= best_lag
    return start, best_lag, best


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("asf")
    ap.add_argument("amc")
    ap.add_argument("--out", required=True)
    ap.add_argument("--cycle", action="store_true", help="cut one gait cycle and loop it")
    ap.add_argument("--start", type=int, default=0, help="first frame to use")
    ap.add_argument("--end", type=int, default=None, help="frame after the last to use")
    ap.add_argument("--name", default=None)
    ap.add_argument("--rate", type=float, default=120.0, help="the capture's frames a second")
    ap.add_argument("--root", action="store_true", help="write the pelvis's lie and turns though it starts upright")
    ap.add_argument("--add", action="append", default=[], metavar="BONE=D,D", help="degrees added to a bone's channels in every frame, in its dof order: a capture whose markers turned a bone half round (88_02's right foot reads rx -181, rz 182 standing: its sole turned up about its own length; `--add rfoot=-180,-180`)")
    ap.add_argument("--nowarm", action="store_true", help="tracked at full amplitude from its first frame (`warm 0`): a once-through move that starts from a stand, such as a step up (D-108)")
    args = ap.parse_args()
    global RATE
    RATE = args.rate

    bones = read_asf(args.asf)
    frames = read_amc(args.amc)[args.start : args.end]
    for spec in args.add:
        bone, _, degs = spec.partition("=")
        add = [float(v) for v in degs.split(",")]
        for f in frames:
            if bone in f:
                f[bone] = [v + a for v, a in zip(f[bone], add)] + f[bone][len(add):]
    rows = []
    roots = []
    for f in frames:
        rot, pos = forward(bones, f)
        rows.append(retarget_frame(bones, rot))
        roots.append((pos["root"][1], (rot["root"] @ np.array([0.0, 1.0, 0.0]))[1],
                      *to_quaternion(rot["root"]), pos["root"][0], pos["root"][2]))
    rows = np.array(rows)
    roots = np.array(roots)
    # The left hip's flexion is action axis 17 (thigh_l's X).
    if args.cycle:
        start, period, score = find_cycle(rows[:, 17])
        speed = heading_speed(bones, frames, start, start + period)
        rows = rows[start : start + period]
        cyclic = 1
        print(f"stride: {period} frames ({period / RATE:.2f} s, {RATE / period:.2f} Hz), "
              f"autocorrelation {score:.2f}, from frame {start + args.start}; {speed:.2f} m/s", file=sys.stderr)
    else:
        speed = heading_speed(bones, frames, 0, len(frames))
        cyclic = 0
    name = args.name or re.sub(r"\.amc$", "", args.amc.split("/")[-1])
    # A clip that starts on the floor says how the pelvis lies (its world rotation at the
    # first frame, as a quaternion), so an episode can start the body the same way; a
    # clip that starts upright says nothing.
    # It also says where the pelvis was frame by frame (`root 1`: two more numbers a line,
    # the height as a share of the last frame's, a stand, and the up vector's Y), for the
    # get-up's reward: the joints alone pay as well for kneeling as for standing. `root 2`
    # adds the pelvis's world rotation as a quaternion (four more), so training can start
    # an episode anywhere in the rise with the body posed and turned as the capture is.
    lie = ""
    extra = None
    if not cyclic or args.root:
        root0 = forward(bones, frames[0])[0]["root"]
        if (root0 @ np.array([0.0, 1.0, 0.0]))[1] < 0.5 or args.root:
            x, y, z, w = to_quaternion(root0)
            lie = f" lie {x:.4f} {y:.4f} {z:.4f} {w:.4f} root {3 if args.root else 2}"
            extra = np.concatenate([roots[:, :1] / roots[-1, 0], roots[:, 1:6]], axis=1)
            if args.root:
                # `root 3`: where the pelvis went over the floor, metres from its first frame.
                extra = np.concatenate([extra, roots[:, 6:8] - roots[0, 6:8]], axis=1)
            print(f"starts on the floor: lie {x:.4f} {y:.4f} {z:.4f} {w:.4f}; pelvis from "
                  f"{extra[0, 0]:.2f} to {extra[-1, 0]:.2f} of its end height", file=sys.stderr)
    with open(args.out, "w") as f:
        warm = " warm 0" if args.nowarm else ""
        f.write(f"gmcl 1 name {name} frames {len(rows)} rate {RATE:g} speed {speed:.3f} cyclic {cyclic}{warm}{lie}\n")
        for k, r in enumerate(rows):
            line = " ".join(f"{v:.4f}" for v in r)
            if extra is not None:
                line += "".join(f" {v:.4f}" for v in extra[k])
            f.write(line + "\n")
    labels = []
    for name_, bone, parent, along_x, _ in PARTS[1:]:
        if name_ in HINGES:
            labels.append(name_)
        else:
            labels += [f"{name_}.x", f"{name_}.y", f"{name_}.z"]
    deg = np.rad2deg(rows)
    print(f"{len(rows)} frames to {args.out}; ranges in degrees:", file=sys.stderr)
    for k, l in enumerate(labels):
        print(f"  {l:14s} {deg[:, k].min():7.1f} .. {deg[:, k].max():7.1f}", file=sys.stderr)


if __name__ == "__main__":
    main()
