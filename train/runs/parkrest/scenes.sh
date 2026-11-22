#!/bin/bash
# D-168's parkrest pictures: the sedan through a turn and onto a kerb, its file before (staging's,
# on its bump stops; BEFORE=path) and as it is now, side by side: train/runs/parkrest/{turn,kerb}.mp4.
# A server of this build on PORT (8481 unless given) for each run.
#   BEFORE=path/to/old/sedan.toml bash train/runs/parkrest/scenes.sh [PORT [SCENE ...]]
cd "$(dirname "$0")/../../.."
OUT=train/runs/parkrest
BIN=target/release/play
PORT=${1:-8481}; [ $# -gt 0 ] && shift
SCENES=${*:-turn kerb}
for s in $SCENES; do
  case $s in
    # (40 km/h, the wheel 0.2 over 2 s after it sets off, 3 s: a sweep across the street)
    turn) env_s="PLAY_BUS_TURN=40 PLAY_BUS_TURN_STEER=0.2 PLAY_BUS_TURN_AFTER=2"; cam="CAM_BACK=8 CAM_SIDE=0 CAM_UP=1.6"; secs=10 ;;
    # (30 km/h, the wheel a little over 3 s after it sets off: it runs up onto the kerb)
    kerb) env_s="PLAY_BUS_TURN=30 PLAY_BUS_TURN_STEER=0.35 PLAY_BUS_TURN_AFTER=3"; cam="CAM_BACK=6 CAM_SIDE=3 CAM_UP=1.2"; secs=12 ;;
    *) echo "no scene $s"; exit 1 ;;
  esac
  for v in before after; do
    file=""; [ $v = before ] && file="PLAY_BUS_TURN_FILE=$BEFORE"
    d=$OUT/$s-$v
    rm -rf "${d:?}" "$d-server.log"
    env PLAY_HORDE=- PLAY_SPIDERS=0 PLAY_NO_CABS=1 PLAY_NO_POLICE=1 GORYMATTER_STATE= PLAY_BUS_TURN_MODEL=sedan PLAY_BUS_DEMO_AT=20 $env_s $file nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $d-server.log 2>&1 &
    pid=$!
    until grep -qs "listening" $d-server.log; do sleep 1; kill -0 $pid || exit 1; done
    env SECS=$secs $cam node $OUT/film.js $PORT $d
    kill $pid; wait $pid 2>/dev/null
    grep -E "turn demo" $d-server.log | head -14
    sh train/runs/carguns/mp4.sh $d $d.mp4
  done
  nice -n 19 ffmpeg -y -loglevel error -i $OUT/$s-before.mp4 -i $OUT/$s-after.mp4 -filter_complex "[0:v][1:v]hstack=inputs=2" -c:v libx264 -crf 23 $OUT/$s.mp4
done
