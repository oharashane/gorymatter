#!/bin/bash
# D-184's pictures: a server of this build on PORT with the webs demo (`PLAY_WEBS_DEMO`,
# webdemo.rs), filmed by film.js, made an MP4 by train/runs/carguns/mp4.sh.
#   bash train/runs/webs/scenes.sh PORT SCENE [ENV=VALUE ...]   (SCENE: spin, stuck, car, bike, bat)
cd "$(dirname "$0")/../../.."
OUT=train/runs/webs/$2
BIN=target/release/play
PORT=$1; SCENE=$2; shift 2
rm -rf $OUT $OUT.server.log; mkdir -p $OUT
env PLAY_HORDE=- GORYMATTER_STATE= PLAY_WEBS_DEMO=$SCENE,${AFTER:-20} "$@" nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT.server.log 2>&1 &
pid=$!
until grep -qs "listening" $OUT.server.log; do sleep 1; kill -0 $pid || exit 1; done
SCENE=$SCENE node train/runs/webs/film.js $PORT $OUT/frames $OUT.server.log
kill $pid; wait $pid 2>/dev/null
grep -E "webs demo|spun a web|ate a bat|bat died" $OUT.server.log | head -60
sh train/runs/carguns/mp4.sh $OUT/frames $OUT.mp4
