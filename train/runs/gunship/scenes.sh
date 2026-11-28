#!/bin/bash
# D-205's pictures: for each scene, a server of this build on PORT (8571 unless given) with the
# attack helicopter on (`PLAY_GUNSHIP=1`), the subject's page (the first player, joined first,
# targeted for termination by `PLAY_GUNSHIP_DEMO`) and the camera's page filming (film.js), made an
# MP4 by train/runs/robot/encode.sh: train/runs/gunship/<scene>.mp4.
#   bash train/runs/gunship/scenes.sh [PORT [SCENE ...]]
# scenes: hunt (followed from behind: lifting off its pad in the base and hunting the subject in
# town), guns (its guns firing, watched from beside the subject), down (the subject's rifle at its
# engines until it falls, its guns held), tail (the same at its tail rotor), fuel (the same at its
# fuel cell under its belly: one rifle round brings it down)
cd "$(dirname "$0")/../../.."
OUT=train/runs/gunship
BIN=target/release/play
PORT=${1:-8571}; [ $# -gt 0 ] && shift
SCENES=${*:-hunt guns down}
for s in $SCENES; do
  unset WATCH_FROM SWITCH VEH_OFF VEH_AT GUNS_OFF; DEMO=$s; AT=4; DUR=60; START=
  case $s in
    hunt) DUR=60; VEH_OFF="-9,4,-16"; VEH_AT="0,0.5,4" ;;
    guns) DEMO=hunt; DUR=55; VEH_OFF="-9,4,-16"; VEH_AT="0,0.5,4"; SWITCH=22; WATCH_FROM="-3,1.8,4"; GUNS_OFF="7,-4,16" ;;
    down|tail) DUR=80; VEH_OFF="-12,3,-20"; VEH_AT="0,0,0" ;;
    fuel) AT=40; DUR=80; VEH_OFF="-12,3,-20"; VEH_AT="0,0,0" ;;
  esac
  rm -rf $OUT/frames-$s $OUT/frames-$s-subject; rm -f $OUT/server-$s.log
  env PLAY_HORDE=- PLAY_SPIDERS=0 PLAY_NO_CABS=1 PLAY_POLICE=0,0 GORYMATTER_STATE= PLAY_GUNSHIP=1 \
    PLAY_GUNSHIP_DEMO=$DEMO PLAY_GUNSHIP_AT=$AT \
    nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/server-$s.log 2>&1 &
  pid=$!
  until grep -qs "listening" $OUT/server-$s.log; do sleep 1; kill -0 $pid || exit 1; done
  # (the subject's page first: player 1, standing where players start)
  SUN=1 DUR=$((DUR + 60)) NOSHOT=1 NAME=subject node $OUT/film.js $PORT $OUT/frames-$s-subject > $OUT/subject-$s.log 2>&1 &
  sub=$!
  n=0; until grep -qs "player 1 joined" $OUT/server-$s.log; do sleep 1; n=$((n + 1)); if [ $n -gt 180 ] || ! kill -0 $sub 2>/dev/null; then echo "scene $s: the subject never joined"; kill $sub $pid 2>/dev/null; wait $pid 2>/dev/null; continue 2; fi; done
  EXTRA=
  [ -n "$GUNS_OFF" ] && EXTRA="SWITCH=$SWITCH VEH_OFF2=$GUNS_OFF"
  [ -z "$GUNS_OFF" ] && [ -n "$SWITCH" ] && EXTRA="SWITCH=$SWITCH WATCH_VEH=__SLOT__ WATCH_FROM=$WATCH_FROM WATCH_ID=1"
  SLOT=$(grep -oE "the attack helicopter t=[0-9.]+: on its pad at \([^)]*\), slot [0-9]+" $OUT/server-$s.log | tail -1 | grep -oE "[0-9]+$")
  EXTRA=${EXTRA//__SLOT__/$SLOT}
  env SUN=1 DUR=$DUR ${VEH_OFF:+VEH_OFF=$VEH_OFF} ${VEH_AT:+VEH_AT=$VEH_AT} FOLLOW_VEH=$SLOT \
    $EXTRA \
    NAME=film node $OUT/film.js $PORT $OUT/frames-$s > $OUT/film-$s.log 2>&1
  kill $sub 2>/dev/null; wait $sub 2>/dev/null
  kill $pid; wait $pid 2>/dev/null
  grep -E "attack helicopter|player 1" $OUT/server-$s.log | head -40
  tail -2 $OUT/film-$s.log
  sh train/runs/robot/encode.sh $PWD/$OUT/frames-$s $PWD/$OUT/$s${TAG:+-$TAG}.mp4
done
