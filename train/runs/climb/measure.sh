#!/bin/bash
# D-98, for the morning: walks measured in the town, as D-89 and D-87 measured them.
#
#   /home/shane/Desktop/gorymatter-climb/train/runs/climb/measure.sh [WALK ...]
#
# A WALK is a .gmpl path under the repo (a snapshot) or a city-zombie walk's name. With none:
# the picks launch.sh left in picks.txt, then the two walks that ship, for the comparison in
# the same run. For each walk, one after another:
#  - D-89's sharp steps (play's climb_measured, on the far floor, the zombie dumb): a step up
#    of 0.25, 0.4 and 0.5 m, 8 m across, that stays up, its near face 6 m ahead of a city
#    zombie walking to you standing 5.5 m past that face; 40 s; ten places across, -2.25 to
#    2.25 m (MEASURE_ASIDES): how many got over (the pelvis 0.8 m in, within 4 m of the
#    middle), took hold of you, fell (falls in all), died stuck;
#  - the open street (play's mix_measured, D-87): the zombie 30 m up the street to you at six
#    places in six towns (MEASURE_SEEDS 1987,7,2026,11,42,99: the 36 approaches D-87's rule
#    is judged on, at most 1.52 falls a minute and down 32% of the time), 60 s each: falls a
#    minute, down, m nearer a minute, took hold.
# Two threads (MIX_THREADS=2, LAB_JOBS=single, taskset on CLIMB_CPUS "8,9"), nice 19.
# Out: measure-STAMP.txt (a row a walk, its first line the summary) and measure-STAMP.log
# (every run's line). MEASURE_QUICK=1 is one place, one town and 10 s, to see that it runs.

set -u
ROOT=/home/shane/Desktop/gorymatter-climb
OUT=$ROOT/train/runs/climb
export HOME=/home/shane
export PATH=/home/shane/.cargo/bin:/usr/local/bin:/usr/bin:/bin
export GORYMATTER_ROOT=$ROOT
export CARGO_BUILD_JOBS=3
unset CLIMB MIX LAB_KERBS LAB_KERB_HEIGHTS LAB_FROM LAB_FROM_FLOOR TRACE
CPUS=${CLIMB_CPUS:-8,9}
ASIDES=${MEASURE_ASIDES:--2.25,-1.75,-1.25,-0.75,-0.25,0.25,0.75,1.25,1.75,2.25}
SEEDS=${MEASURE_SEEDS:-1987,7,2026,11,42,99}
MIXASIDES=0,1.5,-1.5,3,-3,6
CSECS=40
MSECS=60
if [ "${MEASURE_QUICK:-}" = 1 ]; then
  ASIDES=0 SEEDS=1987 MIXASIDES=0 CSECS=10 MSECS=10
fi
cd "$ROOT/crates/play" || exit 1

walks=("$@")
if [ ${#walks[@]} = 0 ]; then
  [ -f "$OUT/picks.txt" ] && mapfile -t walks < "$OUT/picks.txt"
  walks+=(walk-16_15-kerb walk-104_02-r100-kerb)
fi
stamp=$(date '+%Y%m%d-%H%M')
log=$OUT/measure-$stamp.log
txt=$OUT/measure-$stamp.txt
echo "$(date '+%F %T') measuring: ${walks[*]}" > "$log"

T=$(nice -n 19 cargo test -p play --release --no-run 2>&1 | grep -o "target/release/deps/play-[0-9a-f]*" | tail -1)
if [ -z "$T" ]; then
  echo "play's tests did not build: cargo test -p play --release --no-run" | tee -a "$log"
  exit 1
fi

run() { # the test, its knobs in the environment
  LAB_JOBS=single MIX_THREADS=2 taskset -c "$CPUS" nice -n 19 "../../$T" "$1" --ignored \
    --nocapture --test-threads=1 2>&1 | grep -E "^(CLIMB|MIX)|panicked|test result" | tee -a "$log"
}

rows=()
for w in "${walks[@]}"; do
  echo "$(date '+%F %T') $w: the steps" >> "$log"
  c=$(CLIMB=step:0.25,step:0.4,step:0.5 CLIMB_WALKS=$w CLIMB_ASIDES=$ASIDES CLIMB_SECS=$CSECS \
    run climb_measured)
  echo "$(date '+%F %T') $w: the open street" >> "$log"
  m=$(MIX="city-zombie:$w" MIX_SEEDS=$SEEDS MIX_ASIDES=$MIXASIDES MIX_SECS=$MSECS run mix_measured)
  # CLIMB: what | runs | over | round | took hold | s to get over (mean) | falls | died stuck
  steps=$(awk -F' [|] ' '/^CLIMB: step:/ {sub(/^CLIMB: step:/, "", $1);
    printf "%s m: over %s of %s, took hold %s, %s falls, died stuck %s; ", $1, $3, $2, $5, $7, $8}' <<< "$c")
  # MIX: entry | runs | took hold | s | falls | falls a minute | lay a fall | down | m nearer | ...
  flat=$(awk -F' [|] ' '/^MIX: city-zombie/ {
    printf "open street: %s approaches, %s falls a minute, down %s, %s m nearer a minute, took hold %s", $2, $6, $8, $9, $3}' <<< "$m")
  rows+=("$w | ${steps:-steps not measured; }${flat:-open street not measured}")
done

{
  echo "D-98 measured $(date '+%F %H:%M') (D-89's steps at ${ASIDES//,/ } m across, ${CSECS} s; D-87's open street, towns $SEEDS, ${MSECS} s): one row a walk; the two that ship are the comparison"
  printf '%s\n' "${rows[@]}"
} > "$txt"
cat "$txt"
echo "$(date '+%F %T') done: $txt" >> "$log"
