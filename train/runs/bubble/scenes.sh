#!/bin/bash
# D-194's pictures: the robots' electric bubble. For each scene, a server of this build on PORT (8571
# unless given), the subject's page (the first player, the one caught) and the camera's page filming
# (train/runs/police/film.js), made an MP4 by train/runs/robot/encode.sh: train/runs/bubble/<scene>.mp4.
#   bash train/runs/bubble/scenes.sh [PORT [SCENE ...]]
# scenes: foot (provoked by the cells: a base robot's bubble, walked to a cell), car (stopped in a
# sedan: pulled out, bubbled, towed behind the police car), bike (on foot in the road: a police
# bike's bubble, towed), cell (the foot scene filmed at the cell's door: in through the doorway,
# set down, the door shut, the bubble fading, walking again), rescue (a friend's crate flung by the
# wand at the robot walking the bubble: it loses it), knock (the crate at the bubble: knocked out),
# jail (jailed, the wand taken off the table, the cell's door torn off its hinge with it), tug and
# tugfar (a friend's wand on the bubble from 3.5 m wins it, from 9 m loses), escape (freed by the
# crate, walking off: targeted for termination), window (the wand back off the table, its grab
# pulling three of the window's bars out, out through it: the subject's own keys)
cd "$(dirname "$0")/../../.."
OUT=train/runs/bubble
BIN=target/release/play
FILM=train/runs/police/film.js
PORT=${1:-8571}; [ $# -gt 0 ] && shift
SCENES=${*:-foot cell car bike}
for s in $SCENES; do
  unset CAM CAM2 FOLLOW FOLLOW_ID VEH_OFF VEH_AT ACTS FRIEND; ENVS=; DUR=60; UNIT=0; SLOT=
  case $s in
    foot) ENVS="PLAY_BASE_DEMO=caught PLAY_BASE_AT=10 PLAY_BASE_WHO=2 PLAY_START=74,153;100,190 PLAY_POLICE=0,0"; CAM="72,3.6,158,64,1,146"; DUR=100 ;;
    cell) ENVS="PLAY_BASE_DEMO=caught PLAY_BASE_AT=10 PLAY_BASE_WHO=2 PLAY_START=74,153;100,190 PLAY_POLICE=0,0"; CAM="67,2.6,140.2,58.8,0.9,145.2"; DUR=100 ;;
    rescue|knock) ENVS="PLAY_BASE_DEMO=caught PLAY_BASE_AT=10 PLAY_BASE_WHO=2 PLAY_START=74,153;100,190 PLAY_POLICE=0,0 PLAY_BUBBLE_DEMO=$s PLAY_BUBBLE_AT=7"; CAM="81,3.8,160,71,1,151"; DUR=50 ;;
    tug|tugfar) ENVS="PLAY_BASE_DEMO=caught PLAY_BASE_AT=10 PLAY_BASE_WHO=3 PLAY_START=74,153;100,190;100,192 PLAY_POLICE=0,0 PLAY_BUBBLE_DEMO=$s PLAY_BUBBLE_AT=7"; CAM="81,3.8,160,71,1,151"; FRIEND=1; DUR=50 ;;
    escape) ENVS="PLAY_BASE_DEMO=caught PLAY_BASE_AT=10 PLAY_BASE_WHO=2 PLAY_START=74,153;100,190 PLAY_POLICE=0,0 PLAY_BUBBLE_DEMO=escape PLAY_BUBBLE_AT=7"; CAM="82,4.5,161,70,1,150"; DUR=60 ;;
    window) ENVS="PLAY_BASE_DEMO=breakout PLAY_BASE_AT=3 PLAY_BASE_WHO=2 PLAY_START=74,153;100,190 PLAY_POLICE=0,0 PLAY_WAND=1"; CAM="60.9,2.5,145.9,56.1,1.1,144.2";
      ACTS="5:yaw=-1.5708;5:look=-0.47;6:E;7:slot=3;7.5:look=0;8:goto=57.1,144.2;10.0:face=55.85,144.5;10.0:look=0.05;10.3:grab=1;10.7:key=KeyS+;11.3:key=KeyS-;11.6:grab=0;11.8:goto=57.1,144.2;13.5:face=55.85,144.3;13.5:look=0.05;13.8:grab=1;14.2:key=KeyS+;14.8:key=KeyS-;15.1:grab=0;15.3:goto=57.1,144.2;17.0:face=55.85,144.1;17.0:look=0.05;17.3:grab=1;17.7:key=KeyS+;18.3:key=KeyS-;18.6:grab=0;18.8:goto=57.1,144.2;20.5:goto=57.0,144.3;22.0:goto=53.0,144.3"; DUR=40 ;;
    jail) ENVS="PLAY_BASE_DEMO=breakout PLAY_BASE_AT=3 PLAY_BASE_WHO=2 PLAY_START=74,153;100,190 PLAY_POLICE=0,0 PLAY_WAND=1"; CAM="65.5,2.6,147.5,60.5,1.2,144";
      ACTS="5:yaw=-1.5708;5:look=-0.47;6:E;7:yaw=2.31;7:look=0;7.2:key=KeyW+;7.8:key=KeyW-;8.5:slot=3;9:yaw=-1.515;9:look=-0.15;9.5:grab=1;10:key=KeyS+;12.5:key=KeyS-;12.5:grab=0;13.5:look=0;13.5:goto=58.8,145.5;16:goto=63.8,145.45"; DUR=30 ;;
    car) ENVS="PLAY_POLICE_DEMO=arrest PLAY_POLICE_AT=6 PLAY_POLICE=1,0"; UNIT=0; VEH_OFF="3.5,5.5,-15"; VEH_AT="0,0.8,-3"; DUR=110 ;;
    bike) ENVS="PLAY_POLICE_DEMO=grab PLAY_POLICE_AT=20 PLAY_POLICE=0,1"; UNIT=0; VEH_OFF="3.0,3.2,-9"; VEH_AT="0,0.8,-2"; DUR=55 ;;
  esac
  rm -rf $OUT/frames-$s $OUT/frames-$s-subject; rm -f $OUT/server-$s.log
  env PLAY_HORDE=- PLAY_SPIDERS=0 PLAY_NO_CABS=1 GORYMATTER_STATE= $ENVS \
    nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/server-$s.log 2>&1 &
  pid=$!
  until grep -qs "listening" $OUT/server-$s.log; do sleep 1; kill -0 $pid || exit 1; done
  SUN=1 DUR=$((DUR + 60)) ACTS=$ACTS NOSHOT=1 NAME=subject node $FILM $PORT $OUT/frames-$s-subject > $OUT/subject-$s.log 2>&1 &
  sub=$!
  n=0; until grep -qs "player 1 joined" $OUT/server-$s.log; do sleep 1; n=$((n + 1)); if [ $n -gt 180 ]; then echo "scene $s: no subject"; kill $sub $pid; continue 2; fi; done
  # (a friend's page of its own, the second player, its wand drawn on 3: the tug's)
  if [ -n "$FRIEND" ]; then
    SUN=1 DUR=$((DUR + 60)) ACTS="2:slot=3" NOSHOT=1 NAME=friend node $FILM $PORT $OUT/frames-$s-friend > $OUT/friend-$s.log 2>&1 &
    fr=$!
    n=0; until grep -qs "player 2 joined" $OUT/server-$s.log; do sleep 1; n=$((n + 1)); [ $n -gt 180 ] && break; done
  fi
  if [ -n "$VEH_OFF" ]; then
    SLOT=$(grep -oE "robots' traffic $UNIT: a [a-z]+ at \([^)]*\), slot [0-9]+" $OUT/server-$s.log | tail -1 | grep -oE "[0-9]+$")
  fi
  env SUN=1 DUR=$DUR CAM=$CAM FOLLOW=$FOLLOW FOLLOW_ID=$FOLLOW_ID ${VEH_OFF:+VEH_OFF=$VEH_OFF} ${VEH_AT:+VEH_AT=$VEH_AT} ${SLOT:+FOLLOW_VEH=$SLOT} NAME=film node $FILM $PORT $OUT/frames-$s > $OUT/film-$s.log 2>&1
  kill $sub 2>/dev/null; wait $sub 2>/dev/null
  [ -n "$FRIEND" ] && { kill $fr 2>/dev/null; wait $fr 2>/dev/null; }
  kill $pid; wait $pid 2>/dev/null
  grep -E "bubble|police unit|base.s door" $OUT/server-$s.log | head -20
  tail -1 $OUT/film-$s.log
  sh train/runs/robot/encode.sh $PWD/$OUT/frames-$s $PWD/$OUT/$s.mp4
done
