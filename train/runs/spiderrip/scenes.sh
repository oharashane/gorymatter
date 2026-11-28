#!/bin/bash
# D-208's pictures: a server of this build on PORT with the spider demo's `door` scene
# (`PLAY_SPIDER_DEMO`, spiderdemo.rs: a stopped car with someone at its wheel, the spider walking
# up to it), filmed by film.js on a phone's screen, made an MP4 by train/runs/carguns/mp4.sh and a
# contact sheet of twelve frames.
#   bash train/runs/spiderrip/scenes.sh PORT NAME [ENV=VALUE ...]   (NAME: door, door-<anything>)
cd "$(dirname "$0")/../../.."
OUT=train/runs/spiderrip/$2
BIN=target/release/play
PORT=$1; NAME=$2; shift 2
SCENE=${NAME%%-*}
DEMO=$SCENE,${AFTER:-20}
rm -rf $OUT $OUT.server.log; mkdir -p $OUT
systemd-run --user --scope -q -p MemoryMax=16G -p MemorySwapMax=0 env PLAY_HORDE=- PLAY_SPIDERS=1 GORYMATTER_STATE= PLAY_SPIDER_DEMO=$DEMO "$@" nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT.server.log 2>&1 &
pid=$!
until grep -qs "listening" $OUT.server.log; do sleep 1; kill -0 $pid || exit 1; done
PHONE=1 SCENE=$SCENE node train/runs/spiderrip/film.js $PORT $OUT/frames $OUT.server.log
kill $pid; wait $pid 2>/dev/null
grep -E "spider demo: (door|berserk|[0-9]+ s)|berserk|bit player|bitten|roof|door|gave up" $OUT.server.log | head -80
sh train/runs/carguns/mp4.sh $OUT/frames $OUT.mp4
# (the sheet: twelve frames evenly through it, four across)
n=$(ls $OUT/frames/f*.png | wc -l)
nice -n 19 ffmpeg -y -loglevel error -pattern_type glob -i "$OUT/frames/f*.png" -vf "select='not(mod(n\,$((n / 12 > 0 ? n / 12 : 1))))',scale=390:-1,tile=6x2" -frames:v 1 $OUT-sheet.png
