#!/bin/bash
# D-191's pictures: for each scene, a server of this build on PORT (8541 unless given), the subject's
# page (the first player, joined first, the one the scene is done to) and the camera's page filming
# it (film.js), made an MP4 by train/runs/robot/encode.sh: train/runs/police/<scene>.mp4.
#   bash train/runs/police/scenes.sh [PORT [SCENE ...]]
# scenes: traffic (a police car through town), roadcop, cybercop (the rare ones), bike (a police
# bike), arrest (stopped in a car: pulled out, seated, driven to a cell), grab (taken across a bike
# and struggling free), bail (a robot jumps out, its car runs on), doom (termination: a cab taken
# over), gate (a horde at the gate, a player among the guards)
cd "$(dirname "$0")/../../.."
OUT=train/runs/police
BIN=target/release/play
PORT=${1:-8541}; [ $# -gt 0 ] && shift
SCENES=${*:-traffic bike arrest grab bail doom gate}
for s in $SCENES; do
  unset CAM CAM2 FOLLOW ACTS VEH_OFF; DEMO=; AT=6; DUR=30; START=; UNIT=0; MODEL=; CABS=0; POL=2,2; FOLLOW_ID=
  case $s in
    traffic) UNIT=0; DUR=40 ;;
    roadcop) UNIT=0; MODEL=roadcop; DUR=30 ;;
    cybercop) UNIT=0; MODEL=cybercop; DUR=30 ;;
    bike) UNIT=2; DUR=35 ;;
    arrest) DEMO=arrest; UNIT=0; POL=1,0; DUR=150 ;;
    grab) DEMO=grab; UNIT=1; POL=0,1; DUR=40; ACTS="16:E;16.3:E;16.6:E;16.9:E;17.2:E;17.5:E;17.8:E;18.1:E;18.4:E;18.7:E;19:E;19.3:E" ;;
    bail) DEMO=bail; UNIT=0; POL=1,0; DUR=30 ;;
    doom) DEMO=doom; CABS=1; POL=0,0; FOLLOW="-6,4,-6"; FOLLOW_ID=1; DUR=40 ;;
    gate) DEMO=gate; POL=0,0; AT=4; DUR=45 ;;
  esac
  rm -rf $OUT/frames-$s
  env PLAY_HORDE=- PLAY_SPIDERS=0 $( [ $CABS = 0 ] && echo PLAY_NO_CABS=1 ) GORYMATTER_STATE= ${START:+PLAY_START=$START} \
    PLAY_POLICE=$POL ${MODEL:+PLAY_POLICE_MODEL=$MODEL} ${DEMO:+PLAY_POLICE_DEMO=$DEMO PLAY_POLICE_AT=$AT} \
    nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/server-$s.log 2>&1 &
  pid=$!
  until grep -qs "listening" $OUT/server-$s.log; do sleep 1; kill -0 $pid || exit 1; done
  # (the subject's page first: player 1)
  SUN=1 DUR=$((DUR + 60)) ACTS=$ACTS NOSHOT=1 NAME=subject node $OUT/film.js $PORT $OUT/frames-$s-subject > $OUT/subject-$s.log 2>&1 &
  sub=$!
  until grep -qs "player 1 joined" $OUT/server-$s.log; do sleep 1; done
  SLOT=$(grep -oE "robots' traffic $UNIT: a [a-z]+ at \([^)]*\), slot [0-9]+" $OUT/server-$s.log | tail -1 | grep -oE "[0-9]+$")
  if [ $s = gate ]; then
    CAM="126.5,3.4,148.5,121,1.2,139"; SLOT=
  elif [ -n "$FOLLOW" ]; then
    SLOT=
  fi
  SUN=1 DUR=$DUR CAM=$CAM FOLLOW=$FOLLOW FOLLOW_ID=$FOLLOW_ID ${SLOT:+FOLLOW_VEH=$SLOT} NAME=film node $OUT/film.js $PORT $OUT/frames-$s > $OUT/film-$s.log 2>&1
  kill $sub 2>/dev/null; wait $sub 2>/dev/null
  kill $pid; wait $pid 2>/dev/null
  grep -E "police|robots' traffic" $OUT/server-$s.log | head -30
  tail -2 $OUT/film-$s.log
  sh train/runs/robot/encode.sh $PWD/$OUT/frames-$s $PWD/$OUT/$s${TAG:+-$TAG}.mp4
done
