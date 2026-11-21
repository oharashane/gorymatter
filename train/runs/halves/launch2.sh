#!/bin/bash
# D-199's addition, the halves' second run: a crawl for the top half of a zombie cut in two,
# trained in two stages as the legless crawl was (crawl7, 2026-10-30: turn over first, then crawl).
# PREPARED, NOT LAUNCHED: main says when cores 8-9 are free.
#
#   train/runs/halves/launch2.sh           the run (about 7 h 50 min on cores 8 and 9)
#   train/runs/halves/launch2.sh summary   the summary again
#
# The first run (launch.sh, 2026-11-20) resumed the legless crawl with its narrow exploration
# (std 0.14) and its tidiness costs on: in 8 h its return rose from -250 to -90 a run by moving
# less, and it never crawled (0.10 m in 10 s on the halves, the legless crawl 0.11; -0.17 m on the
# legless body). So here exploration starts wide in each stage, and moving pays before tidiness:
#   stage 1, turn (90 min): from nothing (the trainer's own exploration, std 0.61), every start on
#     the back (`LAB_CRAWL_SUPINE=1`), paid only for the chest facing down (`LAB_CRAWL_TURN=1`),
#     calm 0.1 (crawl7's turn: without it, it stayed half turned), all eleven halves.
#   stage 2a, crawl (210 min): from stage 1, its exploration reset wide (std 0.5,
#     `--log-std -0.7`), face down (`LAB_CRAWL_FACE=down`), 0.2 m/s, half its starts on the back,
#     no calm or waist cost and the rate of change at a quarter (`LAB_RATE=0.25`), on the nine
#     halves cut at 30 degrees or less (`bodies.py mild`).
#   stage 2b, crawl (150 min): from 2a, tidiness back (calm 0.1, waist 0.2, rate 1), all eleven.
# Each stage a run directory of its own (run2-turn, run2-crawl-a, run2-crawl-b), 8 environments, a
# snapshot every 400 iterations, nice 19, taskset `HALVES_CPUS` (8,9); minutes `TURN_MIN`,
# `CRAWL_A_MIN`, `CRAWL_B_MIN` (90, 210, 150; the smoke test shortens them).
# The summary (about 10 min): stage 1's end, how often it turns a half on its back face down within
# 3 s (`turn_check`, 20 episodes on the halves, every start on the back); stage 2b's last 20
# snapshots and its end in the lab (`lab policy FILE crawl`, 20 episodes on the eleven halves, face
# down), the pick the most metres toward +Z; the pick again on the legless body, and its turn check;
# the legless crawl that ships measured the same way beside it. summary2.txt (its first line is the
# summary), checks2.tsv, pick2.txt. `HALVES_OUT` puts it all elsewhere (the smoke test). Logs: launch2.log and each stage's run2-*.log.
# Safe from a timer: absolute paths, its environment set here, one at a time (flock).

set -u
ROOT=/home/shane/gorymatter-worktrees/swordcut
OUT=${HALVES_OUT:-$ROOT/train/runs/halves}
BODIESPY=$ROOT/train/runs/halves/bodies.py
PY=/home/shane/Desktop/gorymatter/train/.venv/bin/python
LAB=$ROOT/target/release/lab
TURN=$ROOT/target/release/examples/turn_check
SHIPS=$ROOT/policies/city-zombie-no-legs/crawl.gmpl
export HOME=/home/shane
export PATH=/home/shane/.cargo/bin:/usr/local/bin:/usr/bin:/bin
export GORYMATTER_ROOT=$ROOT
export OMP_NUM_THREADS=1 MKL_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 CUDA_VISIBLE_DEVICES=
export CARGO_BUILD_JOBS=3
unset LAB_BODY LAB_BODIES LAB_KERBS LAB_TOPPLE LAB_FROM LAB_RSI LAB_EDGE LAB_RATE LAB_CRAWL_PRONE \
  LAB_CRAWL_TURN LAB_CRAWL_LOW LAB_CRAWL_HEAD LAB_CRAWL_FACE LAB_CRAWL_CALM LAB_CRAWL_SPEED \
  LAB_CRAWL_WAIST LAB_CRAWL_SUPINE
cd "$ROOT" || exit 1
mkdir -p "$OUT"
exec 9> "$OUT/launch2.lock"
flock -n 9 || { echo "halves2: already running"; exit 1; }
CPUS=${HALVES_CPUS:-8,9}
ALL=$(python3 "$BODIESPY")
MILD=$(python3 "$BODIESPY" mild)
BODY=bodies/halves/top-abdomen-up0-slant0-side.gmbd
log() { echo "$(date '+%F %T') $*" >> "$OUT/launch2.log"; }
dist() { sed -n 's/.*: \([0-9.-]*\) m toward +Z in 10 s on average.*/\1/p'; }
turned() { sed -n 's/.*face down within 3 s in \([0-9]*\) of 20 (mean \([0-9.NaN]*\) s), face down at the end in \([0-9]*\) of 20.*/\1 of 20 within 3 s (mean \2 s), face down at the end in \3/p'; }

