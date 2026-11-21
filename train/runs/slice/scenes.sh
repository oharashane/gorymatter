#!/bin/bash
# The sword's plane's pictures: a server of this build on PORT with the slice demo
# (`PLAY_SLICE_DEMO`, slicedemo.rs), filmed by film.js, made an MP4 by train/runs/carguns/mp4.sh.
#   bash train/runs/slice/scenes.sh PORT SCENE [ENV=VALUE ...]   (SCENE: forearm, head, torso, thigh, half)
cd "$(dirname "$0")/../../.."
OUT=train/runs/slice/$2
BIN=target/release/play
PORT=$1; SCENE=$2; shift 2
rm -rf $OUT $OUT.server.log; mkdir -p $OUT
env PLAY_HORDE=- GORYMATTER_STATE= PLAY_SLICE_DEMO=$SCENE,${AFTER:-20} "$@" nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT.server.log 2>&1 &
pid=$!
until grep -qs "listening" $OUT.server.log; do sleep 1; kill -0 $pid || exit 1; done
STILLS=1 node train/runs/slice/film.js $PORT $OUT/frames $OUT.server.log $SCENE
kill $pid; wait $pid 2>/dev/null
grep -E "slice demo|zombie lost|crawls|lies" $OUT.server.log | head -40
sh train/runs/carguns/mp4.sh $OUT/frames $OUT.mp4
