#!/bin/bash
# D-201's third run: two seeds side by side on cores 8 and 9, 8 environments each, residual, each in
# two stages: kerb stops alone with their band widened (GYM_KINDS=kerb, GYM_KERB_BAND=3,1.5:
# within 3 m along and 1.5 m across of the spot), then every kind with the band as the measure
# has it (1.5 and 0.6), resumed from the first. Turning round is strict in both: any kerb touched
# ends the episode, and the measure counts only clean turns.
#
#   train/runs/learndrive/launch3.sh run       both seeds (LD3_KERB_MIN 90 + LD3_ALL_MIN 270
#                                              minutes), then the summary; as the unit
#                                              gm-learndrive3-train
#   train/runs/learndrive/launch3.sh summary   the summary again
#
# The summary, for each seed: the last 6 snapshots, the latest and the best on the baseline's 35
# pieces in the sedan (clean counts only), the pick in the cab; the few lines alone once.
# summary.txt (its first line the summary), checks-A.tsv, checks-B.tsv. Logs: launch.log,
# A/run.log, B/run.log. Safe from a timer: absolute paths, its environment set here, flock.

set -u
ROOT=/home/shane/gorymatter-worktrees/learndrive
OUT=${LD3_OUT:-$ROOT/train/runs/learndrive4}
PY=/home/shane/Desktop/gorymatter/train/.venv/bin/python
export HOME=/home/shane
export PATH=/home/shane/.cargo/bin:/usr/local/bin:/usr/bin:/bin
export OMP_NUM_THREADS=1 MKL_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 CUDA_VISIBLE_DEVICES=
export CARGO_BUILD_JOBS=3
unset GYM_KINDS GYM_KERB_BAND LEARNDRIVE_PIECES LEARNDRIVE_KINDS
cd "$ROOT" || exit 1
mkdir -p "$OUT"
CPUS=${LD3_CPUS:-8,9}
KERB_MIN=${LD3_KERB_MIN:-90}
ALL_MIN=${LD3_ALL_MIN:-270}
log() { echo "$(date '+%F %T') $*" >> "$OUT/launch.log"; }

train() {
  local name=$1 seed=$2 dir=$OUT/$1
  mkdir -p "$dir"
  log "$name: kerb stops alone, band 3 and 1.5, $KERB_MIN min"
  GYM_KINDS=kerb GYM_KERB_BAND=3,1.5 taskset -c "$CPUS" nice -n 19 "$PY" train/ppo.py --task drive \
    --mode residual --log-std -1.0 --envs 8 --repeat 6 --steps 256 --minutes "$KERB_MIN" \
    --snapshot-every 100 --run "$dir/kerb" --seed "$seed" > "$dir/kerb.log" 2>&1
  log "$name: kerb stage ended: $(tail -1 "$dir/kerb.log")"
  log "$name: every kind, $ALL_MIN min, from the kerb stage"
  taskset -c "$CPUS" nice -n 19 "$PY" train/ppo.py --task drive --mode residual --envs 8 --repeat 6 \
    --steps 256 --minutes "$ALL_MIN" --snapshot-every 100 --run "$dir/run" --seed "$seed" \
    --resume "$dir/kerb/checkpoint.pt" > "$dir/run.log" 2>&1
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
    echo "learndrive3: seed A's pick $pa finished $na of 35 clean in the sedan (${ca%% *} in the cab); seed B's $pb $nb (${cb%% *} in the cab); the road driver 24, the few lines alone ${base%% *}; tables: $(echo "$a" | cut -f3), $(echo "$b" | cut -f3), ${ca#* }, ${cb#* }, ${base#* }"
    echo "seed A:"; cat "$OUT/checks-A.tsv"
    echo "seed B:"; cat "$OUT/checks-B.tsv"
  } > "$OUT/summary.txt"
  log "$(head -1 "$OUT/summary.txt")"
}

case "${1:-run}" in
  summary) summary ;;
  run)
    exec 9> "$OUT/launch.lock"
    flock -n 9 || { echo "learndrive3: already running"; exit 1; }
    log "the run: seeds A (11) and B (12) side by side, 8 envs each, cpus $CPUS"
    train A 11 &
    train B 12 &
    wait
    summary
    ;;
esac
