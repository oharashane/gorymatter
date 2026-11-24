#!/bin/bash
# D-201's phase 3, part 2: the learned residual on planned paths. Night one's setup (residual,
# exploration std 0.37, every kind dealt as night one dealt them) on two seeds side by side, A (11)
# and B (12), 8 environments each, cores 8 and 9; GYM_PLANNED=1: on a turn round's or a kerb
# stop's piece the road driver with the planner (`manoeuvre.rs`) drives each tick and the policy's
# wheel and pedal are added to its own, its live planned stretch the line in the observation;
# elsewhere the few lines as before. Turning round strict.
#
#   train/runs/learndrive/launch4.sh run       both seeds (LD4_MIN, 390 minutes), then the summary;
#                                              as the unit gm-learndrive4-train
#   train/runs/learndrive/launch4.sh summary   the summary again
#
# The summary, for each seed: the last 6 snapshots, the latest and the best on the baseline's 35
# pieces in the sedan (clean counts only, GYM_PLANNED=1), the pick in the cab; the base alone once.
# summary.txt, checks-A.tsv, checks-B.tsv. Logs: launch.log, A/run.log, B/run.log.

set -u
ROOT=/home/shane/gorymatter-worktrees/learndrive3
OUT=${LD4_OUT:-$ROOT/train/runs/learndrive5}
PY=/home/shane/Desktop/gorymatter/train/.venv/bin/python
export HOME=/home/shane
export PATH=/home/shane/.cargo/bin:/usr/local/bin:/usr/bin:/bin
export OMP_NUM_THREADS=1 MKL_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 CUDA_VISIBLE_DEVICES=
export CARGO_BUILD_JOBS=3
unset GYM_KINDS GYM_KERB_BAND LEARNDRIVE_PIECES LEARNDRIVE_KINDS LEARNDRIVE_PLANNED
cd "$ROOT" || exit 1
mkdir -p "$OUT"
CPUS=${LD4_CPUS:-8,9}
export GYM_PLANNED=1
MIN=${LD4_MIN:-390}
log() { echo "$(date '+%F %T') $*" >> "$OUT/launch.log"; }

train() {
  local name=$1 seed=$2 dir=$OUT/$1
  mkdir -p "$dir"
  log "$name: night one's setup, the planned paths the line, $MIN min"
  GYM_PLANNED=1 taskset -c "$CPUS" nice -n 19 "$PY" train/ppo.py --task drive --mode residual \
    --log-std -1.0 --envs 8 --repeat 6 --steps 256 --minutes "$MIN" --snapshot-every 100 \
    --run "$dir/run" --seed "$seed" > "$dir/run.log" 2>&1
  log "$name: ended: $(tail -1 "$dir/run.log")"
}

# clean pieces finished by policy $1 in model $2, and where its table is
measure() {
  local f=$1 model=$2 dir
  dir=$(mktemp -d "$OUT/measure.XXXX")
  LEARNDRIVE_POLICY=$f LEARNDRIVE_OUT=$dir taskset -c "$CPUS" nice -n 19 \
    cargo test -q -p play --release learndrive_learned_$model -- --ignored --nocapture > "$dir/out.txt" 2>&1
  python3 train/runs/learndrive/summary.py "$dir" learned > "$dir/summary.txt" 2>&1
  echo "$(grep -c "^LEARNED $model .*: \(done\|stopped\|parked\|turned\) " "$dir/out.txt") $dir"
}

pick() {
  local name=$1 f r
  : > "$OUT/checks-$name.tsv"
  for f in $(ls "$OUT/$name"/run/it*.gmpl 2>/dev/null | sort | tail -6) "$OUT/$name/run/latest.gmpl" "$OUT/$name/run/best.gmpl"; do
    [ -f "$f" ] || continue
    r=$(measure "$f" sedan)
    printf '%s\t%s\t%s\n' "$f" "${r%% *}" "${r#* }" >> "$OUT/checks-$name.tsv"
  done
  sort -t$'\t' -k2 -gr "$OUT/checks-$name.tsv" | head -1
}

summary() {
  local a b pa pb na nb ca cb base
  a=$(pick A); b=$(pick B)
  pa=${a%%	*}; pb=${b%%	*}
  na=$(echo "$a" | cut -f2); nb=$(echo "$b" | cut -f2)
  ca=$(measure "$pa" cab); cb=$(measure "$pb" cab)
  base=$(measure pursuit sedan)
  {
    echo "learndrive4: seed A's pick $pa finished $na of 35 clean in the sedan (${ca%% *} in the cab); seed B's $pb $nb (${cb%% *} in the cab); the road driver with the planner 35, the base alone (the few lines, the planner on turns round and kerb stops) ${base%% *}; tables: $(echo "$a" | cut -f3), $(echo "$b" | cut -f3), ${ca#* }, ${cb#* }, ${base#* }"
    echo "seed A:"; cat "$OUT/checks-A.tsv"
    echo "seed B:"; cat "$OUT/checks-B.tsv"
  } > "$OUT/summary.txt"
  log "$(head -1 "$OUT/summary.txt")"
}

case "${1:-run}" in
  summary) summary ;;
  run)
    exec 9> "$OUT/launch.lock"
    flock -n 9 || { echo "learndrive4: already running"; exit 1; }
    log "the run: seeds A (11) and B (12) side by side, 8 envs each, planned, cpus $CPUS"
    train A 11 &
    train B 12 &
    wait
    summary
    ;;
esac
