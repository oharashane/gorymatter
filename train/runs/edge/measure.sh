#!/bin/bash
# D-116's addition, the morning after: the night's picks (picks.txt, the front get-up's then the
# back's) in the city zombie's brain, in the game, against the get-ups that ship. Play's
# `getup_at_a_face` (a zombie standing 0.5 m before a step's face, facing it or its back to it,
# shoved over sixteen ways, 30 s: fell, up, seconds to stand; and the same shoves on the open
# floor) at steps of 0.3, 0.4 and 0.5 m, each with the shipped get-ups and with the picks
# (GETUP_FRONT, GETUP_BACK); and D-89's climb_measured with nobody stepping up, zombies walking
# into steps of those heights (lying 15 s or more at a time is the edge's trouble). By day, within
# the machine's rules: nice 19, three threads, cores 0-7. Writes measure-<stamp>.txt here.
#
#   /home/shane/Desktop/gorymatter-climb3/train/runs/edge/measure.sh [FRONT.gmpl BACK.gmpl]

set -u
ROOT=/home/shane/Desktop/gorymatter-climb3
OUT=$ROOT/train/runs/edge
cd "$ROOT" || exit 1
front=${1:-$(sed -n 1p "$OUT/picks.txt" 2>/dev/null)}
back=${2:-$(sed -n 2p "$OUT/picks.txt" 2>/dev/null)}
[ -n "$front" ] && [ -n "$back" ] || { echo "no picks: give FRONT.gmpl BACK.gmpl" >&2; exit 1; }
# (paths under the repo, as the test reads them)
front=${front#$ROOT/}
back=${back#$ROOT/}
stamp=$(date +%Y%m%d-%H%M)
txt=$OUT/measure-$stamp.txt
T=$(CARGO_BUILD_JOBS=3 nice -n 19 taskset -c 0-7 cargo test -p play --release --no-run 2>&1 \
  | grep -o "target/release/deps/play-[0-9a-f]*" | tail -1)
[ -n "$T" ] || { echo "play's tests do not build" >&2; exit 1; }
echo "D-116 edge get-ups in the game, $(date '+%F %H:%M'): front $front, back $back" > "$txt"
for h in 0.3 0.4 0.5; do
  for facing in 0 1; do
    for who in ships picks; do
      gets=()
      [ "$who" = picks ] && gets=(GETUP_FRONT="$front" GETUP_BACK="$back")
      echo "== a ${h} m step, $([ $facing = 1 ] && echo its back to it || echo facing it), $who" >> "$txt"
      env "${gets[@]}" STEP_FACE_H=$h STEP_FACE_BACK=$facing STEP_WAYS=16 MIX_THREADS=3 nice -n 19 \
        taskset -c 0-7 "$T" --ignored --nocapture --test-threads=1 tests::stepup::getup_at_a_face \
        2>&1 | grep '^GETUP' >> "$txt"
    done
  done
done
# and walking into a step with nobody stepping up, as the zombies fell across edges in D-116's
# traces: D-89's climb_measured at steps of 0.3, 0.4 and 0.5 m, both town walks, three places
# across, 40 s (falls, died stuck, and how many lay 15 s or more at a time)
for who in ships picks; do
  gets=()
  [ "$who" = picks ] && gets=(GETUP_FRONT="$front" GETUP_BACK="$back")
  echo "== walking into a step, nobody stepping up, $who" >> "$txt"
  env "${gets[@]}" CLIMBERS=0 CLIMB=step:0.3,step:0.4,step:0.5 MIX_THREADS=3 nice -n 19 \
    taskset -c 0-7 "$T" --ignored --nocapture --test-threads=1 tests::smart::climb_measured \
    2>&1 | grep '^CLIMB:' >> "$txt"
done
cat "$txt"
