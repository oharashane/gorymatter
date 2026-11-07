#!/bin/bash
# D-108's addition: the step-up's hand-over measured in the game, as D-98 measured its picks.
#
#   /home/shane/Desktop/gorymatter-climb2/train/runs/climb2/town.sh [PART ...]
#
# PART is steps, street, smart or strong (all four when none), each for the town's two walks
# (walk-16_15-kerb, walk-104_02-r100-kerb), with the world's Climbers setting at 2 (every zombie
# steps up, the default) and at 0 (nobody does: the game as master has it, for the comparison in
# the same run):
#  - steps: D-89's sharp steps (play's climb_measured, on the far floor, the zombie dumb): a step up
#    of 0.25, 0.3, 0.4, 0.5 and 0.6 m, 8 m across, that stays up, its near face 6 m ahead of a city
#    zombie walking to you standing 5.5 m up on it; 40 s; ten places across, -2.25 to 2.25 m: how
#    many got over, took hold of you, fell, died stuck, and its step-ups (begun, ended up on the
#    step, ended in a fall); and drops of 0.25, 0.4 and 0.6 m (the zombie walking off a platform to
#    you on the floor), with Climbers at 2 only;
#  - street: D-87's open street (play's mix_measured): the zombie 30 m up the street to you at six
#    places in six towns (1987, 7, 2026, 11, 42, 99: the 36 approaches D-87's rule is judged on, at
#    most 1.52 falls a minute and down 32% of the time), 60 s each: falls a minute, down, m nearer a
#    minute, walking speed, took hold, step-ups;
#  - smart: the steps again with the zombie smart (CLIMB_SMART=1), Climbers at 2;
#  - strong: the steps with the strong zombie (CLIMB_KIND=city-zombie-strong, its own walk).
# Three threads (MIX_THREADS=3, LAB_JOBS=single), taskset on TOWN_CPUS (0-7), nice 19.
# Out: town-STAMP.log (every run's line) and town-STAMP.txt (the summary lines).

set -u
ROOT=/home/shane/Desktop/gorymatter-climb2
OUT=$ROOT/train/runs/climb2
export HOME=/home/shane
export PATH=/home/shane/.cargo/bin:/usr/local/bin:/usr/bin:/bin
export GORYMATTER_ROOT=$ROOT
export CARGO_BUILD_JOBS=3
unset CLIMB MIX CLIMBERS CLIMB_SMART CLIMB_KIND CLIMB_WALKS LAB_KERBS LAB_KERB_HEIGHTS LAB_FROM \
  LAB_FROM_FLOOR TRACE STEPUP_TRACE
CPUS=${TOWN_CPUS:-0-7}
STEPS=${TOWN_STEPS:-step:0.25,step:0.3,step:0.4,step:0.5,step:0.6}
DROPS=${TOWN_DROPS:-drop:0.25,drop:0.4,drop:0.6}
ASIDES=${TOWN_ASIDES:--2.25,-1.75,-1.25,-0.75,-0.25,0.25,0.75,1.25,1.75,2.25}
SEEDS=${TOWN_SEEDS:-1987,7,2026,11,42,99}
MIXASIDES=0,1.5,-1.5,3,-3,6
CSECS=${TOWN_CSECS:-40}
MSECS=${TOWN_MSECS:-60}
WALKS=(walk-16_15-kerb walk-104_02-r100-kerb)
cd "$ROOT/crates/play" || exit 1

parts=("$@")
[ ${#parts[@]} = 0 ] && parts=(steps street smart strong)
stamp=$(date '+%Y%m%d-%H%M')
log=$OUT/town-$stamp.log
txt=$OUT/town-$stamp.txt
echo "$(date '+%F %T') measuring: ${parts[*]}" > "$log"
: > "$txt"

T=$(nice -n 19 taskset -c "$CPUS" cargo test -p play --release --no-run 2>&1 \
  | grep -o "target/release/deps/play-[0-9a-f]*" | tail -1)
if [ -z "$T" ]; then
  echo "play's tests did not build: cargo test -p play --release --no-run" | tee -a "$log"
  exit 1
fi
# (a copy of its own, so a build while it runs changes nothing it measures)
BIN=$OUT/town-bin-$stamp
cp "../../$T" "$BIN" || exit 1

run() { # label test: the test, its knobs in the environment; summary lines to txt
  local label=$1 test=$2
  echo "$(date '+%F %T') $label" >> "$log"
  LAB_JOBS=single MIX_THREADS=3 taskset -c "$CPUS" nice -n 19 "$BIN" "$test" --ignored \
    --nocapture --test-threads=1 2>&1 | grep -E "^(CLIMB|MIX)|panicked|test result" \
    | tee -a "$log" | grep -E "^(CLIMB|MIX):|panicked" | sed "s|^|$label: |" >> "$txt"
}

for part in "${parts[@]}"; do
  for w in "${WALKS[@]}"; do
    case $part in
      steps)
        CLIMBERS=2 CLIMB=$STEPS,$DROPS CLIMB_WALKS=$w CLIMB_ASIDES=$ASIDES CLIMB_SECS=$CSECS \
          run "steps $w climbers 2" climb_measured
        CLIMBERS=0 CLIMB=$STEPS CLIMB_WALKS=$w CLIMB_ASIDES=$ASIDES CLIMB_SECS=$CSECS \
          run "steps $w climbers 0" climb_measured
        ;;
      street)
        for c in 2 0; do
          CLIMBERS=$c MIX="city-zombie:$w" MIX_SEEDS=$SEEDS MIX_ASIDES=$MIXASIDES MIX_SECS=$MSECS \
            run "street $w climbers $c" mix_measured
        done
        ;;
      smart)
        CLIMBERS=2 CLIMB_SMART=1 CLIMB=$STEPS CLIMB_WALKS=$w CLIMB_ASIDES=$ASIDES \
          CLIMB_SECS=$CSECS run "smart $w climbers 2" climb_measured
        ;;
      strong)
        # (the strong zombie has one walk: measured once, under the first walk's turn)
        [ "$w" = "${WALKS[0]}" ] || continue
        for c in 2 0; do
          CLIMBERS=$c CLIMB_KIND=city-zombie-strong CLIMB=$STEPS CLIMB_WALKS=$w \
            CLIMB_ASIDES=$ASIDES CLIMB_SECS=$CSECS run "strong climbers $c" climb_measured
        done
        ;;
    esac
  done
done
rm -f "$BIN"
echo "$(date '+%F %T') done: $txt" >> "$log"
cat "$txt"
