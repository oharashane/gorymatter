#!/bin/bash
# The black robots' walk with a learned correction (D-183; the owner, Q144: "yes train walking",
# "go ahead and train at any time"): `lab::march_env`, march's hand-written walk (`march::Walker`)
# corrected by a policy, each joint turned at most a share of its range, trained on the town's
# kerbs (sloped and square, 0.10 to 0.18 m, come at aslant) and the hills (up to 4.5% any way).
#
#   /home/shane/gorymatter-worktrees/robots/train/runs/robotwalk/launch.sh           the run
#   /home/shane/gorymatter-worktrees/robots/train/runs/robotwalk/launch.sh summary   the summary again
#
# Two runs side by side, as the spider's round two (D-48), each on a core of its own (taskset,
# WALK_CPUS "8,9"), nice 19, the trainer on the CPU, 16 environments, a snapshot every 500
# iterations, from scratch:
#   walk-a  share 0.12, seed 1
#   walk-b  share 0.25, seed 2
# Training stops after WALK_HOURS (8). Then the summary, within 40 min: the walk alone and each
# run's end and last 12 snapshots on the lab's courses (`lab march-policy FILE`: the lab's course,
# the town's, its kerb lower and come at aslant, the hills at 2.3% and 4.5% up, down and across,
# the flat with a shove; on its feet to the end, and how far). The pick of each run: most courses
# finished, then most metres; it must finish no fewer than the walk alone. In summary.txt (its
# first line the summary) and picks.txt (walk-a's, then walk-b's, then the better of the two).
# Logs: launch.log, and each run's walk-*.log; each run's files in walk-*/.
#
# Safe from a systemd timer: absolute paths, its environment set here, nothing read from a
# terminal, one at a time (flock), and its children killed with it.
# (Smoke test only: WALK_MIN, WALK_SNAPSHOT and WALK_CPUS shorten or move it.)

set -u
ROOT=/home/shane/gorymatter-worktrees/robots
OUT=$ROOT/train/runs/robotwalk
PY=/home/shane/Desktop/gorymatter/train/.venv/bin/python
LAB=$ROOT/target/release/lab
STYLE=march

export HOME=/home/shane
export PATH=/home/shane/.cargo/bin:/usr/local/bin:/usr/bin:/bin
export GORYMATTER_ROOT=$ROOT
export OMP_NUM_THREADS=1 MKL_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 CUDA_VISIBLE_DEVICES=
export CARGO_BUILD_JOBS=2
unset LAB_BODY LAB_ROBOT_STYLE LAB_SHARE LAB_CLIP MARCH_SLOPES MARCH_TRACE MARCH_TOWN \
  MARCH_SPEED MARCH_SLOPE MARCH_YAW MARCH_FULL MARCH_HILLS MARCH_TOWN3
cd "$ROOT" || exit 1
mkdir -p "$OUT"

CPUS=${WALK_CPUS:-8,9}
IFS=, read -r -a CPU <<< "$CPUS"
SNAP=${WALK_SNAPSHOT:-500}
HOURS=${WALK_HOURS:-8}
# name, seed, share
RUNS=("walk-a 1 0.12" "walk-b 2 0.25")

log() { echo "$(date '+%F %T') $*" >> "$OUT/launch.log"; }

# every descendant of a process
kids() {
  local p
  for p in $(ps -o pid= --ppid "$1"); do
    echo "$p"
    kids "$p"
  done
}

# ---------------------------------------------------------------- the summary

# check RUN LABEL FILE CPU: a line to checks-RUN.tsv: finished, metres, then each course's line
check() {
  local got
  got=$(env -i HOME="$HOME" PATH="$PATH" GORYMATTER_ROOT="$ROOT" taskset -c "$4" nice -n 19 \
    "$LAB" march-policy "$3" "$STYLE" 2>&1)
  local tally
  tally=$(echo "$got" | sed -n 's/^march-policy .*: [a-z]* \([0-9]*\) of \([0-9]*\) finished, \([0-9.]*\) m in all/\1\t\2\t\3/p')
  printf '%s\t%s\t%s\t%s\n' "$1" "$2" "$3" "${tally:--	-	-}" >> "$OUT/checks-$1.tsv"
  echo "$got" | grep -v '^march-policy\|^==\|^$' | sed "s|^|$1 $2: |" >> "$OUT/courses-$1.txt"
}

checks() { # name cpu
  local f r=$OUT/$1
  : > "$OUT/checks-$1.tsv"
  : > "$OUT/courses-$1.txt"
  [ -f "$r/latest.gmpl" ] && check "$1" "end" "$r/latest.gmpl" "$2"
  for f in $(ls "$r"/it*.gmpl 2>/dev/null | sort | tail -12); do
    check "$1" "$(basename "$f" .gmpl)" "$f" "$2"
  done
}

