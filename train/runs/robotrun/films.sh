#!/bin/bash
# Robotrun's films: a robot in termination running at a player, in a server of this build on PORT
# (8643 unless given). The player (a page of its own, joined first, standing still) at START; a base
# robot made RUN_FROM="dx,dz" m (0,22) from them, facing them; the player targeted 4 s on
# (`PLAY_BASE_DEMO=run`). Filmed by train/runs/robots/film.js following the new robot (ROBOT=last)
# from its side and from low ahead of it, made MP4s by train/runs/robot/encode.sh:
# train/runs/robotrun/run-<view>.mp4. `RUN=0` films termination's old walk (`PLAY_ROBOT_RUN=0`),
# run-<view>-walk.mp4, to compare. `HILLS=1` on dev's hills.
#   bash train/runs/robotrun/films.sh [PORT [VIEW ...]]      views: side low
cd "$(dirname "$0")/../../.."
OUT=train/runs/robotrun
BIN=target/release/play
PORT=${1:-8643}; [ $# -gt 0 ] && shift
VIEWS=${*:-side low}
TAG=; [ "${RUN:-1}" = 0 ] && TAG=-walk
for v in $VIEWS; do
  case $v in
    side) V=side; D=${DIST:-6}; U=${UP:-0.5} ;;
    low) V=front; D=${DIST:-4.5}; U=${UP:--0.55} ;;
  esac
  name=run-$v$TAG
  rm -rf $OUT/frames-$name $OUT/server-$name.log
  env PLAY_HORDE=- PLAY_SPIDERS=0 PLAY_NO_CABS=1 PLAY_NO_POLICE=1 GORYMATTER_STATE= PLAY_START=${START:--20,60} \
    PLAY_BASE_DEMO=run PLAY_BASE_AT=6 PLAY_BASE_WHO=2 PLAY_RUN_FROM=${RUN_FROM:-0,22} PLAY_RUN_AFTER=4 \
    ${HILLS:+PLAY_HILLS=1} PLAY_ROBOT_RUN=${RUN:-1} \
    nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/server-$name.log 2>&1 &
  pid=$!
  until grep -qs "listening" $OUT/server-$name.log; do sleep 1; kill -0 $pid || exit 1; done
  # (the player the robot comes for, standing still on a page of its own; the camera's apart)
  SUN=1 DUR=120 NOSHOT=1 NAME=subject node train/runs/base/film.js $PORT $OUT/frames-$name-subject > $OUT/subject-$name.log 2>&1 &
  sub=$!
  until grep -qs "player 1 joined" $OUT/server-$name.log; do sleep 1; done
  SUN=1 VIEW=$V DIST=$D UP=$U ROBOT=last DUR=${DUR:-30} node train/runs/robots/film.js $PORT $OUT/frames-$name > $OUT/film-$name.log 2>&1
  kill $sub 2>/dev/null; wait $sub 2>/dev/null
  kill $pid; wait $pid 2>/dev/null
  grep -E "base's demo|robot [0-9]+ (is|fell|zapped)|termination|died|zapped" $OUT/server-$name.log | head -12
  tail -1 $OUT/film-$name.log
  sh train/runs/robot/encode.sh $PWD/$OUT/frames-$name $PWD/$OUT/$name.mp4
done
