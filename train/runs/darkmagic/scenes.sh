#!/bin/bash
# D-203's film: a server of this build on PORT (8479 unless given) and the caster beside it on
# CPORT (8481) answering from recorded answers (train/runs/darkmagic/recorded.json; no key read,
# no model asked), the page's player holding the wand on open ground, filmed by film.js and made an
# MP4 by train/runs/carguns/mp4.sh: train/runs/darkmagic/car.mp4 and the stills in car/.
#   bash train/runs/darkmagic/scenes.sh [PORT [CPORT]]
cd "$(dirname "$0")/../../.."
OUT=train/runs/darkmagic
BIN=target/release/play
PORT=${1:-8479}; CPORT=${2:-8481}
rm -rf $OUT/car $OUT/car-server.log $OUT/car-caster.log
env GORYMATTER_CASTER_PORT=$CPORT GORYMATTER_CASTER_ENV=/nonexistent GORYMATTER_STATE= \
  GORYMATTER_CASTER_RECORDED=$OUT/recorded.json nice -n 19 caster/.venv/bin/python caster/dark_caster.py > $OUT/car-caster.log 2>&1 &
cpid=$!
env PLAY_HORDE=- PLAY_SPIDERS=0 GORYMATTER_STATE= PLAY_WAND=1 PLAY_START=${START:--20,150} \
  GORYMATTER_CASTER=127.0.0.1:$CPORT nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/car-server.log 2>&1 &
pid=$!
until grep -qs "listening" $OUT/car-server.log; do sleep 1; kill -0 $pid || { kill $cpid; exit 1; }; done
node $OUT/film.js $PORT $OUT/car
kill $pid $cpid; wait $pid $cpid 2>/dev/null
grep -E "dark magic|spawned" $OUT/car-server.log | head -10
cat $OUT/car-caster.log
sh train/runs/carguns/mp4.sh $OUT/car $OUT/car.mp4
