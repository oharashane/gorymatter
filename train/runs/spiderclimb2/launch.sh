#!/bin/bash
# D-187's second addition: the spider's climb onto a wall, learned, the second night. The first
# night's pick (climb-b's end) climbed in the lab by a loose measure (on the face: its back toward
# the face's way out, three feet stuck) and in the town crumpled at the wall's foot (the owner,
# 2026-11-17: "that video of the spider climbing looks like a failure to me! it started strong, fell
# and crumbled on the ground"). The same climb task (crates/lab/src/spider_wall.rs, `--task
# spiderclimb`) with the second night's pay (`LAB_CLIMB_PAY=sustain`): the whole body's height held
# up the face (the lower of its two parts' middles, as far as its feet stuck to the face hold it),
# charged while that lower part sags under 0.45 m, and falling off the face once up charged 5 and
# the episode over; 25 s episodes; walls 2 to 8 m tall (the first night's 2 to 6; the town's are 7 m
# and more).
#
#   /home/shane/gorymatter-worktrees/climbship-train/train/runs/spiderclimb2/launch.sh           the run
#   /home/shane/gorymatter-worktrees/climbship-train/train/runs/spiderclimb2/launch.sh summary   the summary again
#
# Two runs, each on a core of its own (taskset, CLIMB_CPUS "8,9"), nice 19, the trainer on the CPU,
# 16 environments, a snapshot every CLIMB_SNAPSHOT iterations:
#   climb-c  from the first night's climb-b (its checkpoint, copied to resume-climb-b.pt), share 0.5, seed 3
#   climb-d  from scratch, share 0.5, seed 4
# Training stops by the deadline (CLIMB_DEADLINE=HH:MM, 07:50 unless given, or 7 h 15 min after the
# start if sooner). Then the summary, by 40 minutes after: each run's end and its last 10 snapshots
# in the lab, 24 episodes each from seed 9000 (`lab spider-climb FILE 24 9000`, the first night's
# 20 s episodes and walls, its pay not set), the first night's pick and the hand-written climb
# alone on the same 24. Judged by the honest measure: in how many the whole body held 1.5 m or more
# for 3 s running, then its mean seconds there, then fewest down at the end. In summary.txt (its
# first line the summary) and picks.txt (climb-c's, then climb-d's, then the better of the two).
# Logs: launch.log, and each run's climb-*.log; each run's files in climb-*/.
#
# Safe from a systemd timer: absolute paths, its environment set here, nothing read from a
# terminal, one at a time (flock), and its children killed with it.
# (Smoke test only: CLIMB_MIN, CLIMB_SNAPSHOT, CLIMB_CPUS and CLIMB_ROOT shorten or move it.)

set -u
ROOT=${CLIMB_ROOT:-/home/shane/gorymatter-worktrees/climbship-train}
OUT=$ROOT/train/runs/spiderclimb2
PY=/home/shane/Desktop/gorymatter/train/.venv/bin/python
LAB=$ROOT/target/release/lab
EPISODES=24
SEED0=9000

export HOME=/home/shane
export PATH=/home/shane/.cargo/bin:/usr/local/bin:/usr/bin:/bin
export GORYMATTER_ROOT=$ROOT
export OMP_NUM_THREADS=1 MKL_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 CUDA_VISIBLE_DEVICES=
export CARGO_BUILD_JOBS=2
unset LAB_KERBS LAB_KERB_HEIGHTS LAB_STEP_HEIGHTS LAB_STEP_FRONT LAB_FROM LAB_FROM_SHARE \
  LAB_FROM_FLOOR LAB_FROM_FLOOR_SHARE LAB_JOBS LAB_RSI LAB_TOPPLE LAB_TOPPLE_FRONT LAB_RATE \
  LAB_CLIP LAB_BODY LAB_SHARE LAB_SHOVE_RAMP LAB_TRACE LAB_EDGE LAB_EDGE_HEIGHTS LAB_EDGE_BACK \
  LAB_SPIDER_BODY LAB_SPIDER_BUMPS LAB_CLIMB_HEIGHTS LAB_CLIMB_AHEAD LAB_CLIMB_DECK LAB_CLIMB_MOUNT \
  LAB_CLIMB_PAY LAB_CLIMB_TRACE
