#!/bin/bash
# D-201's films in the game's page: a server of this build on PORT (8474 unless given) for each
# piece, PLAY_DRIVE_DEMO set to it, the model and POLICY; filmed by film.js, made MP4s by
# train/runs/carguns/mp4.sh, the page checked by train/runs/zfight/pageerr.js after.
#   POLICY=/abs/path.gmpl MODEL=sedan bash train/runs/learndrive/scenes.sh [PORT [PIECE ...]]
# Writes train/runs/learndrive2/films/PIECE-MODEL.mp4 and PIECE-MODEL-server.log.
cd "$(dirname "$0")/../../.."
OUT=${FILMS:-train/runs/learndrive2/films}
BIN=target/release/play
PORT=${1:-8474}; [ $# -gt 0 ] && shift
PIECES=${*:-turn-2}
MODEL=${MODEL:-sedan}
mkdir -p "$OUT"
for p in $PIECES; do
  name=$p-$MODEL
  rm -rf "${OUT:?}/${name:?}"
  env PLAY_HORDE=- PLAY_SPIDERS=0 PLAY_NO_CABS=1 PLAY_NO_POLICE=1 PLAY_NO_TRACK=1 PLAY_NO_HELI=1 GORYMATTER_STATE= \
    PLAY_DRIVE_DEMO="$p,$MODEL,$POLICY" nice -n 19 taskset -c ${FILM_CPUS:-4-7} $BIN --bind 127.0.0.1:$PORT > "$OUT/$name-server.log" 2>&1 &
  pid=$!
  until grep -qs "listening" "$OUT/$name-server.log"; do sleep 1; kill -0 $pid || exit 1; done
  slot=$(sed -n 's/.*drive demo: .* slot \([0-9]*\),.*/\1/p' "$OUT/$name-server.log" | head -1)
  # (the film's page first: the driver sets off 3 s after the first page joins; the page check after)
  node train/runs/learndrive/film.js $PORT "$OUT/$name" "$slot" "${SECS:-45}"
  node train/runs/zfight/pageerr.js $PORT
  kill $pid; wait $pid 2>/dev/null
  grep -E "drive demo" "$OUT/$name-server.log" | head -4
  sh train/runs/carguns/mp4.sh "$OUT/$name" "$OUT/$name.mp4"
done
