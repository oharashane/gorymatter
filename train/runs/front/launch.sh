#!/bin/bash
# The city zombie's get-up from the front, trained on through the night (D-179's finding: of 89
# falls in a three-minute town run, 29 lay face down 3 s on, and 4 of the 9 that lay 30 s or more
# were on their front; D-123 left the front's edge pick out).
#
#   /home/shane/gorymatter-worktrees/getup2/train/runs/front/launch.sh           the night's run
#   /home/shane/gorymatter-worktrees/getup2/train/runs/front/launch.sh summary   the summary again
#
# Face down on flat ground first. The front get-up that ships (getup-140_02, the brain's
# `getup_front`) stands laid face down in its capture's first frame in 20 of 20, but from a real
# fall onto the front (`LAB_TOPPLE` with `LAB_TOPPLE_FRONT`: standing, motors off, shoved from
# behind within 30°, left to come to rest) in 9 of 20. Each run resumes from it (its actor in its
# round's checkpoint, train/unfold.py, in from/), a share of its episodes from a real fall onto the
# front and the rest laid as it trained, so it keeps the capture's start:
#   front-a  seed 1, half its episodes from a real fall onto the front
#   front-b  seed 2, seven tenths of them
# Two runs, each on a core of its own (taskset, FRONT_CPUS "8,9"), nice 19, the trainer on the
# CPU, 16 environments, a snapshot every 400 iterations, at the exploration it shipped with (the
# log of its std 0.2, -1.6: resumed at 0.3 it unlearned the floor, D-116).
# Training stops by the deadline (07:15, or 7 h 15 min after the start if sooner;
# FRONT_DEADLINE=HH:MM). Then the summary, by 07:55: each run's end and its last 20 snapshots, and
# the get-up that ships, in the lab (`lab policy FILE getup` and `... walk`, 20 episodes each):
#   laid     laid face down in the capture's first frame (it must keep 19 of 20)
#   fell     from a real fall onto the front (what the night trains for)
#   walk     the walk (walk-16_15-kerb) taking over from a body toppled onto its front and raised
#            by it (LAB_FROM_FLOOR with the back's get-up that ships; LAB_TOPPLE_FRONT): stayed up
#            the full 10 s. The held edge pick (D-123) got up at a step's face and walked straight
#            back into it, rising and falling within 3 m until the stuck rule took it; once on flat
#            ground it fell 1.5 s after standing. A pick must keep the walk on its feet after it
#            at least as often as the get-up that ships.
#   edge     from across a step's edge toward it, 0.3 to 0.5 m (not trained here; said).
# The pick of each run: most stood from a real fall, of those laid 19 or more and walk no fewer
# than the get-up that ships; ties by the walk, then seconds to stand. In summary.txt (its first
# line the summary) and picks.txt (front-a's, then front-b's, then the better of the two), which
# the morning's measure puts in the game's brain (`GETUP_FRONT`, train/runs/front/measure.sh).
# Logs: launch.log, and each run's front-*.log; each run's files in front-*/.
#
# Safe from a systemd timer: absolute paths, its environment set here, nothing read from a
# terminal, one at a time (flock), and its children killed with it.
# (Smoke test only: FRONT_MIN, FRONT_SNAPSHOT and FRONT_CPUS shorten or move it.)

set -u
ROOT=/home/shane/gorymatter-worktrees/getup2
OUT=$ROOT/train/runs/front
PY=/home/shane/Desktop/gorymatter/train/.venv/bin/python
LAB=$ROOT/target/release/lab
P=policies/city-zombie

export HOME=/home/shane
export PATH=/home/shane/.cargo/bin:/usr/local/bin:/usr/bin:/bin
export GORYMATTER_ROOT=$ROOT
export OMP_NUM_THREADS=1 MKL_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 CUDA_VISIBLE_DEVICES=
export CARGO_BUILD_JOBS=2
unset LAB_KERBS LAB_KERB_HEIGHTS LAB_STEP_HEIGHTS LAB_STEP_FRONT LAB_FROM LAB_FROM_SHARE \
  LAB_FROM_FLOOR LAB_FROM_FLOOR_SHARE LAB_JOBS LAB_RSI LAB_TOPPLE LAB_TOPPLE_FRONT LAB_RATE \
  LAB_CLIP LAB_BODY LAB_SHARE LAB_SHOVE_RAMP LAB_TRACE LAB_EDGE LAB_EDGE_HEIGHTS LAB_EDGE_BACK
