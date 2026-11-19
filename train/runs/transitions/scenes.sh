#!/bin/bash
# D-193's pictures: a server of this build on PORT (8473 unless given) for the car and the bike, the
# page's player started on open ground (START), the vehicle beside them (`PLAY_TRANSIT_DEMO`), filmed
# by film.js first person and from a second player's view and made MP4s by train/runs/carguns/mp4.sh:
# train/runs/transitions/{carin,carout,bikeon,bikeoff}-{a,o}.mp4 (a: the player's own eye; o: the
# watcher's, close beside the vehicle); and `zap` (round two): zap-{a,o}.mp4, the first player sent
# 10 m off by the robots' zap (the owner's q197); `bikelift`: lift-bikeon-{a,o}.mp4, the motorbike lying
# on its side lifted upright by hand before the leg goes over (q199); `stairs`: stairs-{a,o}.mp4, up the
# hospital's stairwell to the roof and down (q198).
#   bash train/runs/transitions/scenes.sh [PORT [car|bike ...]]
cd "$(dirname "$0")/../../.."
OUT=train/runs/transitions
BIN=target/release/play
PORT=${1:-8473}; [ $# -gt 0 ] && shift
SCENES=${*:-car bike}
for s in $SCENES; do
  rm -f $OUT/$s-server.log
  start=${START:--20,150}; [ $s = stairs ] && start='27.85,160.9;-20,150'
  env PLAY_HORDE=- PLAY_SPIDERS=0 GORYMATTER_STATE= PLAY_TRANSIT_DEMO=$s PLAY_START=$start nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/$s-server.log 2>&1 &
  pid=$!
  until grep -qs "listening" $OUT/$s-server.log; do sleep 1; kill -0 $pid || exit 1; done
  node $OUT/film.js $PORT $OUT $s
  kill $pid; wait $pid 2>/dev/null
  grep -E "transit demo|squeeze|could not|joined" $OUT/$s-server.log | head -10
  case $s in car) parts="carin carout" ;; bike) parts="bikeon bikeoff" ;; zap|stairs) parts="$s" ;; bikelift) parts="bikeon bikeoff" ;; esac
  for p in $parts; do
    name=$p; [ $s = bikelift ] && name=lift-$p
    for w in a o; do sh train/runs/carguns/mp4.sh $OUT/$p/$w $OUT/$name-$w.mp4; done
  done
done
