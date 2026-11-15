#!/bin/bash
# D-170's picture: a server of this build on PORT (8470 unless given) with two players of its own
# bumping (`PLAY_BUMP_DEMO`, `collide.rs`), filmed by film.js and made an MP4 by
# train/runs/carguns/mp4.sh: train/runs/collide/bump.mp4.
#   bash train/runs/collide/scenes.sh [PORT [ENV=VALUE ...]]
cd "$(dirname "$0")/../../.."
OUT=train/runs/collide
BIN=target/release/play
PORT=${1:-8470}; [ $# -gt 0 ] && shift
rm -rf $OUT/frames $OUT/server.log
# (the page's own player well away from the two, so it is not in the picture)
env PLAY_HORDE=- PLAY_SPIDERS=0 GORYMATTER_STATE= PLAY_BUMP_DEMO=${AT_SECS:-6} PLAY_START=${START:--20,150} "$@" nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/server.log 2>&1 &
pid=$!
until grep -qs "listening" $OUT/server.log; do sleep 1; kill -0 $pid || exit 1; done
node $OUT/film.js $PORT $OUT/frames
kill $pid; wait $pid 2>/dev/null
grep -E "bump demo|joined" $OUT/server.log | head -20
sh train/runs/carguns/mp4.sh $OUT/frames $OUT/bump.mp4
