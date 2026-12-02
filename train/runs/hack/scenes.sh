#!/bin/bash
# D-212's film: a server of this build on PORT (8233 unless given) with the hack's scene
# (`PLAY_HACK_DEMO`: the robot nearest the first player named with its head's object, three points
# about it and a zombie beyond them), the hacker's page (film.js: PLAY_WAND=1 gives them the wand)
# holding the hack spell on that robot, then in command mode clicking the points (shifted) and the
# zombie; the hacker's own view filmed with the robot camera's inset and the minimap. Made an MP4
# phone-sized (640 wide) with a contact sheet (a frame every 2 s): train/runs/hack/hack.mp4 and
# hack-sheet.png. MIX=1: the one command mode with the herd (D-211): mix.js hacks the robot, casts
# the herd on three zombies it spawns, boxes the herd and the robot together and sends them with one
# click (no demo zombie): mix.mp4 and mix-sheet.png.
#   bash train/runs/hack/scenes.sh [PORT]
cd "$(dirname "$0")/../../.."
OUT=train/runs/hack
BIN=target/release/play
PORT=${1:-8233}
START=${START:-150,122}
DUR=${DUR:-75}
FILM=film.js; CUT=hack; ZAT=${ZAT:-8}; FR=frames
if [ -n "$MIX" ]; then FILM=mix.js; CUT=mix; ZAT=100000; FR=mixframes; DUR=${MIXDUR:-45}; fi
# DOG=1 (D-212's 2nd addition): the network's fire dog set down 12 m beyond the robot
# (`PLAY_HACK_DOG`), no zombie: the robot hacked and sent through its points, the dog after it once
# the robots know, its flame on it, the hack purged; dog.mp4 and dog-sheet.png.
if [ -n "$DOG" ]; then CUT=dog; ZAT=100000; FR=dogframes; DUR=${DOGDUR:-50}; EXTRA_ENV="PLAY_HACK_DOG=1 $EXTRA_ENV"; fi
rm -rf $OUT/$FR; rm -f $OUT/server.log
env PLAY_HORDE=- PLAY_SPIDERS=0 PLAY_NO_CABS=1 PLAY_POLICE=0,0 GORYMATTER_STATE= PLAY_WAND=1 \
  PLAY_HACK_DEMO=1 PLAY_HACK_AT=${AT:-4} PLAY_HACK_ZAT=$ZAT PLAY_START=$START ${EXTRA_ENV} \
  nice -n 19 systemd-run --user --scope -q -p MemoryMax=16G -p MemorySwapMax=0 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/server.log 2>&1 &
pid=$!
until grep -qs "listening" $OUT/server.log; do sleep 1; kill -0 $pid || exit 1; done
# (the page joins first; the scene's robot, points and zombie a few seconds after, handed to the
# page in a file it waits for)
SCENE=$OUT/scene.json; rm -f $SCENE
(
  scene() {
    HEAD=$(grep -oE "hack demo: robot r[0-9]+ head object [0-9]+" $OUT/server.log | tail -1 | grep -oE "[0-9]+$")
    WAYS=$(grep -oE "hack demo: ways .*" $OUT/server.log | tail -1 | sed 's/hack demo: ways //')
    ZOMBIE=$(grep -oE "hack demo: zombie object [0-9-]+" $OUT/server.log | tail -1 | grep -oE "[0-9-]+$")
    echo "{\"head\": ${HEAD:-null}, \"ways\": \"$WAYS\", \"zombie\": ${ZOMBIE:-null}}" > $SCENE.tmp && mv $SCENE.tmp $SCENE
  }
  until grep -qs "hack demo: ways\|hack demo: no\|hack demo: nowhere" $OUT/server.log; do sleep 1; kill -0 $pid 2>/dev/null || exit 1; done
  scene
  until grep -qs "hack demo: zombie" $OUT/server.log; do sleep 1; kill -0 $pid 2>/dev/null || exit 1; done
  scene
) &
SUN=1 DUR=$DUR VIEW=1280,720 NAME=hacker SCENE=$SCENE node $OUT/$FILM $PORT $OUT/$FR > $OUT/film.log 2>&1
kill $pid 2>/dev/null; wait $pid 2>/dev/null
grep -E "hack|herd|player 1" $OUT/server.log | head -60
tail -3 $OUT/film.log
list=$(mktemp)
awk -v d="$PWD/$OUT/$FR" '{ if (n) printf "duration %.3f\n", $2-t; printf "file %s/f%04d.png\n", d, $1; t=$2; n++ } END { printf "duration 0.1\n" }' $OUT/$FR/times.txt > $list
nice -n 19 ffmpeg -y -loglevel error -f concat -safe 0 -i $list -vf "fps=30,scale=640:360,format=yuv420p" -c:v libx264 -crf 23 -movflags +faststart $OUT/$CUT.mp4
nice -n 19 ffmpeg -y -loglevel error -i $OUT/$CUT.mp4 -vf "fps=1/2,scale=320:-2,tile=5x8" -frames:v 1 $OUT/$CUT-sheet.png
rm -f $list
