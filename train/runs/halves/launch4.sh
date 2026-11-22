#!/bin/bash
# D-199's addition, the halves' fourth run: the second run's crawl taught to crawl toward a way
# drawn any way round, one change at a time. Started by a waiting launcher (gm-halves4-wait) as
# gm-halves4-train once no other training runs; the owner's standing go for zombie training at
# any time, on cores 8 and 9.
#
#   train/runs/halves/launch4.sh           the run (6 h on cores 8 and 9), then its summary
#   train/runs/halves/launch4.sh summary   the summary again
#
# The second run's pick (run2-crawl-b/it054000, the top-half crawl behind `slice::TOP_HALF_CRAWLS`,
# off) crawls 1.17 m in 10 s in the lab but in the game does not turn toward a player behind its
# head. The third night changed three things at once (forearm-less and twice-cut bodies, the way
# drawn, turning paid, from nothing) and came out worse (0.18 m along a drawn way on its halves,
# the second run's 0.45). So here only one thing changes: the crawl's way is drawn any way round
# each episode (`LAB_CRAWL_AIM=1`), its wish that way and its speed paid along it. Everything else
# is the second run's last stage: resumed from its pick (train/unfold.py put it054000's actor into
# its round's checkpoint, keeping its exploration), the eleven halves (`bodies.py`), face down,
# 0.2 m/s, half its starts on the back, calm 0.1, waist 0.2. One stage, `HALVES_MIN` minutes (360),
# 8 environments, a snapshot every 300 iterations (about every 2.5 minutes, so an early peak is
# kept), nice 19, taskset `HALVES_CPUS` (8,9).
# The summary (about 5 min): every snapshot and the end in the lab on the eleven halves with the way
# drawn (`lab policy FILE crawl`, 20 episodes, LAB_CRAWL_AIM=1), the pick the most metres along its
# way; the pick toward +Z too, on the legless body, and its turn check (20 on the back, within 3 s);
# the second run's pick measured the same way beside it. summary4.txt (its first line the
# summary), checks4.tsv, pick4.txt. Logs: launch4.log, run4.log.
# Safe from a timer: absolute paths, its environment set here, one at a time (flock).

set -u
ROOT=/home/shane/gorymatter-worktrees/halvescrawl
OUT=${HALVES_OUT:-$ROOT/train/runs/halves}
BODIESPY=$ROOT/train/runs/halves/bodies.py
PY=/home/shane/Desktop/gorymatter/train/.venv/bin/python
LAB=$ROOT/target/release/lab
TURN=$ROOT/target/release/examples/turn_check
RUN2=$ROOT/policies/city-zombie-top-half/crawl.gmpl
RUN2CK=/home/shane/gorymatter-worktrees/swordcut/train/runs/halves/run2-crawl-b/checkpoint.pt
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
exec 9> "$OUT/launch4.lock"
flock -n 9 || { echo "halves4: already running"; exit 1; }
CPUS=${HALVES_CPUS:-8,9}
MIN=${HALVES_MIN:-360}
ALL=$(python3 "$BODIESPY")
log() { echo "$(date '+%F %T') $*" >> "$OUT/launch4.log"; }
dist() { sed -n 's/.*: \([0-9.-]*\) m toward \(+Z\|its way\) in 10 s on average.*/\1/p'; }
turned() { sed -n 's/.*face down within 3 s in \([0-9]*\) of 20 (mean \([0-9.NaN]*\) s), face down at the end in \([0-9]*\) of 20.*/\1 of 20 within 3 s (mean \2 s), face down at the end in \3/p'; }

summary() {
  local f pick
  local AIM=(LAB_BODIES="$ALL" LAB_CRAWL_FACE=down LAB_CRAWL_AIM=1)
  local PLUSZ=(LAB_BODIES="$ALL" LAB_CRAWL_FACE=down)
  local BACK=(LAB_BODIES="$ALL" LAB_CRAWL_SUPINE=1)
  m() { env "${@:2}" taskset -c "$CPUS" nice -n 19 "$LAB" policy "$1" crawl 2>&1 | dist; }
  t() { env "${@:2}" taskset -c "$CPUS" nice -n 19 "$TURN" "$1" 3 20 2>&1 | turned; }
  : > "$OUT/checks4.tsv"
  for f in $(ls "$OUT"/run4/it*.gmpl 2>/dev/null | sort) "$OUT/run4/latest.gmpl"; do
    [ -f "$f" ] || continue
    printf '%s\t%s\n' "$f" "$(m "$f" "${AIM[@]}")" >> "$OUT/checks4.tsv"
  done
  pick=$(sort -t$'\t' -k2 -gr "$OUT/checks4.tsv" | head -1)
  local p=${pick%%	*} d=${pick##*	}
  {
    echo "halves4: the pick $p crawls ${d:-?} m along its way (drawn any way round) in 10 s on the eleven halves (run 2's pick: $(m "$RUN2" "${AIM[@]}")); toward +Z $(m "$p" "${PLUSZ[@]}") (run 2's: $(m "$RUN2" "${PLUSZ[@]}")); on the legless body $(m "$p" LAB_CRAWL_FACE=down) m (the legless crawl: $(m "$SHIPS" LAB_CRAWL_FACE=down)); turned face down from the back $(t "$p" "${BACK[@]}") (run 2's: $(t "$RUN2" "${BACK[@]}"))"
    cat "$OUT/checks4.tsv"
  } > "$OUT/summary4.txt"
  echo "$p" > "$OUT/pick4.txt"
  log "$(head -1 "$OUT/summary4.txt")"
}

if [ "${1:-}" = summary ]; then summary; exit 0; fi

log "halves4: building"
nice -n 19 cargo build --release -p lab --bin lab --bin env --example turn_check >> "$OUT/launch4.log" 2>&1 || { log "build failed"; exit 1; }
"$PY" "$ROOT/train/unfold.py" "$RUN2" "$RUN2CK" "$OUT/from4.pt" >> "$OUT/launch4.log" 2>&1 || { log "unfold failed"; exit 1; }
log "halves4: training $MIN min on cores $CPUS from run 2's pick, the way drawn"
env LAB_BODIES="$ALL" LAB_CRAWL_FACE=down LAB_CRAWL_SPEED=0.2 LAB_CRAWL_SUPINE=0.5 LAB_CRAWL_CALM=0.1 \
  LAB_CRAWL_WAIST=0.2 LAB_CRAWL_AIM=1 taskset -c "$CPUS" nice -n 19 "$PY" "$ROOT/train/ppo.py" \
  --task crawl --mode targets --envs 8 --minutes "$MIN" --snapshot-every 300 \
  --body bodies/halves/top-abdomen-up0-slant0-side.gmbd --resume "$OUT/from4.pt" --run "$OUT/run4" \
  > "$OUT/run4.log" 2>&1
[ -f "$OUT/run4/checkpoint.pt" ] || { log "halves4: no checkpoint"; exit 1; }
log "halves4: trained"
summary
