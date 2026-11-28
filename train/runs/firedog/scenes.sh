#!/bin/bash
# D-207's pictures: for each scene, a server of this build on PORT (8231 unless given) with the fire
# dog on (`PLAY_FIREDOG=1`) and its scene (`PLAY_FIREDOG_DEMO`), the subject's page (the first
# player, started by `PLAY_START`), the scene's clock running from when the camera's page joins and the camera's
# page filming the dog (film.js, FOLLOW_OBJ: its torso's object, from the server's log), made an MP4
# by train/runs/robot/encode.sh, then phone-sized (640 wide) with a contact sheet (a frame every
# 2 s): train/runs/firedog/<scene>.mp4 and <scene>-sheet.png.
#   bash train/runs/firedog/scenes.sh [PORT [SCENE ...]]
# scenes: round (it walks its round outside the fence), zombies (four zombies ahead of it on its
# round: it burns them), player (the subject provokes it: it comes and flames them), tank (the
# same, then a rifle round in its tank: the blast), legs (two legs off: unable to move, it destroys
# itself 25 s on), knock (knocked over three times, from one side then the other: it gets up each
# time and walks on; D-207's third addition)
cd "$(dirname "$0")/../../.."
OUT=train/runs/firedog
BIN=target/release/play
PORT=${1:-8231}; [ $# -gt 0 ] && shift
SCENES=${*:-round zombies player tank legs knock}
for s in $SCENES; do
  # (the subject and the camera's own player start out of the way east of the gate unless the
  # scene needs the subject by the dog)
  DEMO=$s; AT=25; DUR=50; OFF="2.6,1.3,-3.2"; OFF2=; SWITCH=; START="150,122;154,120"; HOLD=6
  case $s in
    round) DEMO=walk; DUR=30 ;;
    zombies) DUR=70; OFF="-2.8,1.5,-3.4" ;;
    player) DUR=50; START="97,130;154,120"; OFF="3.2,1.5,-3.6" ;;
    tank) DUR=50; START="97,130;154,120"; OFF="4.5,2.2,-6" ;;
    legs) DUR=70; OFF="3,1.4,-3.6" ;;
    knock) DUR=50; AT=8; OFF="2.4,1.2,-3.0"; HOLD=30 ;;
  esac
  rm -rf $OUT/frames-$s $OUT/frames-$s-subject; rm -f $OUT/server-$s.log
  env PLAY_HORDE=- PLAY_SPIDERS=0 PLAY_NO_CABS=1 PLAY_POLICE=0,0 GORYMATTER_STATE= PLAY_FIREDOG=1 \
    PLAY_FIREDOG_DEMO=$DEMO PLAY_FIREDOG_AT=$AT PLAY_START=$START ${EXTRA_ENV} \
    nice -n 19 systemd-run --user --scope -q -p MemoryMax=16G -p MemorySwapMax=0 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/server-$s.log 2>&1 &
  pid=$!
  until grep -qs "listening" $OUT/server-$s.log; do sleep 1; kill -0 $pid || exit 1; done
  # (the subject's page first: player 1)
  SUN=1 DUR=$((DUR + 60)) NOSHOT=1 NAME=subject node $OUT/film.js $PORT $OUT/frames-$s-subject > $OUT/subject-$s.log 2>&1 &
  sub=$!
  n=0; until grep -qs "player 1 joined" $OUT/server-$s.log; do sleep 1; n=$((n + 1)); if [ $n -gt 240 ] || ! kill -0 $sub 2>/dev/null; then echo "scene $s: the subject never joined"; break; fi; done
  OBJ=$(grep -oE "the fire dog [0-9]+ t=[0-9.]+: on its round .* object [0-9]+" $OUT/server-$s.log | tail -1 | grep -oE "[0-9]+$")
  env SUN=1 VIEW=640,360 HOLD=$HOLD DUR=$DUR FOLLOW_OBJ=$OBJ OBJ_OFF=$OFF ${OFF2:+OBJ_OFF2=$OFF2} ${SWITCH:+SWITCH=$SWITCH} \
    NAME=film node $OUT/film.js $PORT $OUT/frames-$s > $OUT/film-$s.log 2>&1
  kill $sub 2>/dev/null; wait $sub 2>/dev/null
  # (nice, systemd-run --scope and taskset each exec the next: $pid is the server)
  kill $pid 2>/dev/null; wait $pid 2>/dev/null
  grep -E "the fire dog|player 1" $OUT/server-$s.log | head -40
  tail -2 $OUT/film-$s.log
  # (frames at their own times into a phone-sized MP4, and a contact sheet: a frame every 2 s)
  list=$(mktemp)
  awk -v d="$PWD/$OUT/frames-$s" '{ if (n) printf "duration %.3f\n", $2-t; printf "file %s/f%04d.png\n", d, $1; t=$2; n++ } END { printf "duration 0.1\n" }' $OUT/frames-$s/times.txt > $list
  nice -n 19 ffmpeg -y -loglevel error -f concat -safe 0 -i $list -vf "fps=30,scale=640:360,format=yuv420p" -c:v libx264 -crf 23 -movflags +faststart $OUT/$s.mp4
  nice -n 19 ffmpeg -y -loglevel error -i $OUT/$s.mp4 -vf "fps=1/2,scale=320:-2,tile=5x6" -frames:v 1 $OUT/$s-sheet.png
  rm -f $list
done
