#!/bin/bash
# D-202 step two's pictures: the roll, old (no cage) and new (PLAY_CAGE=1), filmed from outside.
#   bash train/runs/softcar2/roll.sh PORT NAME [ENV=VALUE ...]   (VIEW=low|top)
cd "$(dirname "$0")/../../.."
OUT=train/runs/softcar2/$2
BIN=target/release/play
PORT=$1; shift 2
rm -rf $OUT $OUT.server.log; mkdir -p $OUT
env PLAY_WAND=1 PLAY_HORDE=- PLAY_SPIDERS=0 GORYMATTER_STATE= PLAY_PRY_DEMO=1 PLAY_PRY_ROLL=${ROLL:-0,5,13.4} PLAY_START=${START:--20,150} "$@" nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT.server.log 2>&1 &
pid=$!
until grep -qs "listening" $OUT.server.log; do sleep 1; kill -0 $pid || exit 1; done
node train/runs/softcar2/roll.js $PORT $OUT/frames
kill $pid; wait $pid 2>/dev/null
grep -E "pry demo" $OUT.server.log | head -5
sh train/runs/carguns/mp4.sh $OUT/frames $OUT.mp4
