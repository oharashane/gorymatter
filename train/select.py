#!/usr/bin/env python3
"""Pick a policy from a run's snapshots on both of the lab's measures.

    train/.venv/bin/python train/select.py train/runs/stand-b [stand|climb|walk]

Runs `lab policy` on every `.gmpl` in the directory and prints, per file, the largest shove
survived on the ladder and how many of twenty fresh episodes stood the full ten seconds. The
ladder alone picks a lucky policy (one sequence of seven shoves); the fresh episodes alone say
nothing against the hand-written controller. Sorted by episodes, then the ladder. A climb
sorts by climbs, then episodes; a walk by episodes on their feet, then the pose error against
the clip, then how near the ten seconds' distance is to the clip's own (10 m at 1 m/s): the
walk's task is the clip's speed, not the furthest, and the look is the pose. A snapshot that
covers less than half the clip's distance ranks below every one that does, whatever its pose
error (the ogre's first hour: the lowest pose error stood still, the last snapshot walked)
"""

import glob
import os
import re
import subprocess

# The distance a walk should cover in its ten seconds: the clip's speed times ten.
WANTED = 10.0
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LAB_BIN = os.path.join(ROOT, "target", "release", "lab")


def measure(path, task):
    out = subprocess.run([LAB_BIN, "policy", path, task], capture_output=True, text=True, timeout=900).stdout
    ladder = re.search(r"largest shove survived: (-?\d+)", out)
    still = re.search(r"stillness, unshoved: joints ([\d.]+) rad/s", out)
    climbed = re.search(r"climbed (\d+) of 20", out)
    fresh = re.search(r"(\d+) (?:of 20 )?(?:stood|stayed up) the full 10 s, mean ([\d.]+) s", out)
    walked = re.search(r"mean (-?[\d.]+) m forward", out)
    steer = re.search(r"speed off the command by ([\d.]+) m/s, facing off by ([\d.]+) rad", out)
    getup = re.search(r"(\d+) of 20 got to their feet, mean ([\d.]+) s to stand", out)
    crawled = re.search(r"(-?[\d.]+) m toward \+Z", out)
    paid = re.search(r"paid (-?[\d.]+) a decision", out)
    wanted = re.search(r"tracking .*?([\d.]+) m/s\)", out)
    global WANTED
    WANTED = float(wanted.group(1)) * 10.0 if wanted else 10.0
    pose = re.search(r"pose error against the clip: ([\d.]+) rad", out)
    if task == "walk":
        first = float(walked.group(1)) if walked else None
    elif task == "crawl":
        # Crawling: what the training was paid (under the same LAB_CRAWL_* knobs), then
        # the distance.
        first = (float(paid.group(1)), float(crawled.group(1))) if paid and crawled else None
    elif task == "steer":
        # The steer task's first number: the speed error plus the facing error, as one.
        first = round(float(steer.group(1)) + 0.5 * float(steer.group(2)), 3) if steer else None
    elif task == "getup":
        # Getting up: how many stood, then the quickest (the seconds negated, so more is better).
        first = (int(getup.group(1)), -float(getup.group(2))) if getup else None
    else:
        first = int(climbed.group(1)) if climbed else (int(ladder.group(1)) if ladder else None)
    return (
        first,
        int(fresh.group(1)) if fresh else None,
        float(fresh.group(2)) if fresh else None,
        float(still.group(1)) if still else None,
        float(pose.group(1)) if pose else None,
    )


def main():
    run_dir = sys.argv[1] if len(sys.argv) > 1 else "."
    task = sys.argv[2] if len(sys.argv) > 2 else "stand"
    first_name = {"stand": "ladder", "climb": "climbed", "walk": "metres", "steer": "off", "getup": "stood", "crawl": "paid, metres"}.get(task, "first")
    files = sorted(glob.glob(os.path.join(run_dir, "*.gmpl")))
    rows = []
    for f in files:
        first, full, mean, still, pose = measure(f, task)
        # Standing: fresh episodes first, the ladder second, the calmest joints third.
        # Climbing: climbs first. Walking: on their feet first, then the pose, then the
        # distance nearest the clip's own.
        if task == "stand":
            key = (full or 0, first or -1, -(still or 99.0))
        elif task == "steer":
            # On their feet, then the least off the command (speed error plus half the
            # facing error), then the pose.
            key = (full or 0, -(first if first is not None else 99.0), -(pose or 9.0))
        elif task == "getup":
            # Most on their feet, then the quickest, then the most still up at the end.
            key = (first if first is not None else (-1, 0.0), full or 0, -(pose or 9.0))
        elif task == "walk":
            # A snapshot that covers less than half the clip's distance shuffles or stands,
            # whatever its pose error: the walkers rank above it.
            went = first if first is not None else -99.0
            key = (full or 0, int(went >= 0.5 * WANTED), -(pose or 9.0), -abs(went - WANTED))
        elif task == "crawl":
            # The best paid: with no knobs that is the furthest toward +Z up to the crawl's
            # speed; face down, slow and calm when those were asked for.
            key = first if first is not None else (-99.0, -99.0)
        else:
            key = (first or -1, full or 0)
        rows.append((key, mean or 0.0, os.path.basename(f), first, full, still, pose))
    def line(name, first, full, mean, still, pose):
        return (
            f"{name:>16}  {first_name} {first!s:>5}  fresh {full!s:>2}/20  mean {mean!s:>5} s"
            + (f"  joints {still:.2f} rad/s" if still is not None else "")
            + (f"  pose {pose:.3f} rad" if pose is not None else "")
        )
    for key, mean, name, first, full, still, pose in rows:
        print(line(name, first, full, mean, still, pose), flush=True)
    rows.sort(reverse=True)
    order = {
        "stand": "fresh episodes, then ladder, then stillness",
        "climb": "climbs, then fresh episodes",
        "walk": "on their feet, then at least half the clip's distance, then pose error, then distance nearest the clip's",
        "steer": "on their feet, then least off the command (speed error + half the facing error), then pose error",
        "getup": "most on their feet, then quickest to stand, then most up at the end",
        "crawl": "the best paid, then the furthest toward +Z in 10 s",
    }.get(task, "")
    print(f"\nbest ({order}):")
    for key, mean, name, first, full, still, pose in rows[:6]:
        print("  " + line(name, first, full, round(mean, 1), still, pose))


if __name__ == "__main__":
    main()
