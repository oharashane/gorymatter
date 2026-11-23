#!/bin/bash
# D-201's phase 2, the first night: the driving gym (`play --drive-env`, crates/play/src/gym.rs)
# trained by train/ppo.py --task drive on cores 8 and 9, the sedan and the cab on the lab's random
# road pieces (lanes, turns, going round, stopping, kerb stops, turning round, slides).
#
#   train/runs/learndrive/launch.sh wait      wait for LD_WAIT_FOR's unit to end (halves night
#                                             four's for night one), then start the run as the unit
#                                             LD_UNIT (gm-learndrive1-train); LD_OUT its directory
#   train/runs/learndrive/launch.sh run       the run (LD_MIN minutes, 390 unless set), then its
#                                             summary
#   train/runs/learndrive/launch.sh summary   the summary again
#
# The run: LD_ENVS environments (16), repeat 6 (10 decisions a second), 256 decisions an
# environment an iteration, a snapshot every 100 iterations, from nothing (or LD_RESUME's
# checkpoint), LD_MODE (residual) at LD_LOGSTD (-1.0), nice 19, taskset LD_CPUS (8,9), the trainer
# on the CPU as every night is. The summary also measures the few lines alone (`pursuit`).
# The summary: the last 8 snapshots, the end and the best on the baseline's 35 pieces (seeds 1 to 5 of each kind,
# never trained on: the gym deals seeds from 1000 on) in the sedan, ranked by pieces finished, then
# the pick in the cab too; summary.txt (its first line the summary), checks.tsv, pick.txt.
# Logs: launch.log, run/log.csv, run/env.log.
# Safe from a timer: absolute paths, its environment set here, one at a time (flock).

set -u
ROOT=/home/shane/gorymatter-worktrees/learndrive
OUT=${LD_OUT:-$ROOT/train/runs/learndrive2}
PY=/home/shane/Desktop/gorymatter/train/.venv/bin/python
export HOME=/home/shane
export PATH=/home/shane/.cargo/bin:/usr/local/bin:/usr/bin:/bin
export OMP_NUM_THREADS=1 MKL_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 CUDA_VISIBLE_DEVICES=
export CARGO_BUILD_JOBS=3
unset GYM_KINDS LEARNDRIVE_PIECES LEARNDRIVE_KINDS
cd "$ROOT" || exit 1
mkdir -p "$OUT"
CPUS=${LD_CPUS:-8,9}
# (the run's name and unit, and the unit it waits for: night one waited for halves night four)
NAME=${LD_NAME:-learndrive1}
UNIT=${LD_UNIT:-gm-learndrive1-train}
WAIT_FOR=${LD_WAIT_FOR:-gm-halves4-train}
MIN=${LD_MIN:-390}
ENVS=${LD_ENVS:-16}
# (residual: the policy's wheel and pedal added to a few lines steering by its observation alone,
# `gym::base_action`, which already finish bends, turns, stops and slides; its exploration narrow,
# std 0.37, so the night starts from that driver, not from noise)
MODE=${LD_MODE:-residual}
LOGSTD=${LD_LOGSTD:--1.0}
log() { echo "$(date '+%F %T') $*" >> "$OUT/launch.log"; }

# pieces finished by policy $1 in model $2 (the measure's own count)
measure() {
  local f=$1 model=$2 dir
  dir=$(mktemp -d "$OUT/measure.XXXX")
  LEARNDRIVE_POLICY=$f LEARNDRIVE_OUT=$dir taskset -c "$CPUS" nice -n 19 \
    cargo test -q -p play --release learndrive_learned_$model -- --ignored --nocapture > "$dir/out.txt" 2>&1
  python3 train/runs/learndrive/summary.py "$dir" learned > "$dir/summary.txt" 2>&1
  local ok
  ok=$(grep -c "^LEARNED $model .*: \(done\|stopped\|parked\|turned\) " "$dir/out.txt")
  echo "$ok $dir"
}

summary() {
  : > "$OUT/checks.tsv"
  local f r
  for f in $(ls "$OUT"/run/it*.gmpl 2>/dev/null | sort | tail -8) "$OUT/run/latest.gmpl" "$OUT/run/best.gmpl"; do
    [ -f "$f" ] || continue
    r=$(measure "$f" sedan)
    printf '%s\t%s\t%s\n' "$f" "${r%% *}" "${r#* }" >> "$OUT/checks.tsv"
  done
  local pick
  pick=$(sort -t$'\t' -k2 -gr "$OUT/checks.tsv" | head -1)
  local p=${pick%%	*} rest=${pick#*	}
  local n=${rest%%	*}
  local cab base
  cab=$(measure "$p" cab)
  base=$(measure pursuit sedan)
  {
    echo "$NAME: the pick $p finished $n of 35 baseline pieces in the sedan (the road driver: 24 of 35; the few lines alone: ${base%% *}), ${cab%% *} of 35 in the cab; tables in ${rest#*	}/summary.txt and ${cab#* }/summary.txt"
    cat "$OUT/checks.tsv"
  } > "$OUT/summary.txt"
  echo "$p" > "$OUT/pick.txt"
  log "$(head -1 "$OUT/summary.txt")"
}

case "${1:-run}" in
  wait)
    log "waiting for $WAIT_FOR to end"
    while systemctl --user is-active --quiet "$WAIT_FOR"; do sleep 60; done
    log "$WAIT_FOR is $(systemctl --user is-active "$WAIT_FOR"); starting $UNIT"
    systemd-run --user --unit "$UNIT" --description "D-201 learned driving, $NAME (cores 8-9)" -p Nice=19 \
      -E LD_OUT="$OUT" -E LD_NAME="$NAME" -E LD_MIN="$MIN" -E LD_MODE="$MODE" -E LD_LOGSTD="$LOGSTD" \
      -E LD_ENVS="$ENVS" -E LD_CPUS="$CPUS" /bin/bash "$ROOT/train/runs/learndrive/launch.sh" run
    ;;
  summary)
    summary
    ;;
  run)
    exec 9> "$OUT/launch.lock"
    flock -n 9 || { echo "$NAME: already running"; exit 1; }
    log "the run: $ENVS envs, $MIN min, cpus $CPUS"
    resume=()
    [ -n "${LD_RESUME:-}" ] && resume=(--resume "$LD_RESUME")
    taskset -c "$CPUS" nice -n 19 "$PY" train/ppo.py --task drive --mode "$MODE" --log-std "$LOGSTD" \
      --envs "$ENVS" --repeat 6 --steps 256 --minutes "$MIN" --snapshot-every 100 --run "$OUT/run" --seed 1 \
      "${resume[@]}" > "$OUT/run.log" 2>&1
    log "the run ended ($?): $(tail -1 "$OUT/run.log")"
    summary
    ;;
esac
