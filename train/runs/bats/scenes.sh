#!/bin/bash
# D-181's pictures: a server of this build on PORT with the bats' demo (`PLAY_BATS_DEMO`, bats.rs),
# filmed by film.js, made an MP4 by train/runs/carguns/mp4.sh.
#   bash train/runs/bats/scenes.sh PORT dusk|lamps|car [ENV=VALUE ...]
cd "$(dirname "$0")/../../.."
WHAT=$2
OUT=train/runs/bats/$WHAT
BIN=target/release/play
PORT=$1; shift 2
case $WHAT in
  dusk) START=${START:-10,240} ;;
  lamps) START=${START:-55,240} ;;
  car) START=${START:-0,-40} ;;
  burst) START=${START:--60,282} ;;
esac
rm -rf $OUT $OUT.server.log; mkdir -p $OUT
env PLAY_HORDE=- PLAY_SPIDERS=0 GORYMATTER_STATE= PLAY_BATS_DEMO=$WHAT,${AFTER:-25} PLAY_START=$START "$@" nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT.server.log 2>&1 &
pid=$!
until grep -qs "listening" $OUT.server.log; do sleep 1; kill -0 $pid || exit 1; done
node train/runs/bats/film.js $PORT $OUT/frames $OUT.server.log $WHAT
kill $pid; wait $pid 2>/dev/null
grep -E "bats|bat died" $OUT.server.log | head -20
sh train/runs/carguns/mp4.sh $OUT/frames $OUT.mp4
