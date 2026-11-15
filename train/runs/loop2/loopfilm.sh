#!/bin/bash
# D-145's addition: film the loop demo (PLAY_ROADSTER_DEMO=KIND@40,60). loopfilm.sh PORT KIND OUT [SEAT]
# KIND loop|loop0; CAM/FOLLOW/START/END/MODEL as film.js takes them; KMH, BACK and DEMO_MODEL as the
# demo's PLAY_ROADSTER_DEMO_KMH, _BACK and _MODEL.
set -e
cd ~/gorymatter-worktrees/loop2
port=$1; kind=$2; out=train/runs/loop2/$3; seat=$4
export GORYMATTER_STATE=train/runs/loop2/state PLAY_HORDE=- PLAY_SPIDERS=0 PLAY_ROADSTER_DEMO=$kind@40,60 PLAY_ROADSTER_DEMO_KMH=${KMH:-70}
[ -n "$BACK" ] && export PLAY_ROADSTER_DEMO_BACK=$BACK
[ -n "$DEMO_MODEL" ] && export PLAY_ROADSTER_DEMO_MODEL=$DEMO_MODEL
[ -n "$seat" ] && export PLAY_ROADSTER_DEMO_SEAT=1
nice -n 19 taskset -c 0-7 target/release/play --bind 127.0.0.1:$port > $out.server.log 2>&1 &
spid=$!
echo "server $spid"
for i in $(seq 1 180); do curl -s -o /dev/null http://127.0.0.1:$port/ && break; timeout 2 tail -f /dev/null || true; done
AT=40 AGAIN=60 START=${START:-0.5} END=${END:-22} SUN=1 node train/runs/loop2/film.js $port $out || true
kill $spid
