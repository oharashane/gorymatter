#!/bin/bash
# D-199's addition, the halves' third run: a top-half crawl that turns toward its target first and
# copes with what real strokes leave. PREPARED, NOT LAUNCHED by hand: started by a waiting launcher
# once cores 8-9 are free (overnight-train first).
#
#   train/runs/halves/launch3.sh           the run (about 7 h 32 min on cores 8 and 9)
#   train/runs/halves/launch3.sh summary   the summary again
#
# The second run's pick (run2-crawl-b/it054000, shipped behind `slice::TOP_HALF_CRAWLS`, off)
# crawls 1.17 m in 10 s in the lab, but in the game a real stroke leaves halves it never met (a
# hanging forearm cut away, the trunk cut twice) and it crawls the way its head points, never
# turning toward a player behind its head (in the game, after a stroke with the player stepped
# back 3 m: +0.06 to +0.26 m in 10 s). So, the same two-stage recipe with:
#   the bodies: the eleven halves whole-armed and without the left forearm, the right, or both, and
#     two chests cut twice (`bodies.py three`, 46; the first crawl stage the 36 cut at 30 degrees
#     or less, `three mild`);
#   the way: drawn any way round each episode (`LAB_CRAWL_AIM=1`), its wish that way and its speed
#     paid along it, and its trunk's line laid toward it paid 0.3 a tick (`LAB_CRAWL_TOWARD=0.3`):
#     turning toward it first.
#   stage 1, turn (75 min): from nothing (std 0.61), every start on the back, paid only for the
#     chest facing down, calm 0.1, all 46.
#   stage 2a, crawl (225 min): from stage 1, exploration reset (std 0.5), face down, 0.2 m/s, half
#     its starts on the back, the way drawn and turning paid, no calm or waist cost, the rate of
#     change at a quarter, the 36 milder halves.
#   stage 2b, crawl (150 min): tidiness back (calm 0.1, waist 0.2, rate 1), all 46.
# The summary (about 2 min): stage 2b's last 20 snapshots and its end in the lab on the 46 halves
# with the way drawn (`lab policy FILE crawl`, 20 episodes, LAB_CRAWL_AIM=1), the pick the most
# metres along its way; the pick toward +Z too, on the legless body, and its turn check (20 on the
# back, within 3 s); the second run's pick and the legless crawl measured the same way beside it.
# summary3.txt (its first line the summary), checks3.tsv, pick3.txt. Logs: launch3.log, run3-*.log.
# Safe from a timer: absolute paths, its environment set here, one at a time (flock).

set -u
ROOT=/home/shane/gorymatter-worktrees/halvescrawl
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
  LAB_CRAWL_WAIST LAB_CRAWL_SUPINE LAB_CRAWL_AIM LAB_CRAWL_TOWARD
cd "$ROOT" || exit 1
mkdir -p "$OUT"
exec 9> "$OUT/launch3.lock"
flock -n 9 || { echo "halves3: already running"; exit 1; }
CPUS=${HALVES_CPUS:-8,9}
ALL=$(python3 "$BODIESPY" three)
MILD=$(python3 "$BODIESPY" three mild)
RUN2=$ROOT/policies/city-zombie-top-half/crawl.gmpl
BODY=bodies/halves/top-abdomen-up0-slant0-side.gmbd
log() { echo "$(date '+%F %T') $*" >> "$OUT/launch3.log"; }
dist() { sed -n 's/.*: \([0-9.-]*\) m toward \(+Z\|its way\) in 10 s on average.*/\1/p'; }
turned() { sed -n 's/.*face down within 3 s in \([0-9]*\) of 20 (mean \([0-9.NaN]*\) s), face down at the end in \([0-9]*\) of 20.*/\1 of 20 within 3 s (mean \2 s), face down at the end in \3/p'; }

