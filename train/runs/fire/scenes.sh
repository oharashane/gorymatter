#!/bin/bash
# D-188's pictures: a server of this build on PORT with fire's demo (`PLAY_FIRE_DEMO`, firedemo.rs),
# at night, filmed by film.js and made an MP4 by train/runs/carguns/mp4.sh:
# train/runs/fire/{alley,zombie,car,crash,rearend}.mp4 and stills in each scene's folder.
#   [NAME=folder] bash train/runs/fire/scenes.sh PORT SCENE [ENV=VALUE ...]   (SCENE: alley, zombie, car, crash, rearend, cyber, petrol, wind)
cd "$(dirname "$0")/../../.."
OUT=train/runs/fire/${NAME:-$2}
BIN=target/release/play
PORT=$1; SCENE=$2; shift 2
rm -rf $OUT $OUT.server.log; mkdir -p $OUT
env PLAY_HORDE=- PLAY_SPIDERS=0 GORYMATTER_STATE= PLAY_START=${START:--20,150} PLAY_FIRE_DEMO=$SCENE PLAY_FIRE_DEMO_AT=${AT:-25} "$@" nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT.server.log 2>&1 &
pid=$!
until grep -qs "listening" $OUT.server.log; do sleep 1; kill -0 $pid || exit 1; done
SCENE=$SCENE node train/runs/fire/film.js $PORT $OUT $OUT.server.log
kill $pid; wait $pid 2>/dev/null
grep -E "fire demo: (alley|zombie|car|crash|rearend|cyber|petrol|wind):|W let go|smokes|overheated|spell|caught|burnt|spilled|gave|tore|blew|fire out|blew out|sparks|battery|rammed" $OUT.server.log | head -40
sh train/runs/carguns/mp4.sh $OUT $OUT.mp4
