#!/bin/sh
# D-167: the pictures. An electric's dash in drive and in reverse, and the pit stop's two charging
# posts along the pit wall with a car at each.
#   train/runs/ev/scenes.sh PORT [scene ...]   (scenes: cyber trackcar roadster charger; all by default)
# One server of this worktree's build a scene on PORT, then train/runs/ev/film.js; pictures into
# train/runs/ev/pics/.
set -e
cd "$(dirname "$0")/../../.."
port=$1; shift
scenes=${*:-cyber trackcar roadster charger}
out=train/runs/ev/pics
mkdir -p "$out"
for s in $scenes; do
  case $s in
    charger) envs="PLAY_PIT_CHARGE_DEMO=${CHARGE_MODEL:-cyber+trackcar},0.05,45"; what=charger; pre=$out/charger ;;
    *) envs="PLAY_SEAT=$s,6"; what=dash; pre=$out/dash-$s ;;
  esac
  env $envs PLAY_HORDE=- PLAY_SPIDERS=0 nice -n 19 taskset -c 0-7 target/release/play --bind 127.0.0.1:$port > "$out/$s-server.log" 2>&1 &
  until curl -s -o /dev/null "http://127.0.0.1:$port/"; do sleep 2; done
  timeout 900 node train/runs/ev/film.js "$port" "$pre" "$what" | tee "$out/$s.json" || true
  ps -eo pid,args | awk -v p="127.0.0.1:$port" '$0 ~ "target/release/play --bind " p && !/awk/ {print $1}' | xargs -r kill
  sleep 2
done
