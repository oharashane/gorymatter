#!/usr/bin/env python3
"""D-201's baseline in a table: each kind of piece by each vehicle, from what `learndrive_baseline`
wrote (train/runs/learndrive/baseline-*.json), merged into baseline.json for sheet.py.

    python3 train/runs/learndrive/summary.py [DIR]

A run counts as passed when it finished its piece cleanly: over the finish line (a lane, a turn,
going round, a slide), stopped short of the closed road, parked within 1.5 m along and 0.6 m across
of its stop, turned round (facing back in the lane back, going on along it); never a hit, a roll
or a stand. Speeds in mph; lane error in metres from the driver's
own lane line.
"""

import json
import os
import sys

DIR = sys.argv[1] if len(sys.argv) > 1 else os.path.dirname(os.path.abspath(__file__))
# (`learned`: the learned driver's runs, `learned-*.json`, D-201's phase 2)
PREFIX = sys.argv[2] if len(sys.argv) > 2 else "baseline"
VEHICLES = ["sedan", "bus", "cab", "trash"]
KINDS = ["lane", "turn", "round", "stop", "kerb", "uturn", "slide"]
PASS = {"done", "stopped", "parked", "turned"}

runs, pieces, ms = [], None, {}
for v in VEHICLES:
    f = os.path.join(DIR, f"{PREFIX}-{v}.json")
    if not os.path.exists(f):
        continue
    d = json.load(open(f))
    pieces = d["pieces"]
    runs += d["runs"]
    ms[v] = d.get("ms_a_step")
json.dump({"pieces": pieces, "runs": runs, "ms": ms}, open(os.path.join(DIR, f"{PREFIX}.json"), "w"))
kind_of = {p["name"]: p["kind"] for p in pieces}


def cell(rs):
    if not rs:
        return "-"
    ok = sum(r["result"]["outcome"] in PASS for r in rs)
    hits = sum(r["result"]["outcome"] in ("hit", "rolled") for r in rs)
    kerb = sum(r["result"]["kerb_hits"] for r in rs)
    mph = sum(r["result"]["mph"] for r in rs) / len(rs)
    lane = sum(r["result"]["lane_rms"] for r in rs) / len(rs)
    return f"{ok}/{len(rs)} ok, {hits} hit, {kerb} kerb, {mph:.0f} mph, lane {lane:.2f} m"


print("kind   | " + " | ".join(VEHICLES))
for k in KINDS:
    row = [cell([r for r in runs if r["vehicle"] == v and kind_of[r["piece"]] == k]) for v in VEHICLES]
    print(f"{k:6} | " + " | ".join(row))
print("all    | " + " | ".join(cell([r for r in runs if r["vehicle"] == v]) for v in VEHICLES))
outcomes = {}
for r in runs:
    outcomes.setdefault(r["result"]["outcome"], 0)
    outcomes[r["result"]["outcome"]] += 1
print("outcomes:", outcomes)
print("ms a step (the town's game):", {k: round(v, 2) for k, v in ms.items() if v})
