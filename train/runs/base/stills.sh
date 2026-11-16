#!/bin/bash
# D-189: stills of the robots' base from a server of this build on PORT (8531 unless given):
#   bash train/runs/base/stills.sh PORT NAME "ex,ey,ez,tx,ty,tz" [NAME CAM ...]
# each NAME.png in train/runs/base/. Extra server settings come from the environment (PLAY_*).
cd "$(dirname "$0")/../../.."
OUT=train/runs/base
PORT=${1:-8531}; shift
env PLAY_HORDE=${PLAY_HORDE:--} PLAY_SPIDERS=0 GORYMATTER_STATE= PLAY_START=${START:-100,170} \
  nice -n 19 taskset -c 0-7 target/release/play --bind 127.0.0.1:$PORT > $OUT/server-stills.log 2>&1 &
pid=$!
until grep -qs "listening" $OUT/server-stills.log; do sleep 1; kill -0 $pid 2>/dev/null || { tail -3 $OUT/server-stills.log; exit 1; }; done
args=()
while [ $# -gt 1 ]; do args+=("$OUT/$1.png" "$2"); shift 2; done
SUN=${SUN:-1} timeout 400 node $OUT/still.js $PORT "${args[@]}"
kill $pid; wait $pid 2>/dev/null
grep -E "robots' base|the base:" $OUT/server-stills.log | head -20
