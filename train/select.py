#!/usr/bin/env python3
"""Pick a policy from a run's snapshots on both of the lab's measures.

    train/.venv/bin/python train/select.py train/runs/stand-b [stand|climb]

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


def measure(path, task):
    out = subprocess.run([LAB_BIN, "policy", path, task], capture_output=True, text=True, timeout=900).stdout
    ladder = re.search(r"largest shove survived: (-?\d+)", out)
    still = re.search(r"stillness, unshoved: joints ([\d.]+) rad/s", out)
    climbed = re.search(r"climbed (\d+) of 20", out)
    fresh = re.search(r"(\d+) (?:of 20 )?stood the full 10 s, mean ([\d.]+) s", out)
    first = int(climbed.group(1)) if climbed else (int(ladder.group(1)) if ladder else None)
    return (
        first,
        int(fresh.group(1)) if fresh else None,
        float(fresh.group(2)) if fresh else None,
        float(still.group(1)) if still else None,
    )


def main():
    run_dir = sys.argv[1] if len(sys.argv) > 1 else "."
    task = sys.argv[2] if len(sys.argv) > 2 else "stand"
    first_name = "ladder" if task == "stand" else "climbed"
    files = sorted(glob.glob(os.path.join(run_dir, "*.gmpl")))
    rows = []
    for f in files:
        first, full, mean, still = measure(f, task)
        # Standing: fresh episodes first, the ladder second, the calmest joints third.
        # Climbing: climbs first.
        key = (full or 0, first or -1, -(still or 99.0)) if task == "stand" else (first or -1, full or 0)
        rows.append((key, mean or 0.0, os.path.basename(f), first, full, still))
        print(
            f"{os.path.basename(f):>16}  {first_name} {first!s:>4}  fresh {full!s:>2}/20  mean {mean!s:>5} s"
            + (f"  joints {still:.2f} rad/s" if still is not None else ""),
            flush=True,
        )
    rows.sort(reverse=True)
    print(f"\nbest ({'fresh episodes, then ladder, then stillness' if task == 'stand' else 'climbs, then fresh episodes'}):")
    for key, mean, name, first, full, still in rows[:6]:
        print(
            f"  {name:>16}  {first_name} {first!s:>4}  fresh {full!s:>2}/20  mean {mean:4.1f} s"
            + (f"  joints {still:.2f} rad/s" if still is not None else "")
        )


if __name__ == "__main__":
    main()
