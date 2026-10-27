#!/usr/bin/env python3
"""Rewrites a version 2 GMPL policy as version 3 with the clip it was trained on and its
correction share, for runs made before the trainer wrote those in:

    train/.venv/bin/python train/stamp.py train/runs/walk-human-a/*.gmpl --motion clips/walk-07_01.gmcl --share 0.5
"""
import argparse
import struct


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("files", nargs="+")
    ap.add_argument("--motion", default="")
    ap.add_argument("--share", type=float, default=0.5)
    args = ap.parse_args()
    for path in args.files:
        b = open(path, "rb").read()
        magic, version = b[:4], struct.unpack("<I", b[4:8])[0]
        if magic != b"GMPL" or version != 2:
            print(f"{path}: version {version}, left alone")
            continue
        head = b[8:24]  # obs, act, repeat, mode
        name = args.motion.encode()
        out = b"GMPL" + struct.pack("<I", 3) + head + struct.pack("<fI", args.share, len(name)) + name + b[24:]
        open(path, "wb").write(out)
        print(f"{path}: version 3, {args.motion or 'the task\'s clip'}, share {args.share}")


if __name__ == "__main__":
    main()
