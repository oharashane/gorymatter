#!/bin/bash
# D-212's 2nd addition: command mode's words against the spells list at 1280x720 and 1024x640. A
# server of this build on PORT (8233 unless given) with the hack's scene (`PLAY_HACK_DEMO`, no
# zombie), the page (hint.js) hacks the robot, holds F with the list showing and measures both
# boxes; stills train/runs/hack/hint/hint-WxH.png, the boxes in hint.json; exit 1 if they meet.
#   bash train/runs/hack/hint.sh [PORT]
cd "$(dirname "$0")/../../.."
OUT=train/runs/hack/hint
BIN=target/release/play
PORT=${1:-8233}
mkdir -p $OUT; rm -f $OUT/server.log $OUT/*.png
env PLAY_HORDE=- PLAY_SPIDERS=0 PLAY_NO_CABS=1 PLAY_POLICE=0,0 GORYMATTER_STATE= PLAY_WAND=1 \
  PLAY_HACK_DEMO=1 PLAY_HACK_AT=4 PLAY_HACK_ZAT=100000 PLAY_START=${START:-150,122} \
  nice -n 19 systemd-run --user --scope -q -p MemoryMax=16G -p MemorySwapMax=0 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/server.log 2>&1 &
pid=$!
until grep -qs "listening" $OUT/server.log; do sleep 1; kill -0 $pid || exit 1; done
SCENE=$OUT/scene.json; rm -f $SCENE
(
  until grep -qs "hack demo: ways\|hack demo: no\|hack demo: nowhere" $OUT/server.log; do sleep 1; kill -0 $pid 2>/dev/null || exit 1; done
  HEAD=$(grep -oE "hack demo: robot r[0-9]+ head object [0-9]+" $OUT/server.log | tail -1 | grep -oE "[0-9]+$")
  echo "{\"head\": ${HEAD:-null}}" > $SCENE.tmp && mv $SCENE.tmp $SCENE
) &
SCENE=$SCENE node train/runs/hack/hint.js $PORT $OUT
code=$?
kill $pid 2>/dev/null; wait $pid 2>/dev/null
exit $code
