#!/bin/bash
# D-211's first addition's film: a server of this build on PORT (8478 unless given) with the herd's
# scene in the street at X,Z (PLAY_HERD_DEMO with SMART of the ten zombies smart, 2 unless given), both
# players holding the wand, no horde, no town spiders, no cabs; mouse.js films the herd by the mouse
# alone, and this makes the phone-sized MP4 and a contact sheet: train/runs/herd/mouse.mp4,
# mouse-sheet.png and the stills in train/runs/herd/mouse/.
#   bash train/runs/herd/mouse.sh [PORT [X Z [SMART]]]
cd "$(dirname "$0")/../../.."
OUT=train/runs/herd
BIN=target/release/play
PORT=${1:-8478}
X=${2:-41}; Z=${3:--82}; SMART=${4:-2}
rm -rf $OUT/mouse $OUT/mouse-server.log
mkdir -p $OUT
printf '{"settings": {"horde": 0, "horde_start": 0, "spiders": 0, "cabs": 0}}' > $OUT/settings.json
env PLAY_HORDE=- PLAY_SPIDERS=0 GORYMATTER_STATE= GORYMATTER_SETTINGS=$OUT/settings.json PLAY_WAND=1 PLAY_START=$((X - 9)),$((Z + 10)) PLAY_HERD_DEMO=$X,$Z,6,$SMART nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/mouse-server.log 2>&1 &
pid=$!
until grep -qs "listening" $OUT/mouse-server.log; do sleep 1; kill -0 $pid || exit 1; done
SECS=${SECS:-40} node $OUT/mouse.js $PORT $OUT/mouse $X $Z
kill $pid; wait $pid 2>/dev/null
grep -E "HERD_DEMO|herd:|bitten|joined" $OUT/mouse-server.log | head -24
sh train/runs/carguns/mp4.sh $OUT/mouse $OUT/mouse-full.mp4
nice -n 19 ffmpeg -y -loglevel error -i $OUT/mouse-full.mp4 -vf "scale=640:-2" -c:v libx264 -crf 28 -preset slow -movflags +faststart $OUT/mouse.mp4
# the contact sheet: twelve frames across the film, four by three
N=$(ls $OUT/mouse/f*.png | wc -l)
STEP=$(( (N + 11) / 12 ))
nice -n 19 ffmpeg -y -loglevel error -i $OUT/mouse/f%04d.png -vf "select='not(mod(n\,$STEP))',scale=480:-2,tile=4x3" -frames:v 1 $OUT/mouse-sheet.png
ls -la $OUT/mouse.mp4 $OUT/mouse-sheet.png
