#!/bin/bash
# D-176's film: a server of this build on PORT (8497 unless given) with no state folder, nobody about
# (no horde, no spiders), a day passing SKIP seconds in (40 unless given); film.js films the first plot
# due from the street as it is re-made; an MP4 of it, the wait before the day sped up.
#   bash train/runs/city/scenes.sh [PORT]
cd "$(dirname "$0")/../../.."
OUT=train/runs/city
BIN=target/release/play
PORT=${1:-8497}
rm -rf $OUT/frames $OUT/server.log
env PLAY_HORDE=- PLAY_SPIDERS=0 GORYMATTER_STATE= PLAY_TOWN_SKIP=${SKIP:-40} nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/server.log 2>&1 &
pid=$!
until grep -qs "listening" $OUT/server.log; do sleep 1; kill -0 $pid || exit 1; done
# the first plot due: "next due: K at (X, Z), ..."
XZ=$(grep -o "next due: [0-9]* at ([-0-9.]*, [-0-9.]*)" $OUT/server.log | head -1 | sed -E 's/.*\(([-0-9.]*), ([-0-9.]*)\)/\1 \2/')
echo "filming the plot at $XZ"
node $OUT/film.js $PORT $OUT/frames $XZ | tee $OUT/film.log
kill $pid; wait $pid 2>/dev/null
grep -E "town|plot|garage" $OUT/server.log | head -20
# (the wait until 4 s before the day passes shown ten times as fast: film.js prints when it heard)
HEARD=$(grep -o '"heard":[0-9.]*' $OUT/film.log | cut -d: -f2)
awk -v h="${HEARD:-0}" 'NR>1{dur=$2-t; if (t < h - 4) dur=dur/10; printf "file f%04d.png\nduration %.3f\n", p, dur} {p=$1; t=$2} END{printf "file f%04d.png\n", p}' $OUT/frames/times.txt > $OUT/frames/list.txt
nice -n 19 ffmpeg -y -loglevel error -f concat -safe 0 -i $OUT/frames/list.txt -vf "fps=25,format=yuv420p" -c:v libx264 -crf 23 $OUT/plot-remade.mp4
ls -la $OUT/plot-remade.mp4
