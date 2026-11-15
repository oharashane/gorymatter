#!/bin/bash
# D-168's additions' picture: a server of this build on PORT (8496 unless given), nobody in the town
# (its two cabs dozing), the player starting under the bridge's deck at the north-west street's gate,
# out of the town; film.js films the cab asleep, then waking and driving up as the player walks in,
# made an MP4 by train/runs/carguns/mp4.sh.
#   bash train/runs/sleep2/scenes.sh [PORT]
cd "$(dirname "$0")/../../.."
OUT=train/runs/sleep2
BIN=target/release/play
PORT=${1:-8496}
rm -rf $OUT/frames $OUT/server.log
env PLAY_HORDE=- PLAY_SPIDERS=0 GORYMATTER_STATE= PLAY_START=${START:--41,282} nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/server.log 2>&1 &
pid=$!
until grep -qs "listening" $OUT/server.log; do sleep 1; kill -0 $pid || exit 1; done
sleep ${WAIT:-15}
node $OUT/film.js $PORT $OUT/frames
kill $pid; wait $pid 2>/dev/null
grep -E "cybercab|cab" $OUT/server.log | head -20
# (the drive shown four times as fast, from the 31st frame on)
awk 'NR>1{dur=$2-t; if (p>=30) dur=dur/4; printf "file f%04d.png\nduration %.3f\n", p, dur} {p=$1; t=$2} END{printf "file f%04d.png\n", p}' $OUT/frames/times.txt > $OUT/frames/list.txt
nice -n 19 ffmpeg -y -loglevel error -f concat -safe 0 -i $OUT/frames/list.txt -vf "fps=25,format=yuv420p" -c:v libx264 -crf 23 $OUT/cab-wakes.mp4