cd "$ROOT" || exit 1
mkdir -p "$OUT"

CPUS=${CLIMB_CPUS:-8,9}
IFS=, read -r -a CPU <<< "$CPUS"
SNAP=${CLIMB_SNAPSHOT:-100}
# name, seed, share, what it starts from (a checkpoint, or "scratch")
RESUME=$OUT/resume-climb-b.pt
FIRST=$OUT/first-climb-b.gmpl
RUNS=("climb-c 3 0.5 $RESUME" "climb-d 4 0.5 scratch")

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

# check RUN LABEL FILE CPU: the lab's summary line for FILE (its pay not set: the first night's
# 20 s episodes), a line to checks-RUN.tsv: the run, the label, the file, the line
check() {
  local line
  line=$(env -i HOME="$HOME" PATH="$PATH" GORYMATTER_ROOT="$ROOT" \
    taskset -c "$4" nice -n 19 "$LAB" spider-climb "$3" "$EPISODES" "$SEED0" 2>&1 | grep '^spider-climb, ')
  echo "$1	$2	$3	$line" >> "$OUT/checks-$1.tsv"
}

# checks for one run: its end and its last 10 snapshots
checks() { # name cpu
  local f r=$OUT/$1
  : > "$OUT/checks-$1.tsv"
  [ -f "$r/latest.gmpl" ] && check "$1" "end" "$r/latest.gmpl" "$2"
  for f in $(ls "$r"/it*.gmpl 2>/dev/null | sort | tail -10); do
    check "$1" "$(basename "$f" .gmpl)" "$f" "$2"
  done
}

summary() {
  local began=${1:-} ended=${2:-} i=0 r
  log "summary: checking each run in the lab"
  : > "$OUT/checks-ref.tsv"
  : > "$OUT/checks-first.tsv"
  check ref ref ref "${CPU[0]}" &
  check first first "$FIRST" "${CPU[1]:-${CPU[0]}}" &
  wait
  for r in "${RUNS[@]}"; do
    set -- $r
    checks "$1" "${CPU[$((i % ${#CPU[@]}))]}" &
    i=$((i + 1))
  done
  wait
  python3 - "$OUT" "$began" "$ended" "$EPISODES" <<'PY'
import os, re, sys
out, began, ended, n = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4]
PAT = re.compile(
    r"on the face in (\d+) .*?up 1\.5 m in (\d+), onto the deck in (\d+) of (\d+), fell in (\d+), "
    r"rose ([-\d.]+) m on average; mean return ([-\d.]+); the whole body 1\.5 m up ([\d.]+) s on "
    r"average \(in (\d+)\), held 3 s at 1\.5 m or more in (\d+) \(the most held 3 s ([-\d.]+) m on "
    r"average\), down at the end in (\d+)")
def rows(name):
    path = os.path.join(out, f"checks-{name}.tsv")
    got = []
    for line in open(path) if os.path.exists(path) else []:
        f = line.rstrip("\n").split("\t")
        if len(f) < 4:
            continue
        m = PAT.search(f[3])
        if not m:
            continue
        g = m.groups()
        got.append(dict(label=f[1], file=f[2], on=int(g[0]), up=int(g[1]), deck=int(g[2]),
                        decks=int(g[3]), fell=int(g[4]), rise=float(g[5]), ret=float(g[6]),
                        high=float(g[7]), high_any=int(g[8]), held=int(g[9]), held_m=float(g[10]),
                        down=int(g[11])))
    return got
def say(r):
    return (f"the whole body held 1.5 m up 3 s in {r['held']}/{n}, {r['high']:.1f} s up on average "
            f"(the most held 3 s {r['held_m']:.2f} m on average), down at the end {r['down']}/{n}; "
            f"onto the deck {r['deck']}/{r['decks']} (loosely on the face {r['on']})")
