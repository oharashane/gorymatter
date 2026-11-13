#!/bin/sh
# D-162: the reminder of a vehicle's own keys in four vehicles, from the driver's seat, sun and night.
#   train/runs/keys/scenes.sh PORT [scene ...]    (scenes: lowrider police kits cab; all by default)
# One server of this worktree's build a scene on PORT (PLAY_SEAT puts the page at the wheel), then
# train/runs/keys/film.js; pictures into train/runs/keys/pics/.
set -e
cd "$(dirname "$0")/../../.."
port=$1; shift
scenes=${*:-lowrider police kits cab}
out=train/runs/keys/pics
mkdir -p "$out"
for s in $scenes; do
  case $s in
    kits) envs="PLAY_KIT_DEMO=plow+winch+saw@sedan,4 PLAY_SEAT=kits,8" ;;
    *) envs="PLAY_SEAT=$s,6" ;;
  esac
  env $envs PLAY_HORDE=- PLAY_SPIDERS=0 nice -n 19 taskset -c 0-7 target/release/play --bind 127.0.0.1:$port > "$out/$s-server.log" 2>&1 &
  until curl -s -o /dev/null "http://127.0.0.1:$port/"; do sleep 2; done
  timeout 900 node train/runs/keys/film.js "$port" "$out/$s" | tee "$out/$s.json" || true
  ps -eo pid,args | awk -v p="127.0.0.1:$port" '$0 ~ "target/release/play --bind " p && !/awk/ {print $1}' | xargs -r kill
  sleep 2
done
