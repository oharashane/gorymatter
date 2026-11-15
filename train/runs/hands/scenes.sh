#!/bin/bash
# D-172's pictures: a server of this build on PORT (8471 unless given) for each scene, the page's
# player started on open ground (START, facing -z) with the scene's things before it
# (`PLAY_HANDS_DEMO`), filmed first person by film.js and made MP4s by train/runs/carguns/mp4.sh:
# train/runs/hands/{walk,punch,drag,door}.mp4, and D-172's addition's {holdjab,yeet,wandyeet,pullout,cyberpull}.mp4.
#   bash train/runs/hands/scenes.sh [PORT [SCENE ...]]
cd "$(dirname "$0")/../../.."
OUT=train/runs/hands
BIN=target/release/play
PORT=${1:-8471}; [ $# -gt 0 ] && shift
SCENES=${*:-walk punch drag door}
for s in $SCENES; do
  case $s in
    walk) demo=none ;;
    punch) demo=zombie ;;
    drag) demo=body ;;
    door) demo=car ;;
    holdjab|yeet|wandyeet) demo=zombie ;;
    pullout) demo=driver ;;
    cyberpull) demo=cyberdriver ;;
  esac
  # (the gravity wand in hand for its fling, D-169's PLAY_WAND)
  wand=; [ $s = wandyeet ] && wand=1
  rm -rf $OUT/$s $OUT/$s-server.log
  env PLAY_HORDE=- PLAY_SPIDERS=0 GORYMATTER_STATE= PLAY_WAND=$wand PLAY_HANDS_DEMO=$demo PLAY_START=${START:--20,150} nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/$s-server.log 2>&1 &
  pid=$!
  until grep -qs "listening" $OUT/$s-server.log; do sleep 1; kill -0 $pid || exit 1; done
  node $OUT/film.js $PORT $OUT/$s $s
  kill $pid; wait $pid 2>/dev/null
  grep -E "hands demo|punched|pulled|joined" $OUT/$s-server.log | head -10
  sh train/runs/carguns/mp4.sh $OUT/$s $OUT/$s.mp4
done