cd "$ROOT" || exit 1
mkdir -p "$OUT"

CPUS=${FRONT_CPUS:-8,9}
IFS=, read -r -a CPU <<< "$CPUS"
SNAP=${FRONT_SNAPSHOT:-400}
SHIPS=$P/getup-140_02.gmpl
BACK=$P/getup-140_08-edge.gmpl
WALK=$P/walk-16_15-kerb.gmpl
# name, seed, the share of episodes from a real fall onto the front
RUNS=("front-a 1 0.5" "front-b 2 0.7")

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

# lab CPU KNOBS... -- ARGS...: the lab's line for a policy, its environment clean
lab() {
  local cpu=$1
  shift
  local knobs=()
  while [ "$1" != "--" ]; do knobs+=("$1"); shift; done
  shift
  env -i HOME="$HOME" PATH="$PATH" GORYMATTER_ROOT="$ROOT" "${knobs[@]}" taskset -c "$cpu" \
    nice -n 19 "$LAB" policy "$@" 2>&1
}

# check RUN LABEL FILE CPU: laid, fell, walk, edge, a line to checks-RUN.tsv (stood of 20 and
# mean seconds to stand for laid, fell and edge; stayed up the full 10 s for walk)
check() {
  local laid fell walk edge got='s/^getup, 20 fresh episodes from the floor: \([0-9]*\) of 20 got to their feet, mean \([0-9.]*\) s to stand.*/\1\t\2/p'
  laid=$(lab "$4" -- "$3" getup | sed -n "$got")
  fell=$(lab "$4" LAB_TOPPLE=1 LAB_TOPPLE_FRONT=1 -- "$3" getup | sed -n "$got")
  walk=$(lab "$4" LAB_FROM_FLOOR="$BACK,$3" LAB_FROM_FLOOR_SHARE=1 LAB_TOPPLE_FRONT=1 -- "$WALK" walk \
    | sed -n 's/^walk, 20 fresh episodes: \([0-9]*\) of 20 stayed up the full 10 s.*/\1/p')
  edge=$(lab "$4" LAB_EDGE=1 LAB_EDGE_HEIGHTS=0.3,0.5 -- "$3" getup | sed -n "$got")
  printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$1" "$2" "$3" "${laid:--	-}" "${fell:--	-}" \
    "${walk:--}" "${edge:--	-}" >> "$OUT/checks-$1.tsv"
}

# checks for one run: its end and its last 20 snapshots
checks() { # name cpu
  local f r=train/runs/front/$1
  : > "$OUT/checks-$1.tsv"
  [ -f "$r/latest.gmpl" ] && check "$1" "end" "$r/latest.gmpl" "$2"
  for f in $(ls "$r"/it*.gmpl 2>/dev/null | sort | tail -20); do
    check "$1" "$(basename "$f" .gmpl)" "$f" "$2"
  done
}

