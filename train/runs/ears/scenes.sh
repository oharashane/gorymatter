#!/bin/bash
# D-179's picture: a server of this build on PORT with the ears demo (`PLAY_EARS_DEMO`, eyes.rs),
# filmed by film.js, made an MP4 by train/runs/carguns/mp4.sh.
#   bash train/runs/ears/scenes.sh PORT NAME [ENV=VALUE ...]
cd "$(dirname "$0")/../../.."
OUT=train/runs/ears/$2
BIN=target/release/play
PORT=$1; shift 2
rm -rf $OUT $OUT.server.log; mkdir -p $OUT
env PLAY_HORDE=${HORDE:-city-zombie} PLAY_SPIDERS=0 GORYMATTER_STATE= PLAY_EARS_DEMO=${AFTER:-20} PLAY_START=${START:--60,250} "$@" nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT.server.log 2>&1 &
pid=$!
until grep -qs "listening" $OUT.server.log; do sleep 1; kill -0 $pid || exit 1; done
node train/runs/ears/film.js $PORT $OUT/frames $OUT.server.log
kill $pid; wait $pid 2>/dev/null
grep -E "ears demo" $OUT.server.log | head -60
sh train/runs/carguns/mp4.sh $OUT/frames $OUT.mp4
