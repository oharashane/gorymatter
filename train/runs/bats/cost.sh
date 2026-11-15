#!/bin/bash
# D-181's page measure: the page's frame time looking at a lamp the bats circle (a server with the
# bats' lamps demo) against the same view on a server without bats (`PLAY_BATS=0`).
#   bash train/runs/bats/cost.sh PORT
cd "$(dirname "$0")/../../.."
BIN=target/release/play
PORT=$1
OUT=train/runs/bats/cost
mkdir -p $OUT
run() {
  local name=$1; shift
  env PLAY_HORDE=- PLAY_SPIDERS=0 GORYMATTER_STATE= PLAY_START=${START:-55,240} "$@" nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/$name.server.log 2>&1 &
  local pid=$!
  until grep -qs "listening" $OUT/$name.server.log; do sleep 1; kill -0 $pid || return 1; done
  node train/runs/bats/cost.js $PORT $OUT/$name.server.log | tee $OUT/$name.txt
  kill $pid; wait $pid 2>/dev/null
}
run bats PLAY_BATS_DEMO=lamps,2
grep -E "bats demo" $OUT/bats.server.log | tail -3
LAMP=$(grep -m1 "^lamp " $OUT/bats.txt | cut -d' ' -f2)
LAMP=$LAMP run none PLAY_BATS=0
