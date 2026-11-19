#!/bin/bash
# D-196's pictures: a server of this build on PORT (8473 unless given) for each scene, the page's
# player put at the wheel of a sedan beside them and rolled (`PLAY_PRY_DEMO`, `PLAY_PRY_ROLL`), then
# filmed first person by film.js and made MP4s by train/runs/carguns/mp4.sh:
# train/runs/pryout/{rollover,windscreen,door,roof,roofout,nowand,respawn,fists,fistsout,burn}.mp4 (`roofout` the roof's fold
# filmed by a second page standing by; `nowand` and `respawn` stuck without a wand).
#   bash train/runs/pryout/scenes.sh [PORT [SCENE ...]]
cd "$(dirname "$0")/../../.."
OUT=train/runs/pryout
BIN=target/release/play
PORT=${1:-8473}; [ $# -gt 0 ] && shift
SCENES=${*:-rollover windscreen door roof roofout nowand respawn fists fistsout burn}
for s in $SCENES; do
  rm -rf $OUT/$s $OUT/$s-server.log
  # (your own wand with you, D-169's PLAY_WAND, but in the scenes stuck without one)
  wand=1; case $s in nowand|respawn|fists|fistsout|burn) wand= ;; esac
  env PLAY_WAND=$wand PLAY_HORDE=- PLAY_SPIDERS=0 GORYMATTER_STATE= PLAY_PRY_DEMO=1 PLAY_PRY_ROLL=${ROLL:-4,2.8,0} PLAY_START=${START:--20,150} nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/$s-server.log 2>&1 &
  pid=$!
  until grep -qs "listening" $OUT/$s-server.log; do sleep 1; kill -0 $pid || exit 1; done
  node $OUT/film.js $PORT $OUT/$s $s
  kill $pid; wait $pid 2>/dev/null
  grep -E "pry demo|cannot get out|joined" $OUT/$s-server.log | head -10
  sh train/runs/carguns/mp4.sh $OUT/$s $OUT/$s.mp4
done
