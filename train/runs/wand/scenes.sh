#!/bin/bash
# D-169's pictures: a server of this build on PORT (8490 unless given) with the player started at the
# wand machine by the hospital, filmed by film.js: stills, then (FRAMES=1) the frames of getting a
# wand, made an MP4 by train/runs/carguns/mp4.sh.
#   bash train/runs/wand/scenes.sh [PORT]
cd "$(dirname "$0")/../../.."
OUT=train/runs/wand
BIN=target/release/play
PORT=${1:-8490}
run() { # name [env...]
  local name=$1; shift
  rm -f $OUT/$name-server.log
  env PLAY_HORDE=- PLAY_SPIDERS=0 GORYMATTER_STATE= PLAY_START=${START:-1.9,162.9} "$@" nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/$name-server.log 2>&1 &
  local pid=$!
  until grep -qs "listening" $OUT/$name-server.log; do sleep 1; kill -0 $pid || return; done
  node $OUT/film.js $PORT $OUT/$name
  kill $pid; wait $pid 2>/dev/null
  grep -E "wand|machine|sword" $OUT/$name-server.log | head -20
}
START=-2.5,161.5 run stills
if [ "${FRAMES:-1}" = 1 ]; then
  rm -rf $OUT/frames
  START=-2.5,161.5 FRAMES=1 run frames
  sh train/runs/carguns/mp4.sh $OUT/frames $OUT/wand-machine.mp4
fi
