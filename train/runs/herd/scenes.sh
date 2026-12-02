#!/bin/bash
# D-211's film: a server of this build on PORT (8476 unless given) with the herd's scene in the street
# at X,Z (PLAY_HERD_DEMO: a sedan in its east lane with the first player at its wheel, ten zombies on
# its west side, the caster 14 m from them), both players holding the wand (PLAY_WAND=1), no horde, no
# town spiders, no cabs; film.js films it, and this makes the phone-sized MP4 and a contact sheet:
# train/runs/herd/herd.mp4, herd-sheet.png and the stills in train/runs/herd/street/.
#   bash train/runs/herd/scenes.sh [PORT [X Z]]
cd "$(dirname "$0")/../../.."
OUT=train/runs/herd
BIN=target/release/play
PORT=${1:-8476}
X=${2:-41}; Z=${3:--82}
rm -rf $OUT/street $OUT/street-server.log
mkdir -p $OUT
printf '{"settings": {"horde": 0, "horde_start": 0, "spiders": 0, "cabs": 0}}' > $OUT/settings.json
env PLAY_HORDE=- PLAY_SPIDERS=0 GORYMATTER_STATE= GORYMATTER_SETTINGS=$OUT/settings.json PLAY_WAND=1 PLAY_START=$((X - 9)),$((Z + 10)) PLAY_HERD_DEMO=$X,$Z,6 nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/street-server.log 2>&1 &
pid=$!
until grep -qs "listening" $OUT/street-server.log; do sleep 1; kill -0 $pid || exit 1; done
SECS=${SECS:-110} node $OUT/film.js $PORT $OUT/street $X $Z
kill $pid; wait $pid 2>/dev/null
grep -E "HERD_DEMO|bitten|joined" $OUT/street-server.log | head -12
sh train/runs/carguns/mp4.sh $OUT/street $OUT/herd-full.mp4
nice -n 19 ffmpeg -y -loglevel error -i $OUT/herd-full.mp4 -vf "scale=640:-2" -c:v libx264 -crf 28 -preset slow -movflags +faststart $OUT/herd.mp4
# the contact sheet: twelve frames across the film, four by three
N=$(ls $OUT/street/f*.png | wc -l)
STEP=$(( (N + 11) / 12 ))
nice -n 19 ffmpeg -y -loglevel error -i $OUT/street/f%04d.png -vf "select='not(mod(n\,$STEP))',scale=480:-2,tile=4x3" -frames:v 1 $OUT/herd-sheet.png
ls -la $OUT/herd.mp4 $OUT/herd-sheet.png
