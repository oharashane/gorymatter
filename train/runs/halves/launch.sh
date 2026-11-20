#!/bin/bash
# D-199's addition, option (b): a crawl for the top half of a zombie cut in two by the sword.
# PREPARED, NOT LAUNCHED: main says when cores 8-9 are free (the slopes training comes first).
#
#   train/runs/halves/launch.sh           the run (8 h on cores 8 and 9), then its summary
#   train/runs/halves/launch.sh summary   the summary again
#
# Why: the game's legless crawl was trained on one body, the city zombie with its legs off and its
# hips on (crawl7, 2026-10-30). Cut through the trunk, a top half has no hips, a different length,
# weight and balance at every cut and slant, and lands on its back as often as not. The game now
# reads a top half by the lowest part of its trunk it kept (`State::read`), the same here, so a
# skill trained on halves steers by that. Measured before training, the legless crawl on the
# eleven halves here: 0.11 m toward +Z in 10 s on average (0.64 m on its own body), so the game
# has them writhe and bleed out meanwhile (option (c)).
#
# The run: the crawl task (targets mode), every episode on one of `bodies/halves/top-*.gmbd`
# (`LAB_BODIES`, drawn by the episode's seed: cut through the pelvis, the abdomen and the chest,
# square and at 30 and 50 degrees, `bodies.py`), resumed from the legless crawl that ships
# (train/unfold.py put its actor into crawl7's checkpoint), with crawl7's knobs: face down
# (`LAB_CRAWL_FACE=down`), calm 0.1, 0.2 m/s, the waist 0.2, half its starts on its back
# (`LAB_CRAWL_SUPINE=0.5`). 8 environments, a snapshot every 400 iterations, nice 19, taskset
# on `HALVES_CPUS` (8,9), the trainer on the CPU, `HALVES_MIN` minutes (480).
# The summary: each snapshot of the last 20 and the end in the lab (`lab policy FILE crawl`, 20
# episodes) on the halves, and the pick (the most metres toward +Z on the halves) on the legless
# body too; `summary.txt` (its first line is the summary) and `pick.txt`. Putting the pick in the
# game (`policies/city-zombie-top-half/crawl.gmpl`, the brain's crawl for a top half, the writhe
# taken away) is a change of its own, measured in the game first.
#
# Safe from a timer: absolute paths, its environment set here, one at a time (flock).

set -u
ROOT=/home/shane/gorymatter-worktrees/swordcut
OUT=$ROOT/train/runs/halves
PY=/home/shane/Desktop/gorymatter/train/.venv/bin/python
LAB=$ROOT/target/release/lab
CRAWL7=/home/shane/Desktop/gorymatter/train/runs/crawl7-no-legs
export HOME=/home/shane
export PATH=/home/shane/.cargo/bin:/usr/local/bin:/usr/bin:/bin
export GORYMATTER_ROOT=$ROOT
export OMP_NUM_THREADS=1 MKL_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 CUDA_VISIBLE_DEVICES=
export CARGO_BUILD_JOBS=3
unset LAB_BODY LAB_KERBS LAB_TOPPLE LAB_FROM LAB_RSI LAB_EDGE LAB_CRAWL_PRONE LAB_CRAWL_TURN LAB_CRAWL_LOW LAB_CRAWL_HEAD
cd "$ROOT" || exit 1
exec 9> "$OUT/launch.lock"
flock -n 9 || { echo "halves: already running"; exit 1; }
CPUS=${HALVES_CPUS:-8,9}
MIN=${HALVES_MIN:-480}
BODIES=$(python3 "$OUT/bodies.py")
KNOBS=(LAB_BODIES="$BODIES" LAB_CRAWL_FACE=down LAB_CRAWL_CALM=0.1 LAB_CRAWL_SPEED=0.2 LAB_CRAWL_WAIST=0.2 LAB_CRAWL_SUPINE=0.5)
log() { echo "$(date '+%F %T') $*" >> "$OUT/launch.log"; }

summary() {
  local f out
  : > "$OUT/checks.tsv"
  for f in $(ls "$OUT"/run/it*.gmpl 2>/dev/null | sort | tail -20) "$OUT/run/latest.gmpl"; do
    [ -f "$f" ] || continue
    out=$(env "${KNOBS[@]}" taskset -c "$CPUS" nice -n 19 "$LAB" policy "$f" crawl 2>&1)
    printf '%s\t%s\n' "$f" "$(sed -n 's/.*: \([0-9.-]*\) m toward +Z in 10 s on average.*/\1/p' <<< "$out")" >> "$OUT/checks.tsv"
  done
  local pick
  pick=$(sort -t$'\t' -k2 -gr "$OUT/checks.tsv" | head -1)
  local legless
  legless=$(env LAB_CRAWL_FACE=down taskset -c "$CPUS" nice -n 19 "$LAB" policy "${pick%%	*}" crawl 2>&1 | sed -n 's/.*: \([0-9.-]*\) m toward +Z in 10 s on average.*/\1/p')
  echo "halves: the pick ${pick%%	*} crawls ${pick##*	} m toward +Z in 10 s on the halves (the legless crawl that ships: 0.11), ${legless:-?} m on the legless body (it: 0.64)" > "$OUT/summary.txt"
  cat "$OUT/checks.tsv" >> "$OUT/summary.txt"
  echo "${pick%%	*}" > "$OUT/pick.txt"
  log "$(head -1 "$OUT/summary.txt")"
}

if [ "${1:-}" = summary ]; then summary; exit 0; fi

log "halves: building"
nice -n 19 cargo build --release -p lab --bin lab --bin env >> "$OUT/launch.log" 2>&1 || { log "build failed"; exit 1; }
"$PY" "$ROOT/train/unfold.py" "$ROOT/policies/city-zombie-no-legs/crawl.gmpl" "$CRAWL7/checkpoint.pt" "$OUT/from.pt" >> "$OUT/launch.log" 2>&1 || { log "unfold failed"; exit 1; }
log "halves: training $MIN min on cores $CPUS"
env "${KNOBS[@]}" taskset -c "$CPUS" nice -n 19 "$PY" "$ROOT/train/ppo.py" --task crawl --mode targets \
  --envs 8 --minutes "$MIN" --snapshot-every 400 --body bodies/halves/top-abdomen-up0-slant0-side.gmbd \
  --resume "$OUT/from.pt" --run "$OUT/run" > "$OUT/run.log" 2>&1
log "halves: trained"
summary
