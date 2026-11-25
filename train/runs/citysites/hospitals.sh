#!/bin/sh
# D-180's stage 4b addition: the whole world from above with the hospital's block on each of its four
# sites (LAYOUT, the grid unless given; TURN the town's turn, 0 unless given), PNGs here.
#   sh train/runs/citysites/hospitals.sh
set -e
cd "$(dirname "$0")/../../.."
OUT=train/runs/citysites
L=${LAYOUT:-grid}
T=${TURN:-0}
for H in 0 1 2 3; do
  TOWN_DAYS=0 TOWN_LAYOUT=$L TOWN_TURN=$T TOWN_HOSPITAL=$H TOWN_SPAN=375 CARGO_BUILD_JOBS=3 nice -n 19 taskset -c 0-7 \
    cargo test --release -p play town_overhead -- --ignored --nocapture --test-threads=1 | grep "TOWN OVERHEAD"
done
for f in train/runs/city/overhead-$L*-day00.ppm; do
  [ -f "$f" ] || continue
  b=$(basename "${f%.ppm}")
  ffmpeg -loglevel error -y -i "$f" "$OUT/$b.png" && rm "$f"
done
ls -1 $OUT/overhead-$L*.png
