#!/bin/bash
# Publishes the filmed scenarios (demo/scenarios/record.sh) to the darkoak lab page's
# Scenarios section: the list and each one's video and poster go to darkoak's data directory
# for the gmgof room, which serves them at /gmgof/lab/ on the tailnet. Files no longer in the
# list are removed there. No restart is needed.
#
#     demo/scenarios/record.sh all && demo/publish-scenarios.sh
#
# From a worktree that has filmed only its own: `--add` puts this checkout's scenarios on the
# page beside what is there, never removing or rewriting one already listed (an id already on
# the page is left as it is and named).
#
#     demo/publish-scenarios.sh --add
set -e
cd "$(dirname "$0")/.."
SRC=demo/scenarios/out
DST=${DARKOAK_DATA:-$HOME/Desktop/darkoak/data}/gmgof/lab
[ -f "$SRC/scenarios.json" ] || { echo "no $SRC/scenarios.json: run demo/scenarios/record.sh first" >&2; exit 1; }
mkdir -p "$DST/scenarios"
if [ "$1" = "--add" ]; then
python3 - "$SRC" "$DST" <<'PY'
import json, os, shutil, sys
src, dst = sys.argv[1], sys.argv[2]
mine = json.load(open(os.path.join(src, "scenarios.json")))["scenarios"]
path = os.path.join(dst, "scenarios.json")
there = json.load(open(path))["scenarios"] if os.path.exists(path) else []
have = {s["id"] for s in there}
added = []
for s in mine:
    if s["id"] in have:
        print(f"already on the page, left as it is: {s['id']}")
        continue
    for f in (s["video"], s["poster"]):
        shutil.copy2(os.path.join(src, f), os.path.join(dst, "scenarios", f))
    there.append(s)
    added.append(s["id"])
there.sort(key=lambda i: (i.get("order", 99), i["id"]))
# (the list last, so the page never names a file not yet there)
tmp = path + ".tmp"
json.dump({"scenarios": there}, open(tmp, "w"), indent=1)
os.replace(tmp, path)
print(f"added {len(added)} scenarios ({', '.join(added) or 'none'}); {len(there)} on the page")
PY
exit 0
fi
python3 - "$SRC" "$DST" <<'PY'
import json, os, shutil, sys
src, dst = sys.argv[1], sys.argv[2]
m = json.load(open(os.path.join(src, "scenarios.json")))
files = set()
for s in m["scenarios"]:
    files |= {s["video"], s["poster"]}
for f in sorted(files):
    shutil.copy2(os.path.join(src, f), os.path.join(dst, "scenarios", f))
for f in os.listdir(os.path.join(dst, "scenarios")):
    if f not in files:
        os.remove(os.path.join(dst, "scenarios", f))
# (the list last, so the page never names a file not yet there)
shutil.copy2(os.path.join(src, "scenarios.json"), os.path.join(dst, "scenarios.json"))
total = sum(os.path.getsize(os.path.join(dst, "scenarios", f)) for f in files)
print(f"published {len(m['scenarios'])} scenarios, {total / 1e6:.1f} MB, to {dst}")
PY
