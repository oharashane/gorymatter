#!/bin/bash
# D-183's pictures: for each walk, a server of this build on PORT (8530 unless given) with one robot
# of that walk on a downtown street (`PLAY_ROBOT_DEMO`, `trooper.rs`: up the road, a quarter turn to
# the kerb and up it, a quarter turn along the sidewalk), filmed from its side and from its front at
# once by film.js, each made an MP4 by train/runs/robot/encode.sh: train/runs/robots/<walk>-<view>.mp4.
#   bash train/runs/robots/scenes.sh [PORT [WALK ...]]
# TAG=getup PLAY_ROBOT_RISE=1 PLAY_ROBOT_KNOCK=3 ...: the films named <walk>-<TAG>-<view>.mp4 (the
# get-up's: shoved over forward 3 s after it sets off, getting up).
cd "$(dirname "$0")/../../.."
OUT=train/runs/robots
BIN=target/release/play
PORT=${1:-8530}; [ $# -gt 0 ] && shift
WALKS=${*:-march glide stomp cautious patrol}
for w in $WALKS; do
  rm -rf $OUT/frames-$w-side $OUT/frames-$w-front
  # (the filming pages' own players well away, out of the picture)
  env PLAY_HORDE=- PLAY_SPIDERS=0 GORYMATTER_STATE= PLAY_START=${START:--20,60} PLAY_ROBOT_DEMO=1 PLAY_ROBOT_STYLES=$w PLAY_ROBOT_WAIT=${WAIT:-6} \
    nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/server-$w.log 2>&1 &
  pid=$!
  until grep -qs "listening" $OUT/server-$w.log; do sleep 1; kill -0 $pid || exit 1; done
  SUN=1 VIEW=side DIST=${DIST:-2.9} UP=${UP:-0.25} DUR=${DUR:-30} node $OUT/film.js $PORT $OUT/frames-$w-side > $OUT/film-$w-side.log 2>&1 &
  a=$!
  SUN=1 VIEW=front DIST=${DIST:-2.9} UP=${UP:-0.25} DUR=${DUR:-30} node $OUT/film.js $PORT $OUT/frames-$w-front > $OUT/film-$w-front.log 2>&1 &
  b=$!
  wait $a $b
  kill $pid; wait $pid 2>/dev/null
  grep -E "robot" $OUT/server-$w.log | head -20
  for v in side front; do
    tail -2 $OUT/film-$w-$v.log
    sh train/runs/robot/encode.sh $PWD/$OUT/frames-$w-$v $PWD/$OUT/$w${TAG:+-$TAG}-$v.mp4
  done
done
