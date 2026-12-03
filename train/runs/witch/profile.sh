#!/bin/bash
# D-213's fourth addition's stills: a server of this build on PORT (8478 unless given), the yard of
# fade.sh (the town of seed 1987), her called 5 m from her tower; profile.js takes her from four
# sides at night and in the pinned day into train/runs/witch/profile-NAME/ (NAME: before, after).
#   bash train/runs/witch/profile.sh NAME [PORT]
cd "$(dirname "$0")/../../.."
OUT=train/runs/witch
BIN=target/release/play
NAME=${1:-after}
PORT=${2:-8478}
rm -rf $OUT/profile-$NAME $OUT/profile-server.log
printf '{"settings": {"horde": 0, "horde_start": 0, "spiders": 0, "cabs": 0}}' > $OUT/fade-settings.json
env PLAY_HORDE=- PLAY_SPIDERS=0 GORYMATTER_STATE= GORYMATTER_SETTINGS=$OUT/fade-settings.json \
  PLAY_START=114,-33 PLAY_WITCH=112,-16,3,3.14 PLAY_WITCH_TOWER=114,-21 \
  nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/profile-server.log 2>&1 &
pid=$!
until grep -qs "listening" $OUT/profile-server.log; do sleep 1; kill -0 $pid || exit 1; done
node $OUT/profile.js $PORT $OUT/profile-$NAME
kill $pid; wait $pid 2>/dev/null
ls $OUT/profile-$NAME
