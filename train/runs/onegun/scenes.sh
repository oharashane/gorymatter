#!/bin/bash
# D-174's pictures: a server of this build on PORT (8473 unless given) for each scene, alpha (the one
# seen) and film (the camera) started where the scene wants them, filmed by film.js; the rack's
# frames made an MP4 by train/runs/carguns/mp4.sh: train/runs/onegun/<scene>/*.png, rack.mp4.
#   bash train/runs/onegun/scenes.sh [PORT [SCENE ...]]
cd "$(dirname "$0")/../../.."
OUT=train/runs/onegun
BIN=target/release/play
PORT=${1:-8473}; [ $# -gt 0 ] && shift
SCENES=${*:-back holster shotgun rack}
for s in $SCENES; do
  case $s in
    back) guns=rifle; start='-20,150;-32,150' ;;
    holster) guns=pistol; start='-20,150;-32,150' ;;
    shotgun) guns=shotgun; start='-20,150;-32,150' ;;
    rack) guns=pistol; start='141.8,85.9;145.5,89.5' ;;
  esac
  rm -rf $OUT/$s $OUT/$s-server.log
  env PLAY_HORDE=- PLAY_SPIDERS=0 GORYMATTER_STATE= PLAY_WAND=1 PLAY_GUNS=$guns PLAY_START="$start" nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/$s-server.log 2>&1 &
  pid=$!
  until grep -qs "listening" $OUT/$s-server.log; do sleep 1; kill -0 $pid || exit 1; done
  node $OUT/film.js $PORT $OUT/$s $s
  kill $pid; wait $pid 2>/dev/null
  grep -E "swapped|has the|joined" $OUT/$s-server.log | head -10
  [ -f $OUT/$s/times.txt ] && sh train/runs/carguns/mp4.sh $OUT/$s $OUT/$s.mp4
done
