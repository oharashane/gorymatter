#!/bin/bash
# D-189's pictures: for each scene, a server of this build on PORT (8532 unless given) and one page
# filming it (film.js; its player is the one the scene is about), each made an MP4 by
# train/runs/robot/encode.sh: train/runs/base/<scene>.mp4.
#   bash train/runs/base/scenes.sh [PORT [SCENE ...]]     scenes: above zombie caught breakout doom zap zapnear zapfar zapwall zapledge
cd "$(dirname "$0")/../../.."
OUT=train/runs/base
BIN=target/release/play
PORT=${1:-8532}; [ $# -gt 0 ] && shift
SCENES=${*:-above zombie caught breakout doom}
for s in $SCENES; do
  unset CAM CAM2 FOLLOW ACTS; DEMO=; AT=6; DUR=20; START=110,165; WAND=; SUBJECT=; WHO=
  case $s in
    above) CAM="112,150,60,112,0,170"; CAM2="123,7,112,123,2,150"; DUR=16 ;;
    zombie) DEMO=zombie; AT=4; START=121,158; CAM="125.5,2.8,147.5,121,1.3,138"; DUR=30 ;;
    caught) DEMO=caught; AT=10; SUBJECT=1; WHO=2; START="74,153;100,190"; CAM="79,4.5,157,63,1,146"; DUR=85 ;;
    breakout) DEMO=breakout; AT=3; WAND=1; SUBJECT=1; START="74,153;100,190"; CAM="65.5,2.6,147.5,60.5,1.2,144";
      ACTS="5:yaw=-1.5708;5:look=-0.47;6:E;7:yaw=2.31;7:look=0;7.2:key=KeyW+;7.8:key=KeyW-;8.5:slot=3;9:yaw=-1.515;9:look=-0.15;9.5:grab=1;10:key=KeyS+;12.5:key=KeyS-;12.5:grab=0;13.5:look=0;13.5:goto=58.8,145.5;16:goto=63.8,145.45"; DUR=30 ;;
    zapwall) DEMO=zapwall; AT=6; START=100,152; CAM="85,5.0,137.85,90,0.8,137.85"; DUR=16 ;;
    zapnear) DEMO=zapnear; AT=8; START=121,151; CAM="124,2.6,147.5,124,0.4,141.5"; DUR=16 ;;
    zapledge) DEMO=zapledge; AT=6; START=74,180; CAM="72,3.0,182,80,1.0,189"; DUR=20 ;;
    zapfar) DEMO=zapfar; AT=8; START=121,151; CAM="128.5,3.2,150.5,128.5,1.0,142"; DUR=16 ;;
    zap) DEMO=zap; AT=8; START=121,151; CAM="125.5,2.8,147.5,121,1.3,139"; DUR=20 ;;
    doom) DEMO=doom; AT=10; SUBJECT=1; WHO=2; START="110,148;100,190"; FOLLOW="-5.5,3.2,-4.5"; DUR=60 ;;
  esac
  # (an earlier film's server log gone first: its "listening" was read before the new server began)
  rm -rf $OUT/frames-$s $OUT/server-$s.log
  env PLAY_HORDE=- PLAY_SPIDERS=0 PLAY_NO_CABS=1 GORYMATTER_STATE= PLAY_START=$START ${DEMO:+PLAY_BASE_DEMO=$DEMO PLAY_BASE_AT=$AT} ${WHO:+PLAY_BASE_WHO=$WHO} ${WAND:+PLAY_WAND=1} \
    nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/server-$s.log 2>&1 &
  pid=$!
  until grep -qs "listening" $OUT/server-$s.log; do sleep 1; kill -0 $pid || exit 1; done
  if [ -n "$SUBJECT" ]; then
    # (the one the scene is about on a page of its own, joined first; the camera's page apart)
    SUN=1 DUR=$((DUR + 60)) ACTS=$ACTS NOSHOT=1 NAME=subject node $OUT/film.js $PORT $OUT/frames-$s-subject > $OUT/subject-$s.log 2>&1 &
    sub=$!
    until grep -qs "player 1 joined" $OUT/server-$s.log; do sleep 1; done
    SUN=1 DUR=$DUR CAM=$CAM CAM2=$CAM2 FOLLOW=$FOLLOW FOLLOW_ID=1 NAME=film node $OUT/film.js $PORT $OUT/frames-$s > $OUT/film-$s.log 2>&1
    kill $sub 2>/dev/null; wait $sub 2>/dev/null
  else
    SUN=1 DUR=$DUR CAM=$CAM CAM2=$CAM2 FOLLOW=$FOLLOW ACTS=$ACTS NAME=film node $OUT/film.js $PORT $OUT/frames-$s > $OUT/film-$s.log 2>&1
  fi
  kill $pid; wait $pid 2>/dev/null
  grep -E "the base|robot's blow|base's door|robots' base" $OUT/server-$s.log | head -20
  tail -2 $OUT/film-$s.log
  sh train/runs/robot/encode.sh $PWD/$OUT/frames-$s $PWD/$OUT/$s${TAG:+-$TAG}.mp4
done
