#!/bin/bash
# D-188's fourth addition: the engine's temperature dial from the driver's seat (dash.js), the sedan
# in neutral with W held (fire's demo `petrol`), at night: train/runs/fire/dash/dash-NNs.png.
#   bash train/runs/fire/dash.sh PORT [ENV=VALUE ...]
cd "$(dirname "$0")/../../.."
OUT=train/runs/fire/dash
BIN=target/release/play
PORT=$1; shift
mkdir -p $OUT
env PLAY_HORDE=- PLAY_SPIDERS=0 GORYMATTER_STATE= PLAY_START=${START:--20,150} PLAY_FIRE_DEMO=petrol PLAY_FIRE_DEMO_AT=${AT:-8} "$@" nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT.server.log 2>&1 &
pid=$!
until grep -qs "listening" $OUT.server.log; do sleep 1; kill -0 $pid || exit 1; done
node train/runs/fire/dash.js $PORT $OUT $OUT.server.log
kill $pid; wait $pid 2>/dev/null
grep -E "fire demo: petrol:|W let go|smokes|overheated|caught" $OUT.server.log | head -20
