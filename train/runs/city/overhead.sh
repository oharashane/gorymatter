#!/bin/sh
# D-176: the town from above on frozen days (0, 7, 14 unless TOWN_DAYS says), as PNGs in this folder.
#   sh train/runs/city/overhead.sh
set -e
cd "$(dirname "$0")/../../.."
CARGO_BUILD_JOBS=3 nice -n 19 taskset -c 0-7 cargo test --release -p play town_overhead -- --ignored --nocapture --test-threads=1
for f in train/runs/city/overhead-day*.ppm; do
  ffmpeg -loglevel error -y -i "$f" "${f%.ppm}.png" && rm "$f"
done
ls -1 train/runs/city/overhead-day*.png
