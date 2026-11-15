#!/bin/bash
# D-177's pictures: a server of this build on PORT (8477 unless given) for each scene, the page's
# player holding the wand (PLAY_WAND=1) on open ground (START, facing -z; the despawn scene's START by
# a parked car, DSTART), filmed first person by film.js and made MP4s by train/runs/carguns/mp4.sh:
# train/runs/spells/{list,crate,sedan,despawn}.mp4 and the stills in each scene's folder.
#   bash train/runs/spells/scenes.sh [PORT [SCENE ...]]
cd "$(dirname "$0")/../../.."
OUT=train/runs/spells
BIN=target/release/play
PORT=${1:-8477}; [ $# -gt 0 ] && shift
SCENES=${*:-list crate sedan despawn}
for s in $SCENES; do
  start=${START:--20,150}
  [ "$s" = despawn ] && start=${DSTART:-$start}
  rm -rf $OUT/$s $OUT/$s-server.log
  env PLAY_HORDE=- PLAY_SPIDERS=0 GORYMATTER_STATE= PLAY_WAND=1 PLAY_START=$start nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/$s-server.log 2>&1 &
  pid=$!
  until grep -qs "listening" $OUT/$s-server.log; do sleep 1; kill -0 $pid || exit 1; done
  node $OUT/film.js $PORT $OUT/$s $s
  kill $pid; wait $pid 2>/dev/null
  grep -E "spawned|despawned|is back|joined" $OUT/$s-server.log | head -10
  sh train/runs/carguns/mp4.sh $OUT/$s $OUT/$s.mp4
done
