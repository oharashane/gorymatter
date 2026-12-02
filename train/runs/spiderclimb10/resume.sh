#!/bin/bash
# Round five resumed (D-187's tenth addition): the 2026-11-26 23:01 reboot stopped launch.sh's two runs
# 302 of their 477 minutes in. Each run goes on from its own checkpoint.pt (its weights, Adam's state,
# the observation and return statistics, the iteration count; the exploration as it had decayed: no
# --log-std, which would reset it) for the 175 minutes it had left, with launch.sh's knobs, each in
# its own memory scope (4G). Then launch.sh's summary. Snapshots go on from it053400 / it040100 in the
# same folders; best.gmpl at the reboot is kept as best-reboot.gmpl (the trainer's best starts again).
#   setsid nohup .../resume.sh > .../resume.out 2>&1 < /dev/null &
set -u
ROOT=/home/shane/gorymatter-worktrees/climbnight10
OUT=$ROOT/train/runs/spiderclimb10
PY=/home/shane/Desktop/gorymatter/train/.venv/bin/python
FIRST=$OUT/climb-i-pick.gmpl
MIN=${RESUME_MIN:-175}

export HOME=/home/shane
export PATH=/home/shane/.cargo/bin:/usr/local/bin:/usr/bin:/bin
export XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus
export GORYMATTER_ROOT=$ROOT
export OMP_NUM_THREADS=1 MKL_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 CUDA_VISIBLE_DEVICES=
cd "$ROOT" || exit 1

log() { echo "$(date '+%F %T') $*" >> "$OUT/launch.log"; }

exec 9> "$OUT/launch.lock"
if ! flock -n 9; then
  log "resume.sh started while something holds launch.lock: left alone"
  exit 1
fi

for r in crest-k crest-l; do
  [ -f "$OUT/$r/best-reboot.gmpl" ] || cp "$OUT/$r/best.gmpl" "$OUT/$r/best-reboot.gmpl"
  cp "$OUT/$r/checkpoint.pt" "$OUT/$r/checkpoint-reboot.pt" 2>/dev/null
done
began=$(date '+%F %H:%M')
log "resume: after the 2026-11-26 23:01 reboot, each run from its checkpoint.pt for $MIN min; cores 8,9"

KNOBS="LAB_CLIMB_PAY=crest LAB_CLIMB_CREST=1 LAB_CLIMB_WARM=$FIRST LAB_CLIMB_WARM_SHARE=0.5 LAB_CLIMB_HEIGHTS=3,7 LAB_CLIMB_DECK=1 LAB_CLIMB_SECS=35"

run() { # name seed cpu
  log "$1: resumed from $OUT/$1/checkpoint.pt, seed $2, $MIN min on core $3, knobs $KNOBS"
  env $KNOBS systemd-run --user --scope -q -p MemoryMax=4G -p MemorySwapMax=0 \
    timeout --signal=TERM --kill-after=60 $((MIN * 60 + 300)) taskset -c "$3" nice -n 19 "$PY" train/ppo.py \
    --task spiderclimb --mode track --share 0.5 --body spider-town --envs 16 \
    --snapshot-every 100 --minutes "$MIN" --eval-every 0 --seed "$2" \
    --resume "$OUT/$1/checkpoint-reboot.pt" --run "$OUT/$1" >> "$OUT/$1.log" 2>&1
  log "$1: ended ($?): $(grep '^done:' "$OUT/$1.log" | tail -1)"
}

run crest-k 13 8 &
sleep 3
run crest-l 14 9 &
wait

ended=$(date '+%H:%M')
log "resumed training done at $ended"
# (the summary on the same cores, in its own scope; launch.sh's own lock is not taken by `summary`)
systemd-run --user --scope -q -p MemoryMax=4G -p MemorySwapMax=0 \
  timeout --signal=TERM --kill-after=30 3600 "$OUT/launch.sh" summary "2026-11-26 17:59 (resumed $began)" "$ended" \
  > /dev/null 2>&1
log "summary ($?): $(head -1 "$OUT/summary.txt")"
log "end"
