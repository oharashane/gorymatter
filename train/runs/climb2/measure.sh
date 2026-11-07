#!/bin/bash
# D-108, for the morning: the step-up skills measured in the lab, wider than the summary.
#
#   /home/shane/Desktop/gorymatter-climb2/train/runs/climb2/measure.sh [POLICY ...]
#
# A POLICY is a .gmpl path under the repo. With none: the picks launch.sh left in picks.txt,
# and the two town walks as they ship for the comparison in the same run.
# Each on the climb task (`lab policy FILE climb`, 20 episodes a cell): the step 0.25 to 0.6 m
# high by 0.05, its face 1.3, 1.6 and 1.9 m ahead at the start, 6 m across and 10 m deep;
# a step-up fresh (standing) and handed over from each town walk as the brain would hand
# over (LAB_FROM, the walk bringing the body up to that distance), a walk fresh. Counted: how
# many got both feet up on it upright, and how many of those were still up at 10 s.
# One policy a core (taskset on CLIMB_CPUS "8,9,10,11"), nice 19.
# Out: measure-STAMP.txt (a row a policy and start: climbed and still up, of 60, at each
# height; its first line the summary) and measure-STAMP.tsv (every cell).
# Not the town: the game has no step-up skill until the brain hands over to one (D-108's
# design); D-89's climb_measured in the town is the measure after that.

set -u
ROOT=/home/shane/Desktop/gorymatter-climb2
OUT=$ROOT/train/runs/climb2
LAB=$ROOT/target/release/lab
P=policies/city-zombie
WALKS="$P/walk-16_15-kerb.gmpl $P/walk-104_02-r100-kerb.gmpl"
export HOME=/home/shane
export PATH=/home/shane/.cargo/bin:/usr/local/bin:/usr/bin:/bin
export GORYMATTER_ROOT=$ROOT
export CARGO_BUILD_JOBS=3
CPUS=${CLIMB_CPUS:-8,9,10,11}
IFS=, read -r -a CPU <<< "$CPUS"
HEIGHTS=${MEASURE_HEIGHTS:-0.25 0.3 0.35 0.4 0.45 0.5 0.55 0.6}
FRONTS=${MEASURE_FRONTS:-1.3 1.6 1.9}
cd "$ROOT" || exit 1

pols=("$@")
if [ ${#pols[@]} = 0 ]; then
  [ -f "$OUT/picks.txt" ] && mapfile -t pols < "$OUT/picks.txt"
  pols+=($WALKS)
fi
stamp=$(date '+%Y%m%d-%H%M')
tsv=$OUT/measure-$stamp.tsv
txt=$OUT/measure-$stamp.txt
: > "$tsv"
nice -n 19 taskset -c "$CPUS" cargo build -q --release -p lab --bins || exit 1

one() { # policy cpu: every cell, a line each to its own file
  local f=$1 h fr start from out on up
  for h in $HEIGHTS; do
    for fr in $FRONTS; do
      for start in fresh $WALKS; do
        from=()
        if [ "$start" != fresh ]; then
          [[ " $WALKS " == *" $f "* ]] && continue
          from=(LAB_FROM="$start" LAB_FROM_SHARE=1)
        fi
        out=$(env -i HOME="$HOME" PATH="$PATH" GORYMATTER_ROOT="$ROOT" LAB_STEP_HEIGHTS="$h,$h" \
          LAB_STEP_FRONT="$fr,$fr" "${from[@]}" taskset -c "$2" nice -n 19 "$LAB" policy "$f" \
          climb 2>&1)
        on=$(sed -n 's/^climb, 20 fresh episodes: climbed \([0-9]*\) of 20.*/\1/p' <<< "$out")
        up=$(sed -n 's/^the step .*still up at 10 s in \([0-9]*\) of 20$/\1/p' <<< "$out")
        printf '%s\t%s\t%s\t%s\t%s\t%s\n' "$f" "$(basename "$start" .gmpl)" "$h" "$fr" \
          "${on:--}" "${up:--}" >> "$tsv.$3"
      done
    done
  done
}

i=0
for f in "${pols[@]}"; do
  one "$f" "${CPU[$((i % ${#CPU[@]}))]}" "$i" &
  i=$((i + 1))
  if [ $((i % ${#CPU[@]})) = 0 ]; then wait; fi
done
wait
cat "$tsv".* > "$tsv" && rm -f "$tsv".*

python3 - "$tsv" "$txt" "$(date '+%F %H:%M')" <<'PY'
import sys
tsv, txt, when = sys.argv[1:]
cells = {}
for line in open(tsv):
    f, start, h, fr, on, up = line.rstrip("\n").split("\t")
    c = cells.setdefault((f, start), {}).setdefault(h, [0, 0, 0])
    c[0] += int(on) if on.isdigit() else 0
    c[1] += int(up) if up.isdigit() else 0
    c[2] += 20
rows = []
for (f, start), by in cells.items():
    hs = sorted(by, key=float)
    rows.append(f"{f} | {start} | " + "; ".join(f"{h} m: up on it {by[h][0]}, still up at 10 s {by[h][1]}, of {by[h][2]}" for h in hs))
with open(txt, "w") as fh:
    fh.write(f"D-108 measured {when} in the lab (climb task, three distances to the step, 20 episodes each): "
             "a row a policy and start\n")
    fh.write("\n".join(rows) + "\n")
print(open(txt).read())
PY
