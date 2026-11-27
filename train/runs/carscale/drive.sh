#!/bin/bash
# Carscale's drive-bys, one a car: the server with the pry demo's MODEL at its driver's wheel up
# the east main street (x 38, facing north), filmed by drive.js, made an mp4 (phone-sized, 640 px)
# by train/runs/carguns/mp4.sh. Under the memory cap.
#   bash train/runs/carscale/drive.sh PORT MODEL...
cd "$(dirname "$0")/../../.."
PORT=$1; shift
BIN=target/release/play
# (a calm world, as mp.js's: no horde, no spiders, no cybercabs; and no robot traffic, which rammed the police car)
mkdir -p train/runs/carscale
echo '{"settings":{"horde":0,"horde_start":0,"spiders":0,"cabs":0}}' > train/runs/carscale/calm.json
for MODEL in "$@"; do
  OUT=train/runs/carscale/drive-$MODEL
  rm -rf $OUT $OUT.server.log; mkdir -p $OUT
  systemd-run --user --scope -q -p MemoryMax=16G -p MemorySwapMax=0 \
    env PLAY_WAND=1 PLAY_HORDE=- PLAY_SPIDERS=0 GORYMATTER_SETTINGS=train/runs/carscale/calm.json GORYMATTER_STATE= GORYMATTER_STATS= GORYMATTER_LAPS= PLAY_PRY_DEMO=1 PLAY_PRY_STAY=1 PLAY_NO_POLICE=1 \
    PLAY_PRY_ROLL=0,0,0 PLAY_PRY_MODEL=$MODEL PLAY_PRY_OFFSET=-3.6,0 PLAY_START=${START:-41.6,132} \
    nice -n 19 taskset -c 0-7 $BIN --bind 127.0.0.1:$PORT > $OUT.server.log 2>&1 &
  pid=$!
  until grep -qs "listening" $OUT.server.log; do sleep 1; kill -0 $pid 2>/dev/null || { echo "server died"; exit 1; }; done
  node train/runs/carscale/drive.js $PORT $OUT ${FRAMES:-36}
  kill $pid; wait $pid 2>/dev/null
  grep -E "pry demo" $OUT.server.log | head -2
  sh train/runs/carguns/mp4.sh $OUT $OUT.full.mp4
  nice -n 19 ffmpeg -y -loglevel error -i $OUT.full.mp4 -vf scale=640:-2 -c:v libx264 -crf 26 -pix_fmt yuv420p train/runs/carscale/drive-$MODEL.mp4
  rm -f $OUT.full.mp4
done
