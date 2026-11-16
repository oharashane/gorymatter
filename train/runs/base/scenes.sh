#!/bin/bash
# D-189's pictures: for each scene, a server of this build on PORT (8532 unless given) and one page
# filming it (film.js; its player is the one the scene is about), each made an MP4 by
# train/runs/robot/encode.sh: train/runs/base/<scene>.mp4.
#   bash train/runs/base/scenes.sh [PORT [SCENE ...]]     scenes: above zombie caught breakout doom
cd "$(dirname "$0")/../../.."
OUT=train/runs/base
BIN=target/release/play
PORT=${1:-8532}; [ $# -gt 0 ] && shift
SCENES=${*:-above zombie caught breakout doom}
for s in $SCENES; do
  unset CAM CAM2 FOLLOW ACTS; DEMO=; AT=6; DUR=20; START=110,165; WAND=
  case $s in
    above) CAM="112,150,60,112,0,170"; CAM2="123,7,112,123,2,150"; DUR=16 ;;
    zombie) DEMO=zombie; AT=4; START=114.6,147.5; CAM="121,4.2,154,118,1.2,137"; DUR=26 ;;
    caught) DEMO=caught; AT=5; START=74,153; CAM="79,4.5,157,63,1,146"; DUR=60 ;;
    breakout) DEMO=breakout; AT=3; WAND=1; START=74,153; CAM="65.5,2.6,147.5,60.5,1.2,144";
      ACTS="5:yaw=-1.5708;5:look=-0.47;6:E;8:slot=3;9:yaw=-2.915;9:look=-0.21;10:grab=1;12.5:grab=0;13.5:yaw=-2.5;13.5:look=0;14:key=KeyW+;15.2:key=KeyW-"; DUR=24 ;;
    doom) DEMO=doom; AT=4; START=100,158; FOLLOW="4.5,3.2,-5.5"; DUR=45 ;;
  esac
  rm -rf $OUT/frames-$s
  env PLAY_HORDE=- PLAY_SPIDERS=0 PLAY_NO_CABS=1 GORYMATTER_STATE= PLAY_START=$START ${DEMO:+PLAY_BASE_DEMO=$DEMO PLAY_BASE_AT=$AT} ${WAND:+PLAY_WAND=1} \
    nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/server-$s.log 2>&1 &
  pid=$!
  until grep -qs "listening" $OUT/server-$s.log; do sleep 1; kill -0 $pid || exit 1; done
  SUN=1 DUR=$DUR CAM=$CAM CAM2=$CAM2 FOLLOW=$FOLLOW ACTS=$ACTS NAME=film node $OUT/film.js $PORT $OUT/frames-$s > $OUT/film-$s.log 2>&1
  kill $pid; wait $pid 2>/dev/null
  grep -E "the base|robot's blow|base's door|robots' base" $OUT/server-$s.log | head -20
  tail -2 $OUT/film-$s.log
  sh train/runs/robot/encode.sh $PWD/$OUT/frames-$s $PWD/$OUT/$s.mp4
done
