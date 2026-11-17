#!/bin/bash
# After the slope walking's run (launch.sh): its picks (picks.txt: slope-16_15's, then
# slope-104_02's; or SLOPE_16_15=FILE and SLOPE_104_02=FILE) against the walks that ship, in the
# lab and walking up to you in the town (play's mix_measured, D-87: one zombie at a time in six
# places of three towns, 60 s), on 1 m hills and on the level. By day, within the machine's rules:
# nice 19, three threads, cores 0-7. Writes measure-<stamp>.txt here.
#
#   /home/shane/gorymatter-worktrees/hills2/train/runs/slopes/measure.sh
#
# The picks are copied for the measure to policies/city-zombie/walk-16_15-slope.gmpl and
# walk-104_02-r100-slope.gmpl (not committed until one ships).

set -u
ROOT=/home/shane/gorymatter-worktrees/hills2
OUT=$ROOT/train/runs/slopes
P=policies/city-zombie
cd "$ROOT" || exit 1
export GORYMATTER_ROOT=$ROOT
a=${SLOPE_16_15:-$(sed -n 1p "$OUT/picks.txt" 2>/dev/null)}
b=${SLOPE_104_02:-$(sed -n 2p "$OUT/picks.txt" 2>/dev/null)}
[ -n "$a" ] && [ -n "$b" ] || { echo "no picks: give SLOPE_16_15=FILE SLOPE_104_02=FILE" >&2; exit 1; }
cp "${a#$ROOT/}" "$P/walk-16_15-slope.gmpl" || exit 1
cp "${b#$ROOT/}" "$P/walk-104_02-r100-slope.gmpl" || exit 1
stamp=$(date +%Y%m%d-%H%M)
txt=$OUT/measure-$stamp.txt
L=$ROOT/target/release/lab
T=$(CARGO_BUILD_JOBS=3 nice -n 19 taskset -c 0-7 cargo test -p play --release --no-run 2>&1 \
  | grep -o "target/release/deps/play-[0-9a-f]*" | tail -1)
[ -n "$T" ] || { echo "play's tests do not build" >&2; exit 1; }
echo "Slope walking in the lab and the town, $(date '+%F %H:%M'): $a and $b against the walks that ship" > "$txt"
for f in walk-16_15-kerb walk-16_15-slope walk-104_02-r100-kerb walk-104_02-r100-slope; do
  echo "== the lab, $f" >> "$txt"
  for knobs in "" "LAB_KERBS=1" "LAB_SLOPES=1 LAB_SLOPE_GRADES=0,0.023 LAB_SLOPE_STEEP=0,0" \
    "LAB_SLOPES=1 LAB_SLOPE_GRADES=0.023,0.045 LAB_SLOPE_STEEP=0,0" "LAB_SLOPES=1 LAB_KERBS=1"; do
    echo -n "${knobs:-level}: " >> "$txt"
    env $knobs nice -n 19 taskset -c 0-7 "$L" policy "$P/$f.gmpl" walk 2>&1 \
      | grep -E '^walk, 20|^on a slope' | tr '\n' ' ' >> "$txt"
    echo >> "$txt"
  done
done
MIX="city-zombie:walk-16_15-kerb city-zombie:walk-16_15-slope city-zombie:walk-104_02-r100-kerb city-zombie:walk-104_02-r100-slope"
for high in 1 0; do
  echo "== walking up to you in the town, hills $high m (mix_measured)" >> "$txt"
  env PLAY_HILLS=$high MIX="$MIX" MIX_THREADS=3 LAB_JOBS=single nice -n 19 taskset -c 0-7 "$T" \
    --ignored --nocapture --test-threads=1 tests::mix::mix_measured 2>&1 | grep '^MIX:' >> "$txt"
done
cat "$txt"
