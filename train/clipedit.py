#!/usr/bin/env python3
"""Makes a variant of a clip by editing its channels: a mechanical gait from a human one.

    train/.venv/bin/python train/clipedit.py clips/walk-07_01.gmcl --out clips/walk-07_01-servo.gmcl \
        --arms 0.15 --trunk 0.3 --knee 0.7 --hold 0.12 --name 07_01-servo

A clip (GMCL, `clips/README.md`) is a header and one line of 31 values a frame, in radians,
in the lab's action order: abdomen xyz, chest xyz, head xyz, upper arm left xyz, forearm
left, upper arm right xyz, forearm right, thigh left xyz, shin left, thigh right xyz, shin
right, foot left xyz, foot right xyz. Every edit scales a group's swing about its mean over
the clip (so the posture stays and the motion shrinks), except `--hold`, which holds each
pose for that many seconds before stepping to the next: targets that move in steps, which
the torque-limited motors chase, is the servo look. The speed is kept; the clip is still
tracked, never played (D-10), so what the body does with the steps is the policy's.

    --arms F     scale the arms' swing (shoulders and elbows)
    --trunk F    scale the trunk's motion (abdomen, chest, head)
    --knee F     scale the knees' swing about their mean
    --hip F      scale the hips' swing about their mean
    --feet F     scale the ankles' motion
    --hold S     hold each pose S seconds (0: off)
    --stoop R    add R radians of forward bend at the abdomen (the hunch)
"""

import argparse
import re

import numpy as np

GROUPS = {
    "trunk": list(range(0, 9)),
    "arms": list(range(9, 17)),
    "hip": [17, 18, 19, 21, 22, 23],
    "knee": [20, 24],
    "feet": list(range(25, 31)),
}


def read(path):
    lines = open(path).read().splitlines()
    head = lines[0]
    rows = np.array([[float(v) for v in l.split()] for l in lines[1:] if l.strip()])
    m = re.match(r"gmcl 1 name (\S+) frames (\d+) rate (\S+) speed (\S+) cyclic (\d)", head)
    if not m:
        raise SystemExit(f"{path}: not a GMCL header: {head}")
    return m.group(1), rows, float(m.group(3)), float(m.group(4)), int(m.group(5))


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("clip")
    ap.add_argument("--out", required=True)
    ap.add_argument("--name", default=None)
    for g in GROUPS:
        ap.add_argument(f"--{g}", type=float, default=1.0)
    ap.add_argument("--hold", type=float, default=0.0)
    ap.add_argument("--stoop", type=float, default=0.0)
    args = ap.parse_args()

    name, rows, rate, speed, cyclic = read(args.clip)
    out = rows.copy()
    for g, cols in GROUPS.items():
        f = getattr(args, g)
        if f != 1.0:
            mean = out[:, cols].mean(axis=0)
            out[:, cols] = mean + (out[:, cols] - mean) * f
    if args.stoop:
        out[:, 0] -= args.stoop  # abdomen flexion forward is negative X, as the hips
    if args.hold > 0:
        n = max(int(round(args.hold * rate)), 1)
        for k in range(0, len(out), n):
            out[k : k + n] = out[k]
    name = args.name or f"{name}-edit"
    with open(args.out, "w") as f:
        f.write(f"gmcl 1 name {name} frames {len(out)} rate {rate:g} speed {speed:.3f} cyclic {cyclic}\n")
        for r in out:
            f.write(" ".join(f"{v:.4f}" for v in r) + "\n")
    print(f"{len(out)} frames at {rate:g}/s, speed {speed:.2f} m/s -> {args.out}")


if __name__ == "__main__":
    main()
