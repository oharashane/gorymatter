#!/bin/bash
# D-186's pictures: a server of this build on PORT (8501 unless given) with the town on its gentle
# hills (PLAY_HILLS=1), nobody about, the sun pinned, the town on day 0; stills from the street
# (train/runs/city2/stills.js, gm-name `film`, these views); the overhead with the hills' contours.
#   bash train/runs/hills/scenes.sh [PORT]
cd "$(dirname "$0")/../../.."
OUT=train/runs/hills
BIN=target/release/play
PORT=${1:-8501}
env PLAY_HORDE=- PLAY_SPIDERS=0 GORYMATTER_STATE= PLAY_TOWN_DAY=0 PLAY_HILLS=1 nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/server.log 2>&1 &
pid=$!
until grep -qs "listening" $OUT/server.log; do sleep 1; kill -0 $pid || exit 1; done
# (low along the streets of seed 1987's grid, eye 0.9 m over the level ground at the town's edge: the
# west street x -41 from the north, rising 1.8 m to the swell's crest near z 0, the road beyond
# going down out of sight behind it; the street z -41 from the east, down 0.4 m into a hollow and up
# 1.5 m to the crest at x -20; and from high over the south-east)
VIEWS='{"crest-north":[-41,0.9,120,-41,1.2,-60],"dip-east":[120,0.9,-41,-60,1.0,-41],"crest-near":[-41,1.4,70,-41,1.6,-40],"high":[180,90,-180,0,0,0]}' \
  LAYOUT=hills node train/runs/city2/stills.js $PORT $OUT
kill $pid; wait $pid 2>/dev/null
PLAY_HILLS=1 TOWN_DAYS=0 CARGO_BUILD_JOBS=3 nice -n 19 taskset -c 0-7 cargo test --release -p play town_overhead -- --ignored --nocapture --test-threads=1
for f in train/runs/city/overhead-grid-day00.ppm; do ffmpeg -loglevel error -y -i $f $OUT/overhead-hills.png && rm $f; done
ls -1 $OUT/*.png
