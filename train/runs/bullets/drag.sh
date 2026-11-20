#!/bin/bash
# D-198's addition's films (air drag, the `round_drag` setting, written to a settings file of the
# scene's own): a server of this build on PORT (8478 unless given), alpha with the gun and film the
# camera, filmed by drag.js by day; each made an MP4 with its captions by mp4.py:
# train/runs/bullets/up-pistol.mp4, up-rifle.mp4 (and up.mp4, the two together) and drop.mp4.
#   bash train/runs/bullets/drag.sh [PORT [SCENE ...]]
cd "$(dirname "$0")/../../.."
OUT=train/runs/bullets
BIN=target/release/play
PORT=${1:-8478}; [ $# -gt 0 ] && shift
SCENES=${*:-up-pistol up-rifle drop}
for s in $SCENES; do
  job='{}'
  case $s in
    up-pistol) guns=pistol; start='-39,-20;-30,-20'; sc=up; gun=pistol ;;
    up-rifle) guns=rifle; start='-240,-240;-232,-240'; sc=up; gun=rifle ;;
    drop) guns=rifle; start='-240,-120;-236,-126'; sc=drop; gun=rifle
      job='{"at":[-97.2,1.62,272.4],"cam":[-93.6,0.9,268.4,-97.4,0.6,272.4],"slow":10,"ms":7000}' ;;
  esac
  rm -rf "${OUT:?}/$s" "$OUT/$s-server.log"
  mkdir -p $OUT/$s
  SET=$(realpath $OUT/$s)/settings.json
  echo '{"settings": {"round_drag": 0}}' > $SET
  env PLAY_HORDE=- PLAY_SPIDERS=0 PLAY_NO_POLICE=1 GORYMATTER_STATE= GORYMATTER_SETTINGS=$SET PLAY_GUNS=$guns PLAY_START="$start" nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT/$s-server.log 2>&1 &
  pid=$!
  until grep -qs "listening" $OUT/$s-server.log; do sleep 1; kill -0 $pid || exit 1; done
  GUN=$gun FILM_JOB="$job" node $OUT/drag.js $PORT $OUT/$s $sc $SET
  kill $pid; wait $pid 2>/dev/null
  [ -f $OUT/$s/seen/times.txt ] && python3 $OUT/mp4.py $OUT/$s/seen $OUT/$s.mp4 0
done
if [ -f $OUT/up-pistol.mp4 ] && [ -f $OUT/up-rifle.mp4 ]; then
  printf "file '%s'\nfile '%s'\n" "$(realpath $OUT/up-pistol.mp4)" "$(realpath $OUT/up-rifle.mp4)" > $OUT/up-list.txt
  nice -n 19 ffmpeg -y -loglevel error -f concat -safe 0 -i $OUT/up-list.txt -c copy $OUT/up.mp4
fi
