#!/usr/bin/env python3
"""Rewrites a version 2 or 3 GMPL policy as version 4 with the clip it was trained on, its
correction share and its body, for runs made before the trainer wrote those in:

    train/.venv/bin/python train/stamp.py train/runs/walk-human-a/*.gmpl --motion clips/walk-07_01.gmcl --share 0.5
    train/.venv/bin/python train/stamp.py policies/capsule/*.gmpl --keep --body ""

`--keep` keeps a version 3 file's clip and share and only adds the body.
"""
import argparse
import struct


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("files", nargs="+")
    ap.add_argument("--motion", default="")
    ap.add_argument("--share", type=float, default=0.5)
    ap.add_argument("--body", default="")
    ap.add_argument("--keep", action="store_true", help="keep a version 3 file's clip and share")
    args = ap.parse_args()
    for path in args.files:
        b = open(path, "rb").read()
        magic, version = b[:4], struct.unpack("<I", b[4:8])[0]
        if magic != b"GMPL" or version not in (2, 3):
            print(f"{path}: version {version}, left alone")
            continue
        head = b[8:24]  # obs, act, repeat, mode
        rest = b[24:]
        share, motion = args.share, args.motion
        if version == 3:
            share3, n = struct.unpack("<fI", rest[:8])
            motion3, rest = rest[8:8 + n].decode(), rest[8 + n:]
            if args.keep:
                share, motion = share3, motion3
        name = motion.encode()
        body = args.body.encode()
        out = (b"GMPL" + struct.pack("<I", 4) + head + struct.pack("<fI", share, len(name)) + name
               + struct.pack("<I", len(body)) + body + rest)
        open(path, "wb").write(out)
        print(f"{path}: version 4, {motion or 'the task\'s clip'}, share {share}, body {args.body or 'capsule'}")


if __name__ == "__main__":
    main()
