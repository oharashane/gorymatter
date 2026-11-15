#!/bin/bash
# D-180's pictures: a server of this build on PORT (8496 unless given), nobody about, the sun pinned;
# stills.js takes the bent streets from the street; the overheads of days 0, 7 and 14 by
# train/runs/city/overhead.sh, copied here.
#   bash train/runs/city2/scenes.sh [PORT]
cd "$(dirname "$0")/../../.."
OUT=train/runs/city2
BIN=target/release/play
PORT=${1:-8496}
env PLAY_HORDE=- PLAY_SPIDERS=0 GORYMATTER_STATE= PLAY_TOWN_DAY=0 nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/server.log 2>&1 &
pid=$!
until grep -qs "listening" $OUT/server.log; do sleep 1; kill -0 $pid || exit 1; done
node $OUT/stills.js $PORT $OUT
kill $pid; wait $pid 2>/dev/null
sh train/runs/city/overhead.sh
for d in 00 07 14; do cp train/runs/city/overhead-day$d.png $OUT/overhead-day$d.png; done
ls -1 $OUT/*.png
