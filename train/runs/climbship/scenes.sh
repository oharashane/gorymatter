#!/bin/bash
# D-187's second addition's film: a server of this build on PORT with the spider demo (`PLAY_SPIDER_DEMO`,
# spiderdemo.rs), filmed by film.js, made an MP4 by train/runs/carguns/mp4.sh.
#   bash train/runs/climbship/scenes.sh PORT SCENE [ENV=VALUE ...]   (SCENE: climbtown; PHONE=1 a phone's screen)
cd "$(dirname "$0")/../../.."
OUT=train/runs/climbship/$2
BIN=target/release/play
PORT=$1; NAME=$2; shift 2
SCENE=${NAME%%-*}
DEMO=$SCENE,${AFTER:-20}
rm -rf $OUT $OUT.server.log; mkdir -p $OUT
env PLAY_HORDE=- PLAY_SPIDERS=1 GORYMATTER_STATE= PLAY_SPIDER_DEMO=$DEMO "$@" nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT.server.log 2>&1 &
pid=$!
until grep -qs "listening" $OUT.server.log; do sleep 1; kill -0 $pid || exit 1; done
SCENE=$SCENE node train/runs/spiders4/film.js $PORT $OUT/frames $OUT.server.log
kill $pid; wait $pid 2>/dev/null
grep -E "spider demo|got onto|could not|on the wall|stood up" $OUT.server.log | head -60
sh train/runs/carguns/mp4.sh $OUT/frames $OUT.mp4
