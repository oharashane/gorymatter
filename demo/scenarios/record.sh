#!/bin/bash
# Films in-game scenarios for the lab page's Scenarios section: for each one named, a play
# server of this checkout is started with the scenario's settings, the real game page films it
# (record.js, headless Chromium on the GPU), and the video, its poster and what was measured
# land in demo/scenarios/out/ beside scenarios.json, the list the lab page reads.
#
#     demo/scenarios/record.sh jeep3-wall-30-side     # one
#     demo/scenarios/record.sh all                      # every spec in specs/
#     demo/publish-scenarios.sh                         # then to the lab page
#
# A scenario is one file, specs/<id>.json: its title and one line on what to look at, the
# server's settings (env), the staging (crash: a car the server sends into a wall; spider: you
# walk up to the spider and wait) and the camera. SCENE_PORT picks the port (8131, outside the live builds' 8090 to 8110).
set -e
cd "$(dirname "$0")/../.."
ROOT=$PWD
OUT=demo/scenarios/out
PORT=${SCENE_PORT:-8131}
mkdir -p "$OUT"
cargo build --release -p play >/dev/null 2>&1 || { echo "the play server does not build" >&2; exit 1; }
ids=("$@")
if [ "${ids[0]}" = all ] || [ ${#ids[@]} -eq 0 ]; then
  ids=($(ls demo/scenarios/specs/*.json | xargs -n1 basename | sed 's/\.json$//'))
fi
commit=$(git rev-parse --short HEAD)$(git diff --quiet HEAD -- crates || echo "+")
for id in "${ids[@]}"; do
  spec=demo/scenarios/specs/$id.json
  [ -f "$spec" ] || { echo "no $spec" >&2; exit 1; }
  log=$OUT/$id.server.log
  envs=$(python3 -c 'import json,sys; print(" ".join(f"{k}={v}" for k,v in json.load(open(sys.argv[1])).get("env",{}).items()))' "$spec")
  echo "== $id ($envs)"
  env $envs setsid ./target/release/play --bind 127.0.0.1:$PORT > "$log" 2>&1 < /dev/null &
  srv=$!
  t0=""
  for _ in $(seq 1 600); do
    if grep -q "listening on" "$log" 2>/dev/null; then t0=$(date +%s%3N); break; fi
    timeout 0.1 tail -f /dev/null || true
  done
  [ -n "$t0" ] || { echo "the server never listened" >&2; kill $srv; exit 1; }
  # the spider's place, from the server's own word on it
  spider=$(grep -oE 'a spider at \([^)]*\)' "$log" | head -1 | grep -oE '[-0-9.]+' | paste -sd, -)
  # and the first of the horde's (D-55)
  zombie=$(grep -oE 'a zombie \([^)]*\) at \([^)]*\)' "$log" | head -1 | sed 's/.* at //' | grep -oE '[-0-9.]+' | paste -sd, -)
  run=$OUT/$id.run.json
  python3 - "$spec" "$run" "$spider" "$zombie" <<'PY'
import json, sys
s = json.load(open(sys.argv[1]))
if sys.argv[3]: s["spider_at"] = [float(v) for v in sys.argv[3].split(",")]
if sys.argv[4]: s["zombie_at"] = [float(v) for v in sys.argv[4].split(",")]
json.dump(s, open(sys.argv[2], "w"))
PY
  ok=0
  node demo/scenarios/record.js "$run" "$PORT" "$t0" "$OUT" && ok=1
  kill $srv 2>/dev/null || true
  wait $srv 2>/dev/null || true
  rm -f "$run"
  [ $ok = 1 ] || { echo "recording $id failed" >&2; exit 1; }
  python3 - "$spec" "$OUT/$id.result.json" "$commit" "$log" <<'PY'
import json, re, sys, datetime
s, r = json.load(open(sys.argv[1])), json.load(open(sys.argv[2]))
r.update(recorded=datetime.datetime.now().astimezone().isoformat(timespec="minutes"), commit=sys.argv[3])
# the server's own word on what a crash did (beamcar.rs logs it 4 s after a beam demo)
said = re.findall(r"the beam demo's (\S+) \(car (\d+)\) after 4 s: (.*)", open(sys.argv[4]).read())
if said:
    parts = [f"car {c}: {t}" if len(said) > 1 else t for _, c, t in said]
    r.setdefault("marks", {})["measured"] = "4 s after, by the server's count: " + "; ".join(parts)
json.dump(r, open(sys.argv[2], "w"), indent=1)
PY
done
# the list the page reads: every spec with a video, in the specs' order
python3 - "$OUT" <<'PY'
import json, os, sys, glob
out = sys.argv[1]
items = []
for f in sorted(glob.glob("demo/scenarios/specs/*.json")):
    s = json.load(open(f))
    rf = os.path.join(out, s["id"] + ".result.json")
    if not (os.path.exists(rf) and os.path.exists(os.path.join(out, s["id"] + ".mp4"))):
        continue
    r = json.load(open(rf))
    items.append({"id": s["id"], "order": s.get("order", 99), "title": s["title"], "line": s["line"],
                  "subject": s.get("subject", ""), "video": s["id"] + ".mp4", "poster": s["id"] + ".jpg",
                  "secs": r["secs"], "fps": r["fps_captured"], "bytes": r["bytes"],
                  "measured": r.get("marks", {}).get("measured", ""),
                  "recorded": r.get("recorded", ""), "commit": r.get("commit", "")})
items.sort(key=lambda i: (i["order"], i["id"]))
json.dump({"scenarios": items}, open(os.path.join(out, "scenarios.json"), "w"), indent=1)
print(f"{len(items)} scenarios in {out}/scenarios.json")
PY
