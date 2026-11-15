#!/bin/bash
# D-175's pictures: a server of this build on PORT with the fall demo (`PLAY_FALL_DEMO`, falls.rs),
# filmed by film.js, made an MP4 by train/runs/carguns/mp4.sh.
#   bash train/runs/falls/scenes.sh PORT NAME HEIGHT [ENV=VALUE ...]
cd "$(dirname "$0")/../../.."
OUT=train/runs/falls/$2
BIN=target/release/play
PORT=$1; HEIGHT=$3; shift 3
rm -rf $OUT $OUT.server.log; mkdir -p $OUT
env PLAY_HORDE=- PLAY_SPIDERS=0 GORYMATTER_STATE= PLAY_FALL_DEMO=${AFTER:-20},$HEIGHT PLAY_START=${START:--20,150} "$@" nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT.server.log 2>&1 &
pid=$!
until grep -qs "listening" $OUT.server.log; do sleep 1; kill -0 $pid || exit 1; done
node train/runs/falls/film.js $PORT $OUT/frames $OUT.server.log
kill $pid; wait $pid 2>/dev/null
grep -E "fall demo|hit the ground|died|starts again" $OUT.server.log | head -20
sh train/runs/carguns/mp4.sh $OUT/frames $OUT.mp4
