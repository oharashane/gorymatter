#!/bin/bash
# D-186's addition, the pictures: a server of this build on PORT (8502 unless given) with the town on
# 1 m hills (PLAY_HILLS=1), nobody about, the sun pinned, the town on day 0; stills from the street
# (train/runs/city2/stills.js, gm-name `film`) of seed 1987's grid: a shop's door up two steps on
# the street at z -53 (its floor 0.23 m over the sidewalk), the corner building's stair door east up
# two steps (0.28 m), its corner on the street you start in with its west door level with the
# sidewalk (within 5 cm) and its south door up one step (0.17 m).
#   bash train/runs/hills2/scenes.sh [PORT]
cd "$(dirname "$0")/../../.."
OUT=train/runs/hills2
BIN=target/release/play
PORT=${1:-8502}
env PLAY_HORDE=- PLAY_SPIDERS=0 GORYMATTER_STATE= PLAY_TOWN_DAY=0 PLAY_HILLS=1 nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/server.log 2>&1 &
pid=$!
until grep -qs "listening" $OUT/server.log; do sleep 1; kill -0 $pid || exit 1; done
VIEWS='{"shop-steps":[26.5,1.9,-46.5,23.7,0.5,-53.0],"corner-porch":[6.5,2.4,-18.0,1.0,1.1,-22.1],"corner-level":[-38.0,2.6,-33.5,-29.0,1.3,-24.6],"corner-south":[-6.5,2.5,-35.5,-10.0,1.2,-29.0]}' \
  LAYOUT=hills2 node train/runs/city2/stills.js $PORT $OUT
kill $pid; wait $pid 2>/dev/null
ls -1 $OUT/*.png
