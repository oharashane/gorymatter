#!/bin/bash
# D-198's films: a server of this build on PORT (8478 unless given) for each scene, alpha (with the
# gun) and film (the camera) started where the scene wants them, filmed by film.js by day; the
# camera's frames made an MP4 by train/runs/carguns/mp4.sh: train/runs/bullets/<scene>.mp4.
#   bash train/runs/bullets/scenes.sh [PORT [SCENE ...]]
# SCENE: range (the rifle at lane 6's gong, 100 m, from the firing line, filmed from behind the
# shooter), glance (the pistol along the parked sedan by the start, the round off its flank).
cd "$(dirname "$0")/../../.."
OUT=train/runs/bullets
BIN=target/release/play
PORT=${1:-8478}; [ $# -gt 0 ] && shift
SCENES=${*:-range glance}
for s in $SCENES; do
  case $s in
    range) guns=rifle; start='146.6,86.5;140,80'
      job='{"at":[246.5,2.19,86.05],"aim":true,"bolt":true,"cuts":[
        {"cam":[145.3,2.35,87.05,175,1.75,86.3],"slow":40,"ms":6200,"fire":true,"caption":"rifle 850 m/s (1,900 mph), its tracer slowed 40x","cam2":[242.6,2.45,87.5,246.5,2.0,86.2],"at":3900,"caption2":"at the 100 m gong, slowed 40x"},
        {"cam":[242.6,2.45,87.5,246.5,2.0,86.2],"slow":1,"ms":2500,"fire":true,"lead":900,"caption":"the hit again, real speed"}]}' ;;
    glance) guns=pistol; start='-46.07,-8.4;-40,-20'
      job='{"at":[-47.3,0.49,6.0],"aim":true,"cuts":[
        {"cam":[-44.5,1.05,3.3,-47.1,0.8,3.6],"slow":40,"ms":4500,"fire":true,"caption":"pistol 360 m/s (805 mph), slowed 40x"}]}' ;;
  esac
  rm -rf "${OUT:?}/$s" "$OUT/$s-server.log"
  env PLAY_HORDE=- PLAY_SPIDERS=0 PLAY_NO_POLICE=1 GORYMATTER_STATE= PLAY_GUNS=$guns PLAY_START="$start" nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/$s-server.log 2>&1 &
  pid=$!
  until grep -qs "listening" $OUT/$s-server.log; do sleep 1; kill -0 $pid || exit 1; done
  FILM_JOB="$job" node $OUT/film.js $PORT $OUT/$s $s
  kill $pid; wait $pid 2>/dev/null
  [ -f $OUT/$s/seen/times.txt ] && python3 $OUT/mp4.py $OUT/$s/seen $OUT/$s.mp4 1.0
done
