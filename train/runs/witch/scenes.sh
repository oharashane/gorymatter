#!/bin/bash
# D-213's film (its second addition): a server of this build on PORT (8477 unless given) at night in a dark yard east of the
# town's middle (the town of seed 1987): the witch called there (PLAY_WITCH, 5 m from her tower, so she
# floats to it), told to build a tower (PLAY_WITCH_TOWER), four city zombies near three corners of the walls for her to herd
# (PLAY_WITCH_HERD), the player set down 12 m south of the tower; no horde, no town spiders, no cabs.
# film.js films it; this makes the phone-sized MP4 and a contact sheet: train/runs/witch/witch.mp4,
# witch-sheet.png, and the stills in train/runs/witch/yard/.
#   bash train/runs/witch/scenes.sh [PORT]
cd "$(dirname "$0")/../../.."
OUT=train/runs/witch
BIN=target/release/play
PORT=${1:-8477}
rm -rf $OUT/yard $OUT/yard-server.log
mkdir -p $OUT
printf '{"settings": {"horde": 0, "horde_start": 0, "spiders": 0, "cabs": 0}}' > $OUT/settings.json
env PLAY_HORDE=- PLAY_SPIDERS=0 GORYMATTER_STATE= GORYMATTER_SETTINGS=$OUT/settings.json \
  PLAY_START=114,-33 PLAY_WITCH=112,-16,3,3.14 PLAY_WITCH_TOWER=114,-21 PLAY_WITCH_HERD=106,-25,4 \
  nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/yard-server.log 2>&1 &
pid=$!
until grep -qs "listening" $OUT/yard-server.log; do sleep 1; kill -0 $pid || exit 1; done
node $OUT/film.js $PORT $OUT/yard
kill $pid; wait $pid 2>/dev/null
grep -E "witch|PLAY_WITCH|joined" $OUT/yard-server.log | head -40
sh train/runs/carguns/mp4.sh $OUT/yard $OUT/witch-full.mp4
nice -n 19 ffmpeg -y -loglevel error -i $OUT/witch-full.mp4 -vf "scale=640:-2" -c:v libx264 -crf 28 -preset slow -movflags +faststart $OUT/witch.mp4
# the contact sheet: twelve frames across the film, four by three
N=$(ls $OUT/yard/f*.png | wc -l)
STEP=$(( (N + 11) / 12 ))
nice -n 19 ffmpeg -y -loglevel error -i $OUT/yard/f%04d.png -vf "select='not(mod(n\,$STEP))',scale=480:-2,tile=4x3" -frames:v 1 $OUT/witch-sheet.png
ls -la $OUT/witch.mp4 $OUT/witch-sheet.png
