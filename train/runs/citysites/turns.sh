#!/bin/sh
# D-180's stage 4b and its addition: overheads of the whole world (the town, the highway, the race
# track and its pits, the north district) for LAYOUTS (grid, diagonal, quarter unless given) at each
# of the town's four turns, drawn in the town's own frame (TOWN_FRAME: the town as at turn 0, the
# ring turned round it, so the track is seen turned), and the new layouts' town overheads; PNGs here.
#   sh train/runs/citysites/turns.sh
set -e
cd "$(dirname "$0")/../../.."
OUT=train/runs/citysites
for L in ${LAYOUTS:-grid diagonal quarter}; do
  for T in 0 1 2 3; do
    TOWN_DAYS=0 TOWN_LAYOUT=$L TOWN_TURN=$T TOWN_FRAME=1 TOWN_SPAN=375 CARGO_BUILD_JOBS=3 nice -n 19 taskset -c 0-7 \
      cargo test --release -p play town_overhead -- --ignored --nocapture --test-threads=1 | grep "TOWN OVERHEAD"
  done
done
for f in train/runs/city/overhead-*-turn*-townframe-day00.ppm train/runs/city/overhead-*-townframe-day00.ppm; do
  [ -f "$f" ] || continue
  b=$(basename "${f%.ppm}")
  ffmpeg -loglevel error -y -i "$f" "$OUT/$b.png" && rm "$f"
done
ls -1 $OUT/*.png
