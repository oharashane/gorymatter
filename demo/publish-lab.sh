#!/bin/bash
# Publishes the recorded demo to the darkoak lab page (D-13): the manifest and the binary
# replays go to darkoak's data directory for the gmgof room, which serves them at
# /gmgof/lab/ on the tailnet. Replays no longer in the manifest are removed there.
#
#     demo/publish-lab.sh            # after `lab demo`
set -e
cd "$(dirname "$0")/.."
SRC=demo/replays
DST=${DARKOAK_DATA:-$HOME/Desktop/darkoak/data}/gmgof/lab
[ -f "$SRC/manifest.json" ] || { echo "no $SRC/manifest.json: run \`lab demo\` first" >&2; exit 1; }
mkdir -p "$DST/replays"
python3 - "$SRC" "$DST" <<'EOF'
import json, os, shutil, sys
src, dst = sys.argv[1], sys.argv[2]
m = json.load(open(os.path.join(src, "manifest.json")))
files = {s["file"] for s in m["scenes"]}
for f in sorted(files):
    shutil.copy2(os.path.join(src, f), os.path.join(dst, "replays", f))
for f in os.listdir(os.path.join(dst, "replays")):
    if f not in files:
        os.remove(os.path.join(dst, "replays", f))
shutil.copy2(os.path.join(src, "manifest.json"), os.path.join(dst, "manifest.json"))
total = sum(os.path.getsize(os.path.join(dst, "replays", f)) for f in files)
print(f"published {len(files)} scenes, {total / 1e6:.1f} MB, to {dst}")
EOF
