#!/bin/bash
# D-195's films: a server of this build on PORT (8476 unless given) for each scene, alpha (the one with
# the gun, filmed in its own view) and film (the camera on alpha) started where the scene wants them,
# filmed by film.js; each view's frames made an MP4 by train/runs/carguns/mp4.sh:
# train/runs/reload/<scene>-own.mp4 and <scene>-seen.mp4.
#   bash train/runs/reload/scenes.sh [PORT [SCENE ...]]
cd "$(dirname "$0")/../../.."
OUT=train/runs/reload
BIN=target/release/play
PORT=${1:-8476}; [ $# -gt 0 ] && shift
SCENES=${*:-rifle-held rifle-cancel shotgun}
for s in $SCENES; do
  case $s in
    rifle-*) guns=rifle ;;
    shotgun) guns=shotgun ;;
  esac
  rm -rf "${OUT:?}/$s" "$OUT/$s-server.log"
  env PLAY_HORDE=- PLAY_SPIDERS=0 GORYMATTER_STATE= PLAY_GUNS=$guns PLAY_START='-20,150;-32,150' nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/$s-server.log 2>&1 &
  pid=$!
  until grep -qs "listening" $OUT/$s-server.log; do sleep 1; kill -0 $pid || exit 1; done
  node $OUT/film.js $PORT $OUT/$s $s
  kill $pid; wait $pid 2>/dev/null
  for v in own seen; do
    [ -f $OUT/$s/$v/times.txt ] && sh train/runs/carguns/mp4.sh $OUT/$s/$v $OUT/$s-$v.mp4
  done
done
