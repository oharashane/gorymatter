#!/bin/bash
# D-185's pictures: a server of this build on PORT with the bite demo (`PLAY_BITE_DEMO`, bite.rs),
# filmed by film.js, made an MP4 by train/runs/carguns/mp4.sh.
#   [OFF=metres] bash train/runs/bite/scenes.sh PORT NAME lunge|crawl [ENV=VALUE ...]
cd "$(dirname "$0")/../../.."
OUT=train/runs/bite/$2
BIN=target/release/play
PORT=$1; KIND=$3; shift 3
rm -rf $OUT $OUT.server.log; mkdir -p $OUT
env PLAY_HORDE=${HORDE:-city-zombie} PLAY_SPIDERS=0 GORYMATTER_STATE= PLAY_BITE_DEMO=${AFTER:-20},$KIND${OFF:+,$OFF} PLAY_START=${START:--60,250} "$@" nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT.server.log 2>&1 &
pid=$!
until grep -qs "listening" $OUT.server.log; do sleep 1; kill -0 $pid || exit 1; done
node train/runs/bite/film.js $PORT $OUT/frames $OUT.server.log
kill $pid; wait $pid 2>/dev/null
grep -E "bite demo|bitten" $OUT.server.log | head -20
sh train/runs/carguns/mp4.sh $OUT/frames $OUT.mp4
