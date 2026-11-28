#!/bin/bash
# D-206's pictures: a server of this build on PORT with the reattach demo (`PLAY_REATTACH_DEMO`,
# reattach.rs), filmed by film.js, made an MP4 by train/runs/carguns/mp4.sh and a contact sheet.
#   bash train/runs/reattach/scenes.sh PORT arm|leg [ENV=VALUE ...]   (SECS, FAR, LIFT; AFTER, the s
#   before the scene is set; WAY, the limb that many degrees round as reattach_fetch_probe lays it;
#   NAME, the output's name, the scene's unless given)
cd "$(dirname "$0")/../../.."
OUT=train/runs/reattach/${NAME:-$2}
BIN=target/release/play
PORT=$1; SCENE=$2; shift 2
rm -rf $OUT $OUT.server.log; mkdir -p $OUT
env PLAY_HORDE=- PLAY_SPIDERS=0 GORYMATTER_STATE= PLAY_REATTACH_DEMO=$SCENE,${AFTER:-12}${WAY:+,$WAY} "$@" nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT.server.log 2>&1 &
pid=$!
until grep -qs "listening" $OUT.server.log; do sleep 1; kill -0 $pid || exit 1; done
node train/runs/reattach/film.js $PORT $OUT/frames $OUT.server.log
kill $pid; wait $pid 2>/dev/null
grep -E "reattach demo: (arm|leg|upper|thigh)|goes for|picks up|gives up|back on|getting up|up after" $OUT.server.log | head -20
sh train/runs/carguns/mp4.sh $OUT/frames $OUT-full.mp4
# phone-sized: 640 wide
nice -n 19 ffmpeg -y -loglevel error -i $OUT-full.mp4 -vf "scale=640:-2" -c:v libx264 -crf 24 $OUT.mp4
# the contact sheet: one frame every 1.5 s, five across
nice -n 19 ffmpeg -y -loglevel error -i $OUT-full.mp4 -vf "fps=1/1.5,scale=320:-2,tile=5x4" -frames:v 1 $OUT-sheet.png
