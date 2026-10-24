#!/usr/bin/env python3
"""Pick a policy from a run's snapshots on both of the lab's measures.

    train/.venv/bin/python train/select.py train/runs/stand-b

Runs `lab policy` on every `.gmpl` in the directory and prints, per file, the largest shove
survived on the ladder and how many of twenty fresh episodes stood the full ten seconds. The
ladder alone picks a lucky policy (one sequence of seven shoves); the fresh episodes alone say
nothing against the hand-written controller. Sorted by episodes, then the ladder.
"""

import glob
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LAB_BIN = os.path.join(ROOT, "target", "release", "lab")


def measure(path):
    out = subprocess.run([LAB_BIN, "policy", path], capture_output=True, text=True, timeout=900).stdout
    ladder = re.search(r"largest shove survived: (-?\d+)", out)
    fresh = re.search(r"(\d+) of 20 stood the full 10 s, mean ([\d.]+) s", out)
    return (
        int(ladder.group(1)) if ladder else None,
        int(fresh.group(1)) if fresh else None,
        float(fresh.group(2)) if fresh else None,
    )


def main():
    run_dir = sys.argv[1] if len(sys.argv) > 1 else "."
    files = sorted(glob.glob(os.path.join(run_dir, "*.gmpl")))
    rows = []
    for f in files:
        ladder, full, mean = measure(f)
        rows.append((full or 0, ladder or -1, mean or 0.0, os.path.basename(f)))
        print(f"{os.path.basename(f):>16}  ladder {ladder!s:>4} N·s  fresh {full!s:>2}/20  mean {mean!s:>5} s", flush=True)
    rows.sort(reverse=True)
    print("\nbest by fresh episodes, then ladder:")
    for full, ladder, mean, name in rows[:5]:
        print(f"  {name:>16}  fresh {full:2d}/20  ladder {ladder:4d} N·s  mean {mean:4.1f} s")


if __name__ == "__main__":
    main()
