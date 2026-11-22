#!/bin/bash
# D-199's addition, the halves' fifth run: the fourth run's crawl (which learned a drawn way in the
# lab, 1.29 m in 10 s on the eleven halves, but not in the game) taught the halves a real stroke
# leaves, one change at a time. Started by a waiting launcher (gm-halves5-wait) as gm-halves5-train
# once gm-learndrive1-train is done; the owner's standing go for training at any time, cores 8-9.
#
#   train/runs/halves/launch5.sh           the run (6 h on cores 8 and 9), then its summary
#   train/runs/halves/launch5.sh summary   the summary again
#
# One change from the fourth run: the bodies are the forty-six of `bodies.py three` (each of the
# eleven halves whole-armed and without its left forearm, its right, or both, as a stroke at the
# waist takes a hanging forearm, and two chests cut twice). Everything else is the fourth run's:
# resumed from its pick (train/unfold.py put run4/it081000's actor into its round's checkpoint,
# keeping its exploration), the way drawn any way round (`LAB_CRAWL_AIM=1`), face down, 0.2 m/s,
# half its starts on the back, calm 0.1, waist 0.2; one stage, `HALVES_MIN` minutes (360),
# 8 environments, a snapshot every 300 iterations, nice 19, taskset `HALVES_CPUS` (8,9).
# The summary (about 6 min): every snapshot and the end in the lab on the forty-six with the way
# drawn, the pick the most metres along its way; the pick toward +Z, on the legless body, and its
# turn check; the fourth run's pick measured the same way beside it, and on the eleven whole-armed
# halves both. summary5.txt (its first line the summary), checks5.tsv, pick5.txt. Logs: launch5.log,
# run5.log. Safe from a timer: absolute paths, its environment set here, one at a time (flock).

set -u
ROOT=/home/shane/gorymatter-worktrees/halvescrawl
OUT=${HALVES_OUT:-$ROOT/train/runs/halves}
BODIESPY=$ROOT/train/runs/halves/bodies.py
PY=/home/shane/Desktop/gorymatter/train/.venv/bin/python
LAB=$ROOT/target/release/lab
TURN=$ROOT/target/release/examples/turn_check
RUN4=$ROOT/train/runs/halves/run4/it081000.gmpl
RUN4CK=$ROOT/train/runs/halves/run4/checkpoint.pt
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
exec 9> "$OUT/launch5.lock"
flock -n 9 || { echo "halves5: already running"; exit 1; }
CPUS=${HALVES_CPUS:-8,9}
MIN=${HALVES_MIN:-360}
ALL=$(python3 "$BODIESPY" three)
ELEVEN=$(python3 "$BODIESPY")
log() { echo "$(date '+%F %T') $*" >> "$OUT/launch5.log"; }
dist() { sed -n 's/.*: \([0-9.-]*\) m toward \(+Z\|its way\) in 10 s on average.*/\1/p'; }
turned() { sed -n 's/.*face down within 3 s in \([0-9]*\) of 20 (mean \([0-9.NaN]*\) s), face down at the end in \([0-9]*\) of 20.*/\1 of 20 within 3 s (mean \2 s), face down at the end in \3/p'; }

summary() {
  local f pick
  local AIM=(LAB_BODIES="$ALL" LAB_CRAWL_FACE=down LAB_CRAWL_AIM=1)
  local AIM11=(LAB_BODIES="$ELEVEN" LAB_CRAWL_FACE=down LAB_CRAWL_AIM=1)
  local PLUSZ=(LAB_BODIES="$ALL" LAB_CRAWL_FACE=down)
  local BACK=(LAB_BODIES="$ALL" LAB_CRAWL_SUPINE=1)
  m() { env "${@:2}" taskset -c "$CPUS" nice -n 19 "$LAB" policy "$1" crawl 2>&1 | dist; }
  t() { env "${@:2}" taskset -c "$CPUS" nice -n 19 "$TURN" "$1" 3 20 2>&1 | turned; }
  : > "$OUT/checks5.tsv"
  for f in $(ls "$OUT"/run5/it*.gmpl 2>/dev/null | sort) "$OUT/run5/latest.gmpl"; do
    [ -f "$f" ] || continue
    printf '%s\t%s\n' "$f" "$(m "$f" "${AIM[@]}")" >> "$OUT/checks5.tsv"
  done
  pick=$(sort -t$'\t' -k2 -gr "$OUT/checks5.tsv" | head -1)
  local p=${pick%%	*} d=${pick##*	}
  {
    echo "halves5: the pick $p crawls ${d:-?} m along its way (drawn any way round) in 10 s on the forty-six halves (run 4's pick: $(m "$RUN4" "${AIM[@]}")); on the eleven whole-armed $(m "$p" "${AIM11[@]}") (run 4's: $(m "$RUN4" "${AIM11[@]}")); toward +Z $(m "$p" "${PLUSZ[@]}") (run 4's: $(m "$RUN4" "${PLUSZ[@]}")); on the legless body $(m "$p" LAB_CRAWL_FACE=down) m (the legless crawl: $(m "$SHIPS" LAB_CRAWL_FACE=down)); turned face down from the back $(t "$p" "${BACK[@]}") (run 4's: $(t "$RUN4" "${BACK[@]}"))"
    cat "$OUT/checks5.tsv"
  } > "$OUT/summary5.txt"
  echo "$p" > "$OUT/pick5.txt"
  log "$(head -1 "$OUT/summary5.txt")"
}

if [ "${1:-}" = summary ]; then summary; exit 0; fi

log "halves5: building"
nice -n 19 cargo build --release -p lab --bin lab --bin env --example turn_check >> "$OUT/launch5.log" 2>&1 || { log "build failed"; exit 1; }
"$PY" "$ROOT/train/unfold.py" "$RUN4" "$RUN4CK" "$OUT/from5.pt" >> "$OUT/launch5.log" 2>&1 || { log "unfold failed"; exit 1; }
log "halves5: training $MIN min on cores $CPUS from run 4's pick on the forty-six halves"
env LAB_BODIES="$ALL" LAB_CRAWL_FACE=down LAB_CRAWL_SPEED=0.2 LAB_CRAWL_SUPINE=0.5 LAB_CRAWL_CALM=0.1 \
  LAB_CRAWL_WAIST=0.2 LAB_CRAWL_AIM=1 taskset -c "$CPUS" nice -n 19 "$PY" "$ROOT/train/ppo.py" \
  --task crawl --mode targets --envs 8 --minutes "$MIN" --snapshot-every 300 \
  --body bodies/halves/top-abdomen-up0-slant0-side.gmbd --resume "$OUT/from5.pt" --run "$OUT/run5" \
  > "$OUT/run5.log" 2>&1
[ -f "$OUT/run5/checkpoint.pt" ] || { log "halves5: no checkpoint"; exit 1; }
log "halves5: trained"
summary
