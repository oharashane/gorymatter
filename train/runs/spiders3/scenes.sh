#!/bin/bash
# D-187's pictures: a server of this build on PORT with the spider demo (`PLAY_SPIDER_DEMO`,
# spiderdemo.rs), filmed by film.js, made an MP4 by train/runs/carguns/mp4.sh.
#   bash train/runs/spiders3/scenes.sh PORT SCENE [ENV=VALUE ...]   (SCENE: bite, eyes, eyes-day, sedan, climb)
cd "$(dirname "$0")/../../.."
OUT=train/runs/spiders3/$2
BIN=target/release/play
PORT=$1; NAME=$2; shift 2
SCENE=${NAME%%-*}
DEMO=$SCENE,${AFTER:-20}
[ "$NAME" = "eyes-day" ] && DEMO=$SCENE,${AFTER:-20},day
rm -rf $OUT $OUT.server.log; mkdir -p $OUT
env PLAY_HORDE=- PLAY_SPIDERS=1 GORYMATTER_STATE= PLAY_SPIDER_DEMO=$DEMO "$@" nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT.server.log 2>&1 &
pid=$!
until grep -qs "listening" $OUT.server.log; do sleep 1; kill -0 $pid || exit 1; done
SCENE=$SCENE node train/runs/spiders3/film.js $PORT $OUT/frames $OUT.server.log
kill $pid; wait $pid 2>/dev/null
grep -E "spider demo|berserk|bit player|ripped|gave up|gripped|got onto|could not" $OUT.server.log | head -40
sh train/runs/carguns/mp4.sh $OUT/frames $OUT.mp4
