#!/bin/bash
# D-171's pictures: a server of this build on PORT with the crash demo (`PLAY_CRASH_DEMO`, crash.rs),
# filmed by film.js, made an MP4 by train/runs/carguns/mp4.sh.
#   bash train/runs/crash2/scenes.sh PORT NAME KMH wall|bail [ENV=VALUE ...]
cd "$(dirname "$0")/../../.."
OUT=train/runs/crash2/$2
BIN=target/release/play
PORT=$1; KMH=$3; WHAT=$4; shift 4
rm -rf $OUT $OUT.server.log; mkdir -p $OUT
env PLAY_HORDE=- PLAY_SPIDERS=0 GORYMATTER_STATE= PLAY_CRASH_DEMO=${AFTER:-25},$KMH,$WHAT PLAY_START=${START:--20,150} "$@" nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT.server.log 2>&1 &
pid=$!
until grep -qs "listening" $OUT.server.log; do sleep 1; kill -0 $pid || exit 1; done
BAIL=$([ "$WHAT" = bail ] && echo 1 || echo 0) node train/runs/crash2/film.js $PORT $OUT/frames $OUT.server.log
kill $pid; wait $pid 2>/dev/null
grep -E "crash demo|thrown|bailed|died|lies as|sat up" $OUT.server.log | head -40
sh train/runs/carguns/mp4.sh $OUT/frames $OUT.mp4