summary() {
  local began=${1:-} ended=${2:-} i=0 r
  log "summary: checking the walk alone and each run in the lab"
  : > "$OUT/checks-alone.tsv"
  : > "$OUT/courses-alone.txt"
  check alone "the walk alone" "" "${CPU[0]}" &
  for r in "${RUNS[@]}"; do
    set -- $r
    checks "$1" "${CPU[$((i % ${#CPU[@]}))]}" &
    i=$((i + 1))
  done
  wait
  python3 - "$OUT" "$began" "$ended" <<'PY'
import os, sys
out, began, ended = sys.argv[1:4]
def rows(name):
    path = os.path.join(out, f"checks-{name}.tsv")
    got = []
    for line in open(path) if os.path.exists(path) else []:
        f = line.rstrip("\n").split("\t")
        if len(f) < 6 or not f[3].isdigit():
            continue
        got.append(dict(label=f[1], file=f[2], done=int(f[3]), of=int(f[4]), m=float(f[5])))
    return got
say = lambda r: f"{r['done']} of {r['of']} courses finished, {r['m']:.1f} m in all"
alone = rows("alone")
alone = alone[0] if alone else None
bar = alone["done"] if alone else 0
lines, picks, best_all = [], [], []
for name in ("walk-a", "walk-b"):
    got = rows(name)
    if not got:
        lines.append(f"{name}: nothing trained")
        continue
    keep = [r for r in got if r["done"] >= bar] or got
    best = max(keep, key=lambda r: (r["done"], r["m"]))
    picks.append(best["file"])
    best_all.append(best)
    lines.append(f"{name} picked {best['file']} ({best['label']}): {say(best)}")
if best_all:
    picks.append(max(best_all, key=lambda r: (r["done"], r["m"]))["file"])
when = f"{began} to {ended}" if began else "summary made again"
head = (f"Robot walk training ({when}): " + " || ".join(lines)
        + f" || the walk alone: {say(alone) if alone else 'not checked'}. Lab only.")
with open(os.path.join(out, "summary.txt"), "w") as fh:
    fh.write(head + "\n")
with open(os.path.join(out, "picks.txt"), "w") as fh:
    fh.write("".join(f + "\n" for f in picks))
print(head)
PY
}

if [ "${1:-}" = summary ]; then
  summary "${2:-}" "${3:-}"
  exit 0
fi

# ---------------------------------------------------------------- the run

exec 9> "$OUT/launch.lock"
if ! flock -n 9; then
  log "launch.sh started again while it runs: left alone"
  exit 1
fi

START=$(date +%s)
END=$((START + HOURS * 3600))
SUMMARY_BY=$((END + 40 * 60))
began=$(date -d "@$START" '+%F %H:%M')
log "start: training until $(date -d "@$END" '+%F %H:%M'), the summary by $(date -d "@$SUMMARY_BY" '+%H:%M'); cores $CPUS"
old=$(ls -d "$OUT"/walk-* "$OUT"/checks-*.tsv "$OUT"/courses-*.txt "$OUT"/summary.txt "$OUT"/picks.txt 2>/dev/null)
if [ -n "$old" ]; then
  aside=$OUT/before-$(date -d "@$START" '+%Y%m%d-%H%M%S')
  mkdir -p "$aside"
  mv $old "$aside"/
  log "moved an earlier start's files to $aside"
fi

stop() {
  trap - TERM INT HUP
  local k
  k=$(kids $$)
  log "stopped by a signal; killing $(echo $k | wc -w) processes: $(echo $k)"
  [ -n "$k" ] && kill $k 2>/dev/null
  echo "Robot walk training ($began to $(date '+%H:%M')): stopped by a signal before the end; see launch.log and the runs' logs." > "$OUT/summary.txt"
  exit 143
}
trap stop TERM INT HUP

fail() {
  log "did not start: $*"
  echo "Robot walk training ($began): did not start: $*" > "$OUT/summary.txt"
  exit 1
}

for f in "$PY" bodies/trooper.gmbd train/ppo.py; do
  [ -e "$f" ] || fail "$f is missing"
done
# (a no-op when the binaries are up to date; nice 19, on the run's cores)
if ! taskset -c "$CPUS" nice -n 19 cargo build --release -p lab --bins >> "$OUT/launch.log" 2>&1; then
  fail "cargo build -p lab failed (launch.log)"
fi

run() { # name seed share cpu
  local left=$((END - $(date +%s))) m
  m=${WALK_MIN:-$((left / 60 - 3))}
  if [ "$m" -lt 2 ]; then
    log "$1: no time left"
    return
  fi
  log "$1: $STYLE's walk corrected by a share of $3, seed $2, $m min on core $4"
  timeout --signal=TERM --kill-after=60 "$left" taskset -c "$4" nice -n 19 "$PY" train/ppo.py \
    --task trooper --mode track --body "$STYLE" --share "$3" --envs 16 \
    --snapshot-every "$SNAP" --minutes "$m" --seed "$2" \
    --run "$OUT/$1" >> "$OUT/$1.log" 2>&1
  log "$1: ended ($?): $(grep '^done:' "$OUT/$1.log" | tail -1)"
}

i=0
for r in "${RUNS[@]}"; do
  run $r "${CPU[$((i % ${#CPU[@]}))]}" &
  i=$((i + 1))
  sleep 3
done
wait

ended=$(date '+%H:%M')
log "training done at $ended"
left=$((SUMMARY_BY - $(date +%s)))
[ "$left" -lt 60 ] && left=60
timeout --signal=TERM --kill-after=30 "$left" "$OUT/launch.sh" summary "$began" "$ended" \
  > /dev/null 2>&1 &
wait $!
rc=$?
if [ "$rc" != 0 ]; then
  log "summary did not finish ($rc)"
  [ -s "$OUT/summary.txt" ] || echo "Robot walk training ($began to $ended): trained; the summary did not finish by $(date -d "@$SUMMARY_BY" '+%H:%M'): run launch.sh summary" > "$OUT/summary.txt"
fi
log "$(head -1 "$OUT/summary.txt")"
log "end"
