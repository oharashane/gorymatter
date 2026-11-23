#!/bin/bash
# D-177's addition's pictures: a server of this build on PORT (8478 unless given) for each scene, the
# page's player holding the wand (PLAY_WAND=1) on open ground (START, facing -z), no horde and no
# town spiders; film.js films a city zombie or a spider spawned ahead in both views at once (the
# caster's eye and a camera off to the side), and train/runs/carguns/mp4.sh makes the MP4s:
# train/runs/spawnzs/{zombie,spider}-{fp,side}.mp4 and the stills in each scene's folder.
#   bash train/runs/spawnzs/scenes.sh [PORT [SCENE ...]]
cd "$(dirname "$0")/../../.."
OUT=train/runs/spawnzs
BIN=target/release/play
PORT=${1:-8478}; [ $# -gt 0 ] && shift
SCENES=${*:-zombie spider}
for s in $SCENES; do
  start=${START:--20,150}
  rm -rf $OUT/$s $OUT/$s-server.log
  env PLAY_HORDE=- PLAY_SPIDERS=0 GORYMATTER_STATE= PLAY_WAND=1 PLAY_START=$start nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/$s-server.log 2>&1 &
  pid=$!
  until grep -qs "listening" $OUT/$s-server.log; do sleep 1; kill -0 $pid || exit 1; done
  node $OUT/film.js $PORT $OUT/$s $s
  kill $pid; wait $pid 2>/dev/null
  grep -E "spawned|despawned|berserk|bitten|bit player|injured|taken away|joined" $OUT/$s-server.log | head -12
  for v in fp side; do sh train/runs/carguns/mp4.sh $OUT/$s/$v $OUT/$s-$v.mp4; done
done
