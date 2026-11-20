#!/bin/bash
# D-200's pictures: a server of this build on PORT (8472 unless given) for each scene, a sedan set
# down by PLAY_WHEEL_DEMO at CAR, filmed by film.js and made MP4s by train/runs/carguns/mp4.sh:
# train/runs/wheels/{off,pull,fit}.mp4 (and pull/bent-wheel.png).
#   bash train/runs/wheels/scenes.sh [PORT [SCENE ...]]
cd "$(dirname "$0")/../../.."
OUT=train/runs/wheels
BIN=target/release/play
PORT=${1:-8472}; [ $# -gt 0 ] && shift
SCENES=${*:-off pull fit}
CAR=${CAR:--20,140}
X=${CAR%,*}; Z=${CAR#*,}
for s in $SCENES; do
  case $s in
    # (sliding at 75 km/h, 50 degrees off its nose to its left, into a wall 0.6 m from its side, 9 s
    # after the page joined: it lights the block first)
    off) demo="slide:$X,$Z,0,${KMH:-75},${YAW:-50},9,${GAP:-0.6},${LEN:-16},${AHEAD:-4}"; start="$((X-8)),$((Z-12))"; secs=12 ;;
    pull) demo="bend:$X,$Z,0"; start="$((X+2)),$Z"; secs=6 ;;
    fit) demo="off:$X,$Z,0,0,0,3"; start="$((X+5)),$((Z+3))"; secs=0 ;;
    *) echo "no scene $s"; exit 1 ;;
  esac
  rm -rf "${OUT:?}/${s:?}" "${OUT:?}/${s:?}-server.log"
  env PLAY_HORDE=- PLAY_SPIDERS=0 PLAY_NO_CABS=1 PLAY_NO_POLICE=1 GORYMATTER_STATE= PLAY_WHEEL_DEMO=$demo PLAY_START=$start nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/$s-server.log 2>&1 &
  pid=$!
  until grep -qs "listening" $OUT/$s-server.log; do sleep 1; kill -0 $pid || exit 1; done
  SECS=$secs CAR=$CAR node $OUT/film.js $PORT $OUT/$s $s
  kill $pid; wait $pid 2>/dev/null
  grep -E "PLAY_WHEEL_DEMO|knocked off|axle .* bent|fitted|joined" $OUT/$s-server.log | head -12
  sh train/runs/carguns/mp4.sh $OUT/$s $OUT/$s.mp4
done
