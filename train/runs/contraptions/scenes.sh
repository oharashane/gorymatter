#!/bin/bash
# D-158's pictures: each scene a server of this build on port 8400 with PLAY_KIT_DEMO and its knobs,
# filmed by film.js, made an MP4 by mp4.sh.
#   bash train/runs/contraptions/scenes.sh [scene...]
cd "$(dirname "$0")/../../.."
OUT=train/runs/contraptions
BIN=target/release/play
PORT=8400
AT=45; AGAIN=40
run() { # name model camera look end [env...]
  local name=$1 model=$2 cam=$3 look=$4 end=$5; shift 5
  echo "== $name"
  env PLAY_HORDE=- PLAY_SPIDERS=0 GORYMATTER_STATE=$OUT/state "$@" nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/$name-server.log 2>&1 &
  local pid=$!
  until grep -q "listening" $OUT/$name-server.log; do sleep 1; kill -0 $pid || return; done
  AT=$AT AGAIN=$AGAIN MODEL=$model CAM=$cam LOOK=$look END=$end SUN=${SUN:-0} MENU=${MENU:-0} \
    node $OUT/film.js $PORT $OUT/frames-$name
  kill $pid; wait $pid 2>/dev/null
  [ "${MENU:-0}" = 1 ] || sh $OUT/mp4.sh $OUT/frames-$name $OUT/kit-$name.mp4
}
want() { [ $# -eq 0 ] || [[ " $SCENES " == *" $1 "* ]]; }
SCENES="$*"
D="PLAY_KIT_DEMO"
if want menu; then MENU=1 run menu sedan -3.2,1.7,4.2 0,0.5,0.5 0 $D=plow+hydraulics+saw@sedan,$AT,$AGAIN PLAY_KIT_MENU=3; fi
if want plow; then run plow sedan -4.8,2.2,7.5 0,0.4,1.5 14 $D=plow@sedan,$AT,$AGAIN PLAY_KIT_AT=track PLAY_KIT_DRIVE="k28,0@1-14" PLAY_KIT_CRATES=7,22 PLAY_KIT_ZOMBIES=4,34,5,0.4 PLAY_KIT_PLOW="up@0.5;down@0.9"; fi
if want hydraulics; then run hydraulics sedan 6.5,1.4,0.5 0,0.6,0.3 16 $D=hydraulics@sedan,$AT,$AGAIN PLAY_KIT_AT=track PLAY_KIT_HYD="1@1-3;1@5-5.1;2@7-7.25;2@9.5-9.75;12@12-14"; fi
if want hitch; then run hitch pickup -5,4,-13 0,0.5,2 18 $D=hitch@pickup,$AT,$AGAIN PLAY_KIT_AT=track PLAY_KIT_DRIVE="k30,0@1-8;k22,0.45@8-14;-1,0@14-18"; fi
if want winch; then run winch pickup 8,4.5,-6 0,0,-6.5 18 $D=winch@pickup,$AT,$AGAIN PLAY_KIT_AT=track PLAY_KIT_WRECK=9 PLAY_KIT_DRIVE="k12,0@2-12;-1,0@12-13" PLAY_KIT_KEYS="2@13-18"; fi
if want saw; then run saw sedan -5.5,2.4,6.5 0,1.0,1.5 16 $D=saw@sedan,$AT,$AGAIN PLAY_KIT_AT=track PLAY_KIT_KEYS="8@0.5-0.6" PLAY_KIT_DRIVE="k12,0@2.5-18" PLAY_KIT_ZOMBIES=6,12,4,1.05; fi
if want cowcatcher; then run cowcatcher sedan -4.2,1.9,7 0,0.4,1.5 12 $D=cowcatcher@sedan,$AT,$AGAIN PLAY_KIT_AT=track PLAY_KIT_DRIVE="k35,0@1-12" PLAY_KIT_ZOMBIES=3,30,1.5,0.4; fi
if want bay; then MENU=1 run bay pickup -4.5,2.6,5.5 0,0.6,0 0 $D=winch+cowcatcher+saw@pickup,$AT,$AGAIN PLAY_KIT_AT=bay PLAY_KIT_MENU=3; fi
