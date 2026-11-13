#!/bin/bash
# D-163's pictures: each scene a server of this build on port 8400 with PLAY_KIT_DEMO and its knobs,
# filmed by film.js, made an MP4 by mp4.sh.
#   bash train/runs/carguns/scenes.sh [scene...]
cd "$(dirname "$0")/../../.."
OUT=train/runs/carguns
BIN=target/release/play
PORT=8400
AT=45; AGAIN=40
run() { # name model camera look end [env...]
  local name=$1 model=$2 cam=$3 look=$4 end=$5; shift 5
  echo "== $name"
  # (the last run's log away first: its "listening" was read before the new server wrote its own)
  rm -f $OUT/$name-server.log
  env PLAY_HORDE=- PLAY_SPIDERS=0 GORYMATTER_STATE=$OUT/state "$@" nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/$name-server.log 2>&1 &
  local pid=$!
  until grep -qs "listening" $OUT/$name-server.log; do sleep 1; kill -0 $pid || return; done
  AT=$AT AGAIN=$AGAIN MODEL=$model CAM=$cam LOOK=$look END=$end SUN=${SUN:-0} MENU=${MENU:-0} MEASURE=${MEASURE:-0} STILL=$STILL QUIET=${QUIET:-2} FIRE_FROM=${FIRE_FROM:-4} \
    node $OUT/film.js $PORT $OUT/frames-$name
  kill $pid; wait $pid 2>/dev/null
  [ "${MENU:-0}" = 1 ] || [ "${MEASURE:-0}" = 1 ] || [ -n "$STILL" ] || sh $OUT/mp4.sh $OUT/frames-$name $OUT/gun-$name.mp4
}
want() { [ $# -eq 0 ] || [[ " $SCENES " == *" $1 "* ]]; }
SCENES="$*"
D="PLAY_KIT_DEMO"
if want hood; then run hood sedan -5.5,3.2,-4.5 0,0.5,9 16 $D=chaingun@sedan,$AT,$AGAIN PLAY_KIT_AT=track PLAY_KIT_DRIVE="k16,0@1-16" PLAY_KIT_ZOMBIES=12,22,2.5,1.6 PLAY_KIT_FIRE="auto@2.5-16"; fi
if want turret; then run turret pickup 0,6.5,-10 0,0.5,9 18 $D=turret@pickup,$AT,$AGAIN PLAY_KIT_AT=track PLAY_KIT_GUNNER=1 PLAY_KIT_DRIVE="k10,0@3-18" PLAY_KIT_ZOMBIES=10,10,4,6 PLAY_KIT_FIRE="auto@4-18"; fi
if want eyes; then CAM=eyes run eyes pickup eyes eyes 16 $D=turret@pickup,$AT,$AGAIN PLAY_KIT_AT=track PLAY_KIT_GUNNER=1 PLAY_KIT_DRIVE="k8,0@3-16" PLAY_KIT_ZOMBIES=10,10,4,6 PLAY_KIT_FIRE="auto@4-16"; fi
if want menu; then MENU=1 run menu pickup -4.5,2.4,5.5 0,0.6,0 0 $D=chaingun+turret@pickup,$AT,$AGAIN PLAY_KIT_AT=bay PLAY_KIT_MENU=3; fi
# the page's cost of a long burst (MEASURE=1): a sedan parked on the track firing straight up it, no
# zombies, 10 s; and the same driving through the hood scene's zombies
if want cost; then MEASURE=1 QUIET=3.5 FIRE_FROM=5 run cost sedan -5.5,3.2,-4.5 0,0.5,9 15 $D=chaingun@sedan,$AT,$AGAIN PLAY_KIT_AT=track PLAY_KIT_FIRE="0,0.02@4-15"; fi
if want costz; then MEASURE=1 QUIET=2.4 FIRE_FROM=4 run costz sedan -5.5,3.2,-4.5 0,0.5,9 16 $D=chaingun@sedan,$AT,$AGAIN PLAY_KIT_AT=track PLAY_KIT_DRIVE="k16,0@1-16" PLAY_KIT_ZOMBIES=12,22,2.5,1.6 PLAY_KIT_FIRE="auto@2.5-16"; fi
# the keys' reminder (D-162) as you get in: at the wheel of a sedan with the chain gun, and in a pickup's
# turret's seat (STILL: one picture)
if want keys-gun; then STILL=6 CAM=eyes run keys-gun sedan eyes eyes 8 $D=chaingun@sedan,$AT,$AGAIN PLAY_KIT_AT=track PLAY_SEAT=kits,48; fi
if want keys-turret; then STILL=2.6 CAM=eyes run keys-turret pickup eyes eyes 8 $D=turret@pickup,$AT,$AGAIN PLAY_KIT_AT=track PLAY_KIT_GUNNER=2; fi
