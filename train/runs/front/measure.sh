#!/bin/bash
# The morning after the front get-up's night (launch.sh): its pick (picks.txt's third line, the
# better of the two runs' picks, or FRONT.gmpl) in the city zombie's brain as `getup_front`,
# against the one that ships (getup-140_02), in the lab and in the game. By day, within the
# machine's rules: nice 19, three threads, cores 0-7. Writes measure-<stamp>.txt here.
#
#   /home/shane/gorymatter-worktrees/getup2/train/runs/front/measure.sh [FRONT.gmpl]
#
# - The lab, 20 episodes each: laid face down in its capture's first frame; from a real fall
#   onto the front (LAB_TOPPLE, LAB_TOPPLE_FRONT); the walk on its feet the full 10 s after it
#   raised a body toppled onto its front (LAB_FROM_FLOOR); from across an edge toward it.
# - The game, play's `getup_at_a_face` (D-116): a zombie 0.5 m before a step's face, facing it,
#   shoved over sixteen ways, 30 s, at steps of 0.3, 0.4 and 0.5 m: fell, up, seconds to stand,
#   and the same shoves on the open floor (shoved from behind, it falls on its front).
# - The stuck-walking check (D-123's): D-89's `climb_measured`, zombies walking into steps of
#   0.3, 0.4 and 0.5 m with nobody stepping up (CLIMBERS=0), both town walks, three places across,
#   40 s: falls, died stuck, lay 15 s or more at a time. The held edge pick died stuck in 6 runs
#   there (1 as they shipped): rising at the face and walking straight back into it, within 3 m.
#   Again with the game's own setting (every zombie steps up, CLIMBERS=2).

set -u
ROOT=/home/shane/gorymatter-worktrees/getup2
OUT=$ROOT/train/runs/front
P=policies/city-zombie
cd "$ROOT" || exit 1
export GORYMATTER_ROOT=$ROOT
front=${1:-$(sed -n 3p "$OUT/picks.txt" 2>/dev/null)}
[ -n "$front" ] || { echo "no pick: give FRONT.gmpl" >&2; exit 1; }
front=${front#$ROOT/}
stamp=$(date +%Y%m%d-%H%M)
txt=$OUT/measure-$stamp.txt
L=$ROOT/target/release/lab
T=$(CARGO_BUILD_JOBS=3 nice -n 19 taskset -c 0-7 cargo test -p play --release --no-run 2>&1 \
  | grep -o "target/release/deps/play-[0-9a-f]*" | tail -1)
[ -n "$T" ] || { echo "play's tests do not build" >&2; exit 1; }
echo "Front get-up in the lab and the game, $(date '+%F %H:%M'): the pick $front against $P/getup-140_02.gmpl" > "$txt"
for who in ships pick; do
  f=$P/getup-140_02.gmpl
  [ "$who" = pick ] && f=$front
  echo "== the lab, $who ($f)" >> "$txt"
  for knobs in "" "LAB_TOPPLE=1 LAB_TOPPLE_FRONT=1" "LAB_EDGE=1 LAB_EDGE_HEIGHTS=0.3,0.5"; do
    echo -n "${knobs:-laid face down}: " >> "$txt"
    env $knobs nice -n 19 taskset -c 0-7 "$L" policy "$f" getup 2>&1 | grep '^getup, 20' >> "$txt"
  done
  echo -n "the walk after it: " >> "$txt"
  env LAB_FROM_FLOOR="$P/getup-140_08-edge.gmpl,$f" LAB_FROM_FLOOR_SHARE=1 LAB_TOPPLE_FRONT=1 \
    nice -n 19 taskset -c 0-7 "$L" policy "$P/walk-16_15-kerb.gmpl" walk 2>&1 | grep '^walk, 20' >> "$txt"
done
for h in 0.3 0.4 0.5; do
  for who in ships pick; do
    gets=()
    [ "$who" = pick ] && gets=(GETUP_FRONT="$front")
    echo "== a ${h} m step, facing it, $who" >> "$txt"
    env "${gets[@]}" STEP_FACE_H=$h STEP_FACE_BACK=0 STEP_WAYS=16 MIX_THREADS=3 nice -n 19 \
      taskset -c 0-7 "$T" --ignored --nocapture --test-threads=1 tests::stepup::getup_at_a_face \
      2>&1 | grep '^GETUP' >> "$txt"
  done
done
for climbers in 0 2; do
  for who in ships pick; do
    gets=()
    [ "$who" = pick ] && gets=(GETUP_FRONT="$front")
    echo "== walking into a step, climbers $climbers, $who" >> "$txt"
    env "${gets[@]}" CLIMBERS=$climbers CLIMB=step:0.3,step:0.4,step:0.5 MIX_THREADS=3 nice -n 19 \
      taskset -c 0-7 "$T" --ignored --nocapture --test-threads=1 tests::smart::climb_measured \
      2>&1 | grep '^CLIMB:' >> "$txt"
  done
done
cat "$txt"
