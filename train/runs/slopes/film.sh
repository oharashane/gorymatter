#!/bin/bash
# D-186's addition, the film: four city zombies (two on each of the town's walks, size 1 at their
# clips' own rate) walk at you over seed 1987's 1 m hills (PLAY_HILLS=1, the town on day 0, by day),
# along the west street (x -41), whose road rises 1.8 m from the town's north edge to a swell's crest
# near z 0: `up`, you at the crest and they 25 to 48 m down the north side, walking up to you; `down`,
# they at the crest and 7 to 23 m past it, you 60 m down the north side, walking down to you. Filmed by
# train/runs/slopes/film.js and made an MP4 by train/runs/robot/encode.sh, after (the 104_02 walk as it
# ships, trained on slopes) and before (its -kerb file): train/runs/slopes/<up|down>-<after|before>.mp4.
#   bash train/runs/slopes/film.sh [PORT [SCENE-WHICH ...]]     (BIN another server binary)
cd "$(dirname "$0")/../../.."
OUT=train/runs/slopes
BIN=${BIN:-target/release/play}
PORT=${1:-8651}; [ $# -gt 0 ] && shift
for name in ${*:-up-after down-after up-before down-before}; do
  case $name in
    up-*) AT=-41,25; START=-41,0 ;;
    down-*) AT=-41,0; START=-41,60 ;;
  esac
  case $name in
    *-after) W=walk-104_02-r100-slope ;;
    *-before) W=walk-104_02-r100-kerb ;;
  esac
  H="city-zombie:$W@1,city-zombie:walk-16_15-kerb@1,city-zombie:$W@1,city-zombie:walk-16_15-kerb@1"
  rm -f $OUT/server-$name.log
  env PLAY_HORDE="$H" PLAY_HORDE_AT=$AT PLAY_START=$START PLAY_SPIDERS=0 PLAY_BATS=0 \
    PLAY_NO_BASE=1 PLAY_NO_POLICE=1 PLAY_NO_CABS=1 GORYMATTER_STATE= PLAY_TOWN_DAY=0 PLAY_HILLS=1 \
    nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/server-$name.log 2>&1 &
  pid=$!
  until grep -qs "listening" $OUT/server-$name.log; do sleep 1; kill -0 $pid || exit 1; done
  SECS=${SECS:-90} node train/runs/slopes/film.js $PORT $OUT/frames-$name > $OUT/film-$name.log 2>&1
  kill $pid; wait $pid 2>/dev/null
  echo "$name: $(grep -c 'a zombie (' $OUT/server-$name.log) zombies; $(tail -1 $OUT/film-$name.log)"
  sh train/runs/robot/encode.sh $PWD/$OUT/frames-$name $PWD/$OUT/$name.mp4
done