key = lambda r: (r["held"], r["high"], -r["down"])
lines, picks, table, best_all = [], [], [], []
for name, what in (("ref", "the hand-written climb alone"), ("first", "the first night's pick")):
    got = rows(name)
    if got:
        lines.append(f"{what}: {say(got[0])}")
for name in ("climb-c", "climb-d"):
    got = rows(name)
    if not got:
        lines.append(f"{name}: nothing trained")
        continue
    best = max(got, key=key)
    picks.append(best["file"])
    best_all.append(best)
    lines.append(f"{name} picked {best['file']} ({best['label']}): {say(best)}")
    table += [f"{name}\t{r['label']}\t{say(r)}\t{r['file']}" for r in got]
if best_all:
    picks.append(max(best_all, key=key)["file"])
when = f"{began} to {ended}" if began else "summary made again"
head = f"Spider climb, second night ({when}): " + " || ".join(lines) + f". Lab only, {n} walls from seed 9000."
with open(os.path.join(out, "summary.txt"), "w") as fh:
    fh.write(head + "\n\n" + "\n".join(table) + "\n")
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
DL=${CLIMB_DEADLINE:-07:50}
END=$(date -d "today $DL" +%s)
[ "$END" -le "$START" ] && END=$(date -d "tomorrow $DL" +%s)
[ "$END" -gt $((START + 435 * 60)) ] && END=$((START + 435 * 60))
SUMMARY_BY=$((END + 40 * 60))
began=$(date -d "@$START" '+%F %H:%M')
log "start: training until $(date -d "@$END" '+%F %H:%M'), the summary by $(date -d "@$SUMMARY_BY" '+%H:%M'); cores $CPUS"
# (anything an earlier start left is moved aside, so each run starts from scratch)
old=$(ls -d "$OUT"/climb-c "$OUT"/climb-d "$OUT"/climb-*.log "$OUT"/checks-*.tsv "$OUT"/summary.txt "$OUT"/picks.txt 2>/dev/null)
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
  echo "Spider climb ($began to $(date '+%H:%M')): stopped by a signal before the end; see launch.log and the runs' logs." > "$OUT/summary.txt"
  exit 143
}
trap stop TERM INT HUP

fail() {
  log "did not start: $*"
  echo "Spider climb ($began): did not start: $*" > "$OUT/summary.txt"
  exit 1
}

[ -e "$PY" ] || fail "$PY is missing"
[ -e "$RESUME" ] || fail "$RESUME is missing"
[ -e "$FIRST" ] || fail "$FIRST is missing"
# (a no-op when the binaries are up to date; nice 19, on the run's cores)
if ! taskset -c "$CPUS" nice -n 19 cargo build --release -p lab --bins >> "$OUT/launch.log" 2>&1; then
  fail "cargo build -p lab failed (launch.log)"
fi

run() { # name seed share from cpu
  local left=$((END - $(date +%s))) m from=()
  m=${CLIMB_MIN:-$((left / 60 - 3))}
  if [ "$m" -lt 2 ]; then
    log "$1: no time left"
    return
  fi
  [ "$4" != scratch ] && from=(--resume "$4")
  log "$1: from $4, seed $2, share $3, $m min on core $5"
  LAB_CLIMB_PAY=sustain LAB_CLIMB_HEIGHTS=2,8 timeout --signal=TERM --kill-after=60 "$left" taskset -c "$5" nice -n 19 "$PY" train/ppo.py \
    --task spiderclimb --mode track --share "$3" --body spider-town --envs 16 \
    --snapshot-every "$SNAP" --minutes "$m" --eval-every 0 --log-std -0.7 --seed "$2" \
    "${from[@]}" --run "$OUT/$1" >> "$OUT/$1.log" 2>&1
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
  [ -s "$OUT/summary.txt" ] || echo "Spider climb ($began to $ended): trained; the summary did not finish by $(date -d "@$SUMMARY_BY" '+%H:%M'): run launch.sh summary" > "$OUT/summary.txt"
fi
log "$(head -1 "$OUT/summary.txt")"
log "end"