summary() {
  local began=${1:-} ended=${2:-} i=0 r
  log "summary: checking each run in the lab"
  : > "$OUT/checks-ships.tsv"
  check ships "getup-140_02" "$SHIPS" "${CPU[0]}" &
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
        if len(f) < 10:
            continue
        num = lambda s: int(s) if s.isdigit() else 0
        sec = lambda s: float(s) if s.replace(".", "", 1).isdigit() else 0.0
        got.append(dict(label=f[1], file=f[2], laid=num(f[3]), laid_s=sec(f[4]), fell=num(f[5]),
                        fell_s=sec(f[6]), walk=num(f[7]), edge=num(f[8]), edge_s=sec(f[9])))
    return got
def say(r):
    return (f"laid face down {r['laid']}/20 in {r['laid_s']:.1f} s, from a real fall onto the front "
            f"{r['fell']}/20 in {r['fell_s']:.1f} s, the walk on its feet after it {r['walk']}/20, "
            f"from across an edge toward it {r['edge']}/20")
ship = rows("ships")
ship = ship[0] if ship else None
bar = ship["walk"] if ship else 0
lines, picks, table, best_all = [], [], [], []
for name in ("front-a", "front-b"):
    got = rows(name)
    if not got:
        lines.append(f"{name}: nothing trained")
        continue
    keep = [r for r in got if r["laid"] >= 19 and r["walk"] >= bar]
    if not keep:
        lines.append(f"{name}: no snapshot kept laid 19 of 20 and the walk {bar} of 20")
        keep = got
    best = max(keep, key=lambda r: (r["fell"], r["walk"], -r["fell_s"]))
    picks.append(best["file"])
    best_all.append(best)
    lines.append(f"{name} picked {best['file']} ({best['label']}): {say(best)}")
    table += [f"{name}\t{r['label']}\t{say(r)}\t{r['file']}" for r in got]
if best_all:
    top = max(best_all, key=lambda r: (r["fell"], r["walk"], -r["fell_s"]))
    picks.append(top["file"])
ships = say(ship) if ship else "not checked"
when = f"{began} to {ended}" if began else "summary made again"
head = (f"Front get-up night ({when}): " + " || ".join(lines) + f" || as it ships: {ships}."
        " Lab only, 20 episodes each.")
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

# ---------------------------------------------------------------- the night

exec 9> "$OUT/launch.lock"
if ! flock -n 9; then
  log "launch.sh started again while it runs: left alone"
  exit 1
fi

START=$(date +%s)
DL=${FRONT_DEADLINE:-07:15}
END=$(date -d "today $DL" +%s)
[ "$END" -le "$START" ] && END=$(date -d "tomorrow $DL" +%s)
[ "$END" -gt $((START + 435 * 60)) ] && END=$((START + 435 * 60))
SUMMARY_BY=$((END + 40 * 60))
began=$(date -d "@$START" '+%F %H:%M')
log "start: training until $(date -d "@$END" '+%F %H:%M'), the summary by $(date -d "@$SUMMARY_BY" '+%H:%M'); cores $CPUS"
# (anything an earlier start left is moved aside, so each run starts from the shipped get-up)
old=$(ls -d "$OUT"/front-* "$OUT"/checks-*.tsv "$OUT"/summary.txt "$OUT"/picks.txt 2>/dev/null)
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
  echo "Front get-up night ($began to $(date '+%H:%M')): stopped by a signal before the end; see launch.log and the runs' logs." > "$OUT/summary.txt"
  exit 143
}
trap stop TERM INT HUP

fail() {
  log "did not start: $*"
  echo "Front get-up night ($began): did not start: $*" > "$OUT/summary.txt"
  exit 1
}

for f in "$PY" clips/getup-140_02.gmcl "$SHIPS" "$BACK" "$WALK" "$OUT/from/getup-140_02.pt"; do
  [ -e "$f" ] || fail "$f is missing"
done
# (a no-op when the binaries are up to date; nice 19, on the run's cores)
if ! taskset -c "$CPUS" nice -n 19 cargo build --release -p lab --bins >> "$OUT/launch.log" 2>&1; then
  fail "cargo build -p lab failed (launch.log)"
fi

run() { # name seed topple cpu
  local left=$((END - $(date +%s))) m
  m=${FRONT_MIN:-$((left / 60 - 3))}
  if [ "$m" -lt 2 ]; then
    log "$1: no time left"
    return
  fi
  log "$1: from getup-140_02, seed $2, $3 of its episodes from a real fall onto the front, $m min on core $4"
  env LAB_TOPPLE="$3" LAB_TOPPLE_FRONT=1 \
    timeout --signal=TERM --kill-after=60 "$left" taskset -c "$4" nice -n 19 "$PY" train/ppo.py \
    --task getup --mode track --motion clips/getup-140_02.gmcl --share 0.5 \
    --body bodies/city-zombie.gmbd --envs 16 --snapshot-every "$SNAP" --minutes "$m" \
    --resume "$OUT/from/getup-140_02.pt" --log-std -1.6 --seed "$2" \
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
  [ -s "$OUT/summary.txt" ] || echo "Front get-up night ($began to $ended): trained; the summary did not finish by $(date -d "@$SUMMARY_BY" '+%H:%M'): run launch.sh summary" > "$OUT/summary.txt"
fi
log "$(head -1 "$OUT/summary.txt")"
log "end"
