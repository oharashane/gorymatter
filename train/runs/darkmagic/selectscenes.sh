#!/bin/bash
# D-203's addition's film: a server of this build on PORT (8495 unless given) and the caster beside it
# on CPORT (8497) on recorded answers (no key read, no model asked), filmed by select.js:
# train/runs/darkmagic/select.mp4 and its stills in select/.
#   bash train/runs/darkmagic/selectscenes.sh [PORT [CPORT]]
cd "$(dirname "$0")/../../.."
OUT=train/runs/darkmagic
BIN=target/release/play
PORT=${1:-8495}; CPORT=${2:-8497}
rm -rf $OUT/select $OUT/select-server.log $OUT/select-caster.log
env GORYMATTER_CASTER_PORT=$CPORT GORYMATTER_CASTER_ENV=/nonexistent GORYMATTER_STATE= ANTHROPIC_API_KEY= \
  GORYMATTER_CASTER_RECORDED=$OUT/recorded.json nice -n 19 caster/.venv/bin/python caster/dark_caster.py > $OUT/select-caster.log 2>&1 &
cpid=$!
env PLAY_HORDE=- PLAY_SPIDERS=0 GORYMATTER_STATE= PLAY_WAND=1 PLAY_START=${START:--20,150} \
  GORYMATTER_CASTER=127.0.0.1:$CPORT nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/select-server.log 2>&1 &
pid=$!
until grep -qs "listening" $OUT/select-server.log; do sleep 1; kill -0 $pid || { kill $cpid; exit 1; }; done
node $OUT/select.js $PORT $OUT/select
kill $pid $cpid; wait $pid $cpid 2>/dev/null
grep -E "dark magic|spawned" $OUT/select-server.log | head -12
cat $OUT/select-caster.log
sh train/runs/carguns/mp4.sh $OUT/select $OUT/select.mp4
