#!/bin/bash
# D-180's pictures of a layout (the avenue unless LAYOUT is given): a server of this build on PORT
# (8496 unless given), nobody about, the sun pinned, the town as that layout on day 0; stills.js
# takes it from the street; the overheads of days 0, 7 and 14 by train/runs/city/overhead.sh,
# copied here. TURN=1..3 turns the town inside the ring (D-180's stage 4b).
#   bash train/runs/city2/scenes.sh [PORT]
cd "$(dirname "$0")/../../.."
OUT=train/runs/city2
BIN=target/release/play
PORT=${1:-8496}
LAYOUT=${LAYOUT:-avenue}
TURN=${TURN:-0}
env PLAY_HORDE=- PLAY_SPIDERS=0 GORYMATTER_STATE= PLAY_TOWN_DAY=0 PLAY_TOWN_LAYOUT=$LAYOUT PLAY_TOWN_TURN=$TURN nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/server.log 2>&1 &
pid=$!
until grep -qs "listening" $OUT/server.log; do sleep 1; kill -0 $pid || exit 1; done
LAYOUT=$LAYOUT node $OUT/stills.js $PORT $OUT
kill $pid; wait $pid 2>/dev/null
TOWN_LAYOUT=$LAYOUT sh train/runs/city/overhead.sh
for d in 00 07 14; do cp train/runs/city/overhead-$LAYOUT-day$d.png $OUT/; done
ls -1 $OUT/*.png