# stage NAME MINUTES [resume and other ppo args...] -- KNOB=VALUE...
stage() {
  local name=$1 min=$2; shift 2
  local args=() knobs=()
  while [ $# -gt 0 ] && [ "$1" != -- ]; do args+=("$1"); shift; done
  [ "${1:-}" = -- ] && shift
  knobs=("$@")
  log "halves3: $name, $min min on cores $CPUS: ${knobs[*]%%=*}"
  env "${knobs[@]}" taskset -c "$CPUS" nice -n 19 "$PY" "$ROOT/train/ppo.py" --task crawl --mode targets \
    --envs 8 --minutes "$min" --snapshot-every 400 --body "$BODY" --run "$OUT/run3-$name" "${args[@]}" \
    > "$OUT/run3-$name.log" 2>&1
  [ -f "$OUT/run3-$name/checkpoint.pt" ] || { log "halves3: $name left no checkpoint"; exit 1; }
}

summary() {
  local f pick
  local AIM=(LAB_BODIES="$ALL" LAB_CRAWL_FACE=down LAB_CRAWL_AIM=1)
  local PLUSZ=(LAB_BODIES="$ALL" LAB_CRAWL_FACE=down)
  local BACK=(LAB_BODIES="$ALL" LAB_CRAWL_SUPINE=1)
  m() { env "${@:2}" taskset -c "$CPUS" nice -n 19 "$LAB" policy "$1" crawl 2>&1 | dist; }
  t() { env "${@:2}" taskset -c "$CPUS" nice -n 19 "$TURN" "$1" 3 20 2>&1 | turned; }
  : > "$OUT/checks3.tsv"
  for f in $(ls "$OUT"/run3-crawl-b/it*.gmpl 2>/dev/null | sort | tail -20) "$OUT/run3-crawl-b/latest.gmpl"; do
    [ -f "$f" ] || continue
    printf '%s\t%s\n' "$f" "$(m "$f" "${AIM[@]}")" >> "$OUT/checks3.tsv"
  done
  pick=$(sort -t$'\t' -k2 -gr "$OUT/checks3.tsv" | head -1)
  local p=${pick%%	*} d=${pick##*	}
  {
    echo "halves3: the pick $p crawls ${d:-?} m along its way (drawn any way round) in 10 s on the 46 halves (run 2's pick: $(m "$RUN2" "${AIM[@]}"), the legless crawl: $(m "$SHIPS" "${AIM[@]}")); toward +Z $(m "$p" "${PLUSZ[@]}") (run 2's: $(m "$RUN2" "${PLUSZ[@]}")); on the legless body $(m "$p" LAB_CRAWL_FACE=down) m (the legless crawl: $(m "$SHIPS" LAB_CRAWL_FACE=down)); turned face down from the back $(t "$p" "${BACK[@]}") (run 2's: $(t "$RUN2" "${BACK[@]}"))"
    cat "$OUT/checks3.tsv"
  } > "$OUT/summary3.txt"
  echo "$p" > "$OUT/pick3.txt"
  log "$(head -1 "$OUT/summary3.txt")"
}

if [ "${1:-}" = summary ]; then summary; exit 0; fi

log "halves3: building"
nice -n 19 cargo build --release -p lab --bin lab --bin env --example turn_check >> "$OUT/launch3.log" 2>&1 || { log "build failed"; exit 1; }
stage turn "${TURN_MIN:-75}" -- LAB_BODIES="$ALL" LAB_CRAWL_TURN=1 LAB_CRAWL_SUPINE=1 LAB_CRAWL_CALM=0.1
stage crawl-a "${CRAWL_A_MIN:-225}" --resume "$OUT/run3-turn/checkpoint.pt" --log-std -0.7 -- \
  LAB_BODIES="$MILD" LAB_CRAWL_FACE=down LAB_CRAWL_SPEED=0.2 LAB_CRAWL_SUPINE=0.5 LAB_RATE=0.25 LAB_CRAWL_AIM=1 LAB_CRAWL_TOWARD=0.3
stage crawl-b "${CRAWL_B_MIN:-150}" --resume "$OUT/run3-crawl-a/checkpoint.pt" -- \
  LAB_BODIES="$ALL" LAB_CRAWL_FACE=down LAB_CRAWL_SPEED=0.2 LAB_CRAWL_SUPINE=0.5 LAB_CRAWL_CALM=0.1 LAB_CRAWL_WAIST=0.2 LAB_CRAWL_AIM=1 LAB_CRAWL_TOWARD=0.3
log "halves3: trained"
summary
