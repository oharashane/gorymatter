#!/bin/bash
# D-197's films: one robot (march) in a server of this build on PORT (8641 unless given), filmed by
# train/runs/robots/film.js and made an MP4 by train/runs/robot/encode.sh, before (PLAY_BALANCE=off)
# and after (the game's assist, or ASSIST=name): train/runs/balance/<scene>-<off|on>.mp4.
#   kerb   up and down the town's own sloped kerb nearest the start, round on the spot at each end,
#          again and again, on dev's 1 m hills
#   zigzag round a zigzag of quarter turns 2.5 m apart, turning as it walks
#   car    walking, then a sedan at CAR mph (25) into it from its right: the knock still floors it
#   bash train/runs/balance/films.sh [PORT [SCENE ...]]
cd "$(dirname "$0")/../../.."
OUT=train/runs/balance
BIN=target/release/play
PORT=${1:-8641}; [ $# -gt 0 ] && shift
SCENES=${*:-kerb zigzag car}
for sc in $SCENES; do
  for b in off on; do
    case $sc in
      kerb) X="PLAY_ROBOT_KERB=1 PLAY_ROBOT_LAP=1"; D=${DUR:-40}; V=three ;;
      zigzag) X="PLAY_ROBOT_ZIGZAG=1"; D=${DUR:-40}; V=three ;;
      car) X="PLAY_ROBOT_CAR=${CAR:-25} PLAY_ROBOT_CAR_AT=4"; D=${DUR:-14}; V=side ;;
    esac
    if [ $b = off ]; then A=off; else A=${ASSIST:-}; fi
    name=$sc-$b
    rm -rf $OUT/frames-$name
    env PLAY_HORDE=- PLAY_SPIDERS=0 PLAY_NO_BASE=1 PLAY_NO_POLICE=1 PLAY_NO_CABS=1 PLAY_FALLS=1 GORYMATTER_STATE= PLAY_HILLS=1 PLAY_START=${START:--20,60} \
      PLAY_ROBOT_DEMO=1 PLAY_ROBOT_STYLES=march PLAY_ROBOT_WAIT=${WAIT:-4} PLAY_BALANCE=$A $X \
      nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/server-$name.log 2>&1 &
    pid=$!
    until grep -qs "listening" $OUT/server-$name.log; do sleep 1; kill -0 $pid || exit 1; done
    SUN=1 VIEW=$V DIST=${DIST:-6} UP=${UP:-0.6} DUR=$D node train/runs/robots/film.js $PORT $OUT/frames-$name > $OUT/film-$name.log 2>&1
    kill $pid; wait $pid 2>/dev/null
    grep -E "robot [0-9]|sedan|demo" $OUT/server-$name.log | head -12
    tail -1 $OUT/film-$name.log
    sh train/runs/robot/encode.sh $PWD/$OUT/frames-$name $PWD/$OUT/$name.mp4
  done
done