# stage NAME MINUTES [resume and other ppo args...] -- KNOB=VALUE...
stage() {
  local name=$1 min=$2; shift 2
  local args=() knobs=()
  while [ $# -gt 0 ] && [ "$1" != -- ]; do args+=("$1"); shift; done
  [ "${1:-}" = -- ] && shift
  knobs=("$@")
  log "halves2: $name, $min min on cores $CPUS: ${knobs[*]%%=*}"
  env "${knobs[@]}" taskset -c "$CPUS" nice -n 19 "$PY" "$ROOT/train/ppo.py" --task crawl --mode targets \
    --envs 8 --minutes "$min" --snapshot-every 400 --body "$BODY" --run "$OUT/run2-$name" "${args[@]}" \
    > "$OUT/run2-$name.log" 2>&1
  [ -f "$OUT/run2-$name/checkpoint.pt" ] || { log "halves2: $name left no checkpoint"; exit 1; }
}

summary() {
  local f out pick
  local MEAS=(LAB_BODIES="$ALL" LAB_CRAWL_FACE=down)
  local BACK=(LAB_BODIES="$ALL" LAB_CRAWL_SUPINE=1)
  local t1 ships_d ships_t ships_legless
  t1=$(env "${BACK[@]}" taskset -c "$CPUS" nice -n 19 "$TURN" "$OUT/run2-turn/latest.gmpl" 3 20 2>&1 | turned)
  ships_d=$(env "${MEAS[@]}" taskset -c "$CPUS" nice -n 19 "$LAB" policy "$SHIPS" crawl 2>&1 | dist)
  ships_t=$(env "${BACK[@]}" taskset -c "$CPUS" nice -n 19 "$TURN" "$SHIPS" 3 20 2>&1 | turned)
  ships_legless=$(env LAB_CRAWL_FACE=down taskset -c "$CPUS" nice -n 19 "$LAB" policy "$SHIPS" crawl 2>&1 | dist)
  : > "$OUT/checks2.tsv"
  for f in $(ls "$OUT"/run2-crawl-b/it*.gmpl 2>/dev/null | sort | tail -20) "$OUT/run2-crawl-b/latest.gmpl"; do
    [ -f "$f" ] || continue
    printf '%s\t%s\n' "$f" "$(env "${MEAS[@]}" taskset -c "$CPUS" nice -n 19 "$LAB" policy "$f" crawl 2>&1 | dist)" >> "$OUT/checks2.tsv"
  done
  pick=$(sort -t$'\t' -k2 -gr "$OUT/checks2.tsv" | head -1)
  local p=${pick%%	*} d=${pick##*	} legless turn
  legless=$(env LAB_CRAWL_FACE=down taskset -c "$CPUS" nice -n 19 "$LAB" policy "$p" crawl 2>&1 | dist)
  turn=$(env "${BACK[@]}" taskset -c "$CPUS" nice -n 19 "$TURN" "$p" 3 20 2>&1 | turned)
  {
    echo "halves2: the pick $p crawls ${d:-?} m toward +Z in 10 s on the eleven halves (the legless crawl that ships: ${ships_d:-?}), ${legless:-?} m on the legless body (it: ${ships_legless:-?}); turned face down from the back on the halves ${turn:-?} (the legless crawl: ${ships_t:-?}); stage 1 alone ${t1:-?}"
    cat "$OUT/checks2.tsv"
  } > "$OUT/summary2.txt"
  echo "$p" > "$OUT/pick2.txt"
  log "$(head -1 "$OUT/summary2.txt")"
}

if [ "${1:-}" = summary ]; then summary; exit 0; fi

log "halves2: building"
nice -n 19 cargo build --release -p lab --bin lab --bin env --example turn_check >> "$OUT/launch2.log" 2>&1 || { log "build failed"; exit 1; }
stage turn "${TURN_MIN:-90}" -- LAB_BODIES="$ALL" LAB_CRAWL_TURN=1 LAB_CRAWL_SUPINE=1 LAB_CRAWL_CALM=0.1
stage crawl-a "${CRAWL_A_MIN:-210}" --resume "$OUT/run2-turn/checkpoint.pt" --log-std -0.7 -- \
  LAB_BODIES="$MILD" LAB_CRAWL_FACE=down LAB_CRAWL_SPEED=0.2 LAB_CRAWL_SUPINE=0.5 LAB_RATE=0.25
stage crawl-b "${CRAWL_B_MIN:-150}" --resume "$OUT/run2-crawl-a/checkpoint.pt" -- \
  LAB_BODIES="$ALL" LAB_CRAWL_FACE=down LAB_CRAWL_SPEED=0.2 LAB_CRAWL_SUPINE=0.5 LAB_CRAWL_CALM=0.1 LAB_CRAWL_WAIST=0.2
log "halves2: trained"
summary
