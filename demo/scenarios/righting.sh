#!/bin/bash
# Righting tipped trucks through the page (D-62): for each case, a play server of this
# checkout on 127.0.0.1:${RIGHT_PORT:-8132} with the truck tipped (PLAY_TIPPED) and you
# started 9 m off its side (PLAY_START), then righting.js; one JSON line a case.
#
#     demo/scenarios/righting.sh OUT model:roll:side:aim:rate[:reel[:button]] ...
#         side: -1 starts you on its -x side, +1 on its +x side
set -e
cd "$(dirname "$0")/../.."
OUT=$1; shift
PORT=${RIGHT_PORT:-8132}
mkdir -p "$OUT"
for c in "$@"; do
  IFS=: read -r model roll side aim rate reel button <<< "$c"
  x=$(python3 -c "print(-15 + 9 * $side)")
  log="$OUT/server-$model-$roll-$side-$aim-$rate-${button:-rigid}.log"
  nice -n 19 env PLAY_TIPPED="$model:$roll" PLAY_START="$x,24" PLAY_SPIDERS=0 PLAY_HORDE="-,-,-,-,-,-,-,-,-,-,-,-" setsid ./target/release/play --bind 127.0.0.1:$PORT > "$log" 2>&1 < /dev/null &
  srv=$!
  for _ in $(seq 1 600); do grep -q "listening on" "$log" 2>/dev/null && break; timeout 0.1 tail -f /dev/null || true; done
  nice -n 19 node demo/scenarios/righting.js "$PORT" "$OUT" "$model" "$aim" "$rate" "${reel:-0}" "${button:-rigid}" || true
  kill $srv 2>/dev/null || true
  wait $srv 2>/dev/null || true
done
