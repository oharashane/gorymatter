#!/bin/bash
# D-213's third addition's film: a server of this build on PORT (8478 unless given) at night in the
# dark yard east of the town's middle (the town of seed 1987), the witch called 5 m from her tower
# (PLAY_WITCH, PLAY_WITCH_TOWER), the player set down 12 m south of it; no horde, no town spiders, no
# cabs. She comes 20 s in (2 s in the third addition's film; on a loaded machine, its page at 11 to
# 16 fps, she hid at once and laid one stone in four runs, one of them with the third addition's files).
# fade.js films her coming, building and fading to 7% and back to 80% (D-213's fourth addition); this
# makes the phone-sized MP4 and a contact sheet: train/runs/witch/fade.mp4, fade-sheet.png, the stills and
# frames in train/runs/witch/fade/.
#   bash train/runs/witch/fade.sh [PORT]
cd "$(dirname "$0")/../../.."
OUT=train/runs/witch
BIN=target/release/play
PORT=${1:-8478}
rm -rf $OUT/fade $OUT/fade-server.log
mkdir -p $OUT
printf '{"settings": {"horde": 0, "horde_start": 0, "spiders": 0, "cabs": 0}}' > $OUT/fade-settings.json
env PLAY_HORDE=- PLAY_SPIDERS=0 GORYMATTER_STATE= GORYMATTER_SETTINGS=$OUT/fade-settings.json \
  PLAY_START=114,-33 PLAY_WITCH=112,-16,20,3.14 PLAY_WITCH_TOWER=114,-21 \
  nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/fade-server.log 2>&1 &
pid=$!
until grep -qs "listening" $OUT/fade-server.log; do sleep 1; kill -0 $pid || exit 1; done
node $OUT/fade.js $PORT $OUT/fade
kill $pid; wait $pid 2>/dev/null
grep -E "witch|PLAY_WITCH|joined" $OUT/fade-server.log | head -40
sh train/runs/carguns/mp4.sh $OUT/fade $OUT/fade-full.mp4
nice -n 19 ffmpeg -y -loglevel error -i $OUT/fade-full.mp4 -vf "scale=640:-2" -c:v libx264 -crf 28 -preset slow -movflags +faststart $OUT/fade.mp4
# the contact sheet: twelve frames across the film, four by three
N=$(ls $OUT/fade/f*.png | wc -l)
STEP=$(( (N + 11) / 12 ))
nice -n 19 ffmpeg -y -loglevel error -i $OUT/fade/f%04d.png -vf "select='not(mod(n\,$STEP))',scale=480:-2,tile=4x3" -frames:v 1 $OUT/fade-sheet.png
ls -la $OUT/fade.mp4 $OUT/fade-sheet.png
