#!/bin/bash
# Carscale's pictures (a measure for the owner's review, not in the game): a car of MODEL parked
# beside a standing player, a driver at its wheel; stills from the front, through the driver's
# window and from low at its side.
#   bash train/runs/carscale/size.sh PORT NAME MODEL [ENV=VALUE ...]   (PLAY_CAR_SCALE, PLAY_SIT)
cd "$(dirname "$0")/../../.."
OUT=train/runs/carscale/$2
BIN=target/release/play
PORT=$1; MODEL=$3; shift 3
rm -rf $OUT $OUT.server.log; mkdir -p $OUT
env PLAY_WAND=1 PLAY_HORDE=- PLAY_SPIDERS=0 GORYMATTER_STATE= PLAY_PRY_DEMO=1 PLAY_PRY_STAY=1 PLAY_PRY_ROLL=0,0,0 PLAY_PRY_MODEL=$MODEL PLAY_PRY_OFFSET=${OFFSET:--3.6,0} PLAY_START=${START:--20,146} "$@" nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT.server.log 2>&1 &
pid=$!
until grep -qs "listening" $OUT.server.log; do sleep 1; kill -0 $pid || exit 1; done
node train/runs/carscale/size.js $PORT $OUT
kill $pid; wait $pid 2>/dev/null
grep -E "pry demo" $OUT.server.log | head -3
