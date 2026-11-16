#!/bin/bash
# The morning after the climb's run (launch.sh): its pick (picks.txt's third line, the better of the
# two runs' picks, or CLIMB.gmpl) against the hand-written climb alone, in the lab. By day, within
# the machine's rules: nice 19, cores 0-7. Writes measure-<stamp>.txt here.
#
#   /home/shane/gorymatter-worktrees/spiders4-train/train/runs/spiderclimb/measure.sh [CLIMB.gmpl]
#
# - 48 walls from seed 9100 as the run drew them (2 to 6 m, half with a deck).
# - Low, middle and tall walls (2 to 3, 3 to 4.5, 4.5 to 6 m), 24 each from seed 9200, with a deck
#   and without (`LAB_CLIMB_DECK` 1 and 0).
# The game's use of it (the brain climbing onto a wall and a car with it) comes after (D-187's
# addition, item 3); the game's scripted mount is play's `spiders3_floor_to_wall`.

set -u
ROOT=${CLIMB_ROOT:-/home/shane/gorymatter-worktrees/spiders4-train}
OUT=$ROOT/train/runs/spiderclimb
cd "$ROOT" || exit 1
export GORYMATTER_ROOT=$ROOT
pick=${1:-$(sed -n 3p "$OUT/picks.txt" 2>/dev/null)}
[ -n "$pick" ] || { echo "no pick: give CLIMB.gmpl" >&2; exit 1; }
L=$ROOT/target/release/lab
stamp=$(date +%Y%m%d-%H%M)
txt=$OUT/measure-$stamp.txt
echo "The learned climb in the lab, $(date '+%F %H:%M'): $pick" > "$txt"
line() { nice -n 19 taskset -c 0-7 "$L" spider-climb "$1" "$2" "$3" 2>&1 | grep '^spider-climb, '; }
for who in ref "$pick"; do
  echo "== $who: 48 walls as drawn" >> "$txt"
  line "$who" 48 9100 >> "$txt"
  for h in 2,3 3,4.5 4.5,6; do
    for d in 0 1; do
      echo "== $who: walls $h m, deck $d" >> "$txt"
      LAB_CLIMB_HEIGHTS=$h LAB_CLIMB_DECK=$d line "$who" 24 9200 >> "$txt"
    done
  done
done
cat "$txt"
