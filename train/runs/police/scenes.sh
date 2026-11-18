#!/bin/bash
# D-191's pictures: for each scene, a server of this build on PORT (8541 unless given), the subject's
# page (the first player, joined first, the one the scene is done to) and the camera's page filming
# it (film.js), made an MP4 by train/runs/robot/encode.sh: train/runs/police/<scene>.mp4.
#   bash train/runs/police/scenes.sh [PORT [SCENE ...]]
# scenes: traffic (a police car through town), seated (beside it: its robot at the wheel), roadcop, cybercop (the rare ones), bike (a police
# bike), arrest (stopped in a car: pulled out, seated, driven to a cell), grab (taken across a bike
# and struggling free), bail (a robot jumps out, its car runs on), doom (termination: a cab taken
# over), gate (a horde at the gate, a player among the guards)
cd "$(dirname "$0")/../../.."
OUT=train/runs/police
BIN=target/release/play
PORT=${1:-8541}; [ $# -gt 0 ] && shift
SCENES=${*:-traffic bike arrest grab bail doom gate}
for s in $SCENES; do
  unset CAM CAM2 FOLLOW ACTS VEH_OFF VEH_AT VEH; DEMO=; AT=6; DUR=30; START=; UNIT=0; MODEL=; CABS=0; POL=2,2; FOLLOW_ID=
  case $s in
    traffic) UNIT=0; DUR=40 ;;
    roadcop) UNIT=0; MODEL=roadcop; DUR=30 ;;
    cybercop) UNIT=0; MODEL=cybercop; DUR=30 ;;
    bike) UNIT=2; DUR=35; VEH_OFF="1.8,1.8,-3.5" ;;
    seated) UNIT=0; DUR=20; VEH_OFF="1.9,1.35,1.6"; VEH_AT="0.35,0.75,0" ;;
    arrest) DEMO=arrest; UNIT=0; POL=1,0; DUR=150 ;;
    grab) DEMO=grab; AT=20; UNIT=0; POL=0,1; VEH_OFF="2.2,2.0,-3.5"; DUR=55; ACTS="30.0:E;30.3:E;30.6:E;30.9:E;31.2:E;31.5:E;31.8:E;32.1:E;32.4:E;32.7:E;33.0:E;33.3:E" ;;
    bail) DEMO=bail; UNIT=0; POL=1,0; DUR=30 ;;
    doom) DEMO=doom; CABS=1; POL=0,0; VEH=74; DUR=40 ;;
    gate) DEMO=gate; POL=0,0; AT=4; DUR=45 ;;
  esac
  rm -rf $OUT/frames-$s $OUT/frames-$s-subject; rm -f $OUT/server-$s.log
  env PLAY_HORDE=- PLAY_SPIDERS=0 $( [ $CABS = 0 ] && echo PLAY_NO_CABS=1 ) GORYMATTER_STATE= ${START:+PLAY_START=$START} \
    PLAY_POLICE=$POL ${MODEL:+PLAY_POLICE_MODEL=$MODEL} ${DEMO:+PLAY_POLICE_DEMO=$DEMO PLAY_POLICE_AT=$AT} \
    nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/server-$s.log 2>&1 &
  pid=$!
  until grep -qs "listening" $OUT/server-$s.log; do sleep 1; kill -0 $pid || exit 1; done
  # (the subject's page first: player 1)
  SUN=1 DUR=$((DUR + 60)) ACTS=$ACTS NOSHOT=1 NAME=subject node $OUT/film.js $PORT $OUT/frames-$s-subject > $OUT/subject-$s.log 2>&1 &
  sub=$!
  # (the subject's page in within 3 minutes, else the scene is given up)
  n=0; until grep -qs "player 1 joined" $OUT/server-$s.log; do sleep 1; n=$((n + 1)); if [ $n -gt 180 ] || ! kill -0 $sub 2>/dev/null; then echo "scene $s: the subject never joined"; kill $sub $pid 2>/dev/null; wait $pid 2>/dev/null; continue 2; fi; done
  SLOT=$(grep -oE "robots' traffic $UNIT: a [a-z]+ at \([^)]*\), slot [0-9]+" $OUT/server-$s.log | tail -1 | grep -oE "[0-9]+$")
  # (a vehicle followed by its slot: the first cab taken over in termination)
  [ -n "$VEH" ] && SLOT=$VEH
  if [ $s = gate ]; then
    CAM="126.5,3.4,148.5,121,1.2,139"; SLOT=
  elif [ -n "$FOLLOW" ]; then
    SLOT=
  fi
  env SUN=1 DUR=$DUR CAM=$CAM ${VEH_OFF:+VEH_OFF=$VEH_OFF} ${VEH_AT:+VEH_AT=$VEH_AT} FOLLOW=$FOLLOW FOLLOW_ID=$FOLLOW_ID ${SLOT:+FOLLOW_VEH=$SLOT} NAME=film node $OUT/film.js $PORT $OUT/frames-$s > $OUT/film-$s.log 2>&1
  kill $sub 2>/dev/null; wait $sub 2>/dev/null
  kill $pid; wait $pid 2>/dev/null
  grep -E "police|robots' traffic" $OUT/server-$s.log | head -30
  tail -2 $OUT/film-$s.log
  sh train/runs/robot/encode.sh $PWD/$OUT/frames-$s $PWD/$OUT/$s${TAG:+-$TAG}.mp4
done
