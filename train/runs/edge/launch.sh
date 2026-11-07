#!/bin/bash
# D-116's addition: get-ups from across a step's edge for the city zombie, overnight.
#
#   /home/shane/Desktop/gorymatter-climb3/train/runs/edge/launch.sh           the night's run
#   /home/shane/Desktop/gorymatter-climb3/train/runs/edge/launch.sh summary   the summary again
#
# A zombie that walks into one of the town's raised places (0.3 to 0.5 m) without stepping up
# falls across its edge, its hips on the top and its legs hanging, and its get-ups, trained on a
# level floor, cannot rise from there (D-116: two traces still down at 28 s). In the lab's
# get-up task, `LAB_EDGE` starts that share of episodes fallen across the edge of a step
# 0.3 to 0.5 m high (`LAB_EDGE_HEIGHTS`): standing 0.35 to 0.75 m before its face, toppled
# toward it; with `LAB_EDGE_BACK=1`, standing on it at its edge with its back to it, toppled
# back off it (as a step-up goes over backwards). The other half start as the get-ups trained,
# laid on the floor in their capture's first frame, so they keep the floor.
# Two runs, each on a core of its own (taskset, EDGE_CPUS "8,9"), nice 19, the trainer on the
# CPU, 16 environments, a snapshot every 400 iterations, each resumed from the get-up that
# ships (train/unfold.py put its actor into its round's checkpoint, train/runs/edge/from/):
#   edge-front  getup-140_02 (from the front, the brain's getup_front), toppled toward the edge
#   edge-back   getup-140_08 (from the back, the brain's getup), toppled back off the edge
# Training stops by the deadline (07:40, or 7 h 40 min after the start if sooner;
# EDGE_DEADLINE=HH:MM). Then the summary, by 07:55: each run's end and its last 20 snapshots,
# and the get-ups that ship, in the lab (`lab policy FILE getup`, 20 episodes each): laid on the
# floor in the capture's first frame, fallen on the floor any way (LAB_TOPPLE), and from across
# its edge (toward it for the front's, off it for the back's); the pick of each run (most stood
# from across its edge, of those standing laid in 19 or more of 20 and fallen in no more than 2
# fewer than the get-up that ships) in summary.txt (its first line is the summary) and picks.txt
# (front, then back), which measure.sh puts in the game's brain the morning after.
# Logs: launch.log, and each run's edge-*.log; each run's files in edge-*/.
#
# Safe from a systemd timer or cron: absolute paths, its environment set here, nothing read
# from a terminal, one at a time (flock), and its children killed with it.
# (Smoke test only: EDGE_MIN and EDGE_SNAPSHOT shorten it.)

set -u
ROOT=/home/shane/Desktop/gorymatter-climb3
OUT=$ROOT/train/runs/edge
PY=/home/shane/Desktop/gorymatter/train/.venv/bin/python
LAB=$ROOT/target/release/lab
P=policies/city-zombie

export HOME=/home/shane
export PATH=/home/shane/.cargo/bin:/usr/local/bin:/usr/bin:/bin
export GORYMATTER_ROOT=$ROOT
export OMP_NUM_THREADS=1 MKL_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 CUDA_VISIBLE_DEVICES=
export CARGO_BUILD_JOBS=3
unset LAB_KERBS LAB_KERB_HEIGHTS LAB_STEP_HEIGHTS LAB_STEP_FRONT LAB_FROM LAB_FROM_SHARE \
  LAB_FROM_FLOOR LAB_FROM_FLOOR_SHARE LAB_JOBS LAB_RSI LAB_TOPPLE LAB_RATE LAB_CLIP LAB_BODY \
  LAB_SHARE LAB_SHOVE_RAMP LAB_TRACE LAB_EDGE LAB_EDGE_HEIGHTS LAB_EDGE_BACK
cd "$ROOT" || exit 1
mkdir -p "$OUT"

CPUS=${EDGE_CPUS:-8,9}
IFS=, read -r -a CPU <<< "$CPUS"
SNAP=${EDGE_SNAPSHOT:-400}
# name, clip, the shipped get-up it resumes from, back (1) or toward (0) the edge, and the
# exploration it resumes with (the log of its std where the shipped snapshot was: 0.200 and
# 0.213; resumed at 0.3, the front's got up from the floor in 0 of 20 at most snapshots of a
# smoke test, at 0.2 in 20 of 20 at every one)
RUNS=("edge-front clips/getup-140_02.gmcl getup-140_02 0 -1.6"
  "edge-back clips/getup-140_08.gmcl getup-140_08 1 -1.55")
HEIGHTS=0.3,0.5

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

# check RUN LABEL FILE CPU BACK: the policy laid on the floor in its capture's first frame, from
# a real fall on the floor (toppled any way, LAB_TOPPLE, as the brain hands it a body), and from
# across its edge (toward it, or with BACK 1 off it backwards), a line to checks-RUN.tsv: stood
# of 20 and mean seconds to stand, each
check() {
  local out line=() knobs edge="LAB_EDGE=1 LAB_EDGE_HEIGHTS=$HEIGHTS"
  [ "$5" = 1 ] && edge="$edge LAB_EDGE_BACK=1"
  for knobs in "" "LAB_TOPPLE=1" "$edge"; do
    out=$(env -i HOME="$HOME" PATH="$PATH" GORYMATTER_ROOT="$ROOT" $knobs taskset -c "$4" \
      nice -n 19 "$LAB" policy "$3" getup 2>&1)
    line+=("$(sed -n 's/^getup, 20 fresh episodes from the floor: \([0-9]*\) of 20 got to their feet, mean \([0-9.]*\) s to stand.*/\1\t\2/p' <<< "$out")")
  done
  printf '%s\t%s\t%s\t%s\t%s\t%s\n' "$1" "$2" "$3" "${line[0]:--	-}" "${line[1]:--	-}" \
    "${line[2]:--	-}" >> "$OUT/checks-$1.tsv"
}

# checks for one run: its end and its last 20 snapshots
checks() { # name cpu back
  local f r=train/runs/edge/$1
  : > "$OUT/checks-$1.tsv"
  [ -f "$r/latest.gmpl" ] && check "$1" "end" "$r/latest.gmpl" "$2" "$3"
  for f in $(ls "$r"/it*.gmpl 2>/dev/null | sort | tail -20); do
    check "$1" "$(basename "$f" .gmpl)" "$f" "$2" "$3"
  done
}

summary() {
  local began=${1:-} ended=${2:-} i=0 r
  log "summary: checking each run in the lab"
  : > "$OUT/checks-ships.tsv"
  for r in "${RUNS[@]}"; do
    set -- $r
    checks "$1" "${CPU[$i]}" "$4" &
    i=$((i + 1))
  done
  wait
  check ships "getup-140_02, toward an edge" "$P/getup-140_02.gmpl" "${CPU[0]}" 0 &
  check ships "getup-140_08, off an edge backwards" "$P/getup-140_08.gmpl" "${CPU[1]:-${CPU[0]}}" 1 &
  wait
  python3 - "$OUT" "$began" "$ended" <<'PY'
import os, sys
out, began, ended = sys.argv[1:4]
def rows(name):
    path = os.path.join(out, f"checks-{name}.tsv")
    got = []
    for line in open(path) if os.path.exists(path) else []:
        f = line.rstrip("\n").split("\t")
        if len(f) < 9:
            continue
        num = lambda s: int(s) if s.isdigit() else 0
        sec = lambda s: float(s) if s.replace(".", "", 1).isdigit() else 0.0
        got.append(dict(label=f[1], file=f[2], floor=num(f[3]), floor_s=sec(f[4]),
                        fell=num(f[5]), fell_s=sec(f[6]), edge=num(f[7]), edge_s=sec(f[8])))
    return got
def say(r, way):
    return (f"laid on the floor {r['floor']}/20 in {r['floor_s']:.1f} s, fallen on the floor "
            f"{r['fell']}/20 in {r['fell_s']:.1f} s, from across an edge ({way}) {r['edge']}/20 in "
            f"{r['edge_s']:.1f} s")
lines, picks, table = [], [], []
ship = {r["file"].rsplit("/", 1)[-1]: r for r in rows("ships")}
for name, way, was in [("edge-front", "toward it", "getup-140_02.gmpl"),
                       ("edge-back", "off it backwards", "getup-140_08.gmpl")]:
    got = rows(name)
    if not got:
        lines.append(f"{name}: nothing trained")
        continue
    # (keeping the floor: laid, 19 of 20 or more; fallen, no more than 2 fewer than as it ships)
    bar = ship[was]["fell"] - 2 if was in ship else 0
    keep = [r for r in got if r["floor"] >= 19 and r["fell"] >= bar] or got
    best = max(keep, key=lambda r: (r["edge"], r["floor"], -r["edge_s"]))
    picks.append(best["file"])
    lines.append(f"{name} picked {best['file']} ({best['label']}): {say(best, way)}")
    table += [f"{name}\t{r['label']}\t{say(r, way)}\t{r['file']}" for r in got]
ships = "; ".join(f"{r['label']}: {say(r, '')}" for r in rows("ships")).replace(" ()", "")
when = f"{began} to {ended}" if began else "summary made again"
head = (f"D-116 edge get-ups ({when}): " + " || ".join(lines) + f" || as they ship: {ships}."
        " Lab only, 20 episodes each; the edge 0.3 to 0.5 m.")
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
DL=${EDGE_DEADLINE:-07:40}
END=$(date -d "today $DL" +%s)
[ "$END" -le "$START" ] && END=$(date -d "tomorrow $DL" +%s)
[ "$END" -gt $((START + 460 * 60)) ] && END=$((START + 460 * 60))
SUMMARY_BY=$((END + 15 * 60))
began=$(date -d "@$START" '+%F %H:%M')
log "start: training until $(date -d "@$END" '+%F %H:%M'), the summary by $(date -d "@$SUMMARY_BY" '+%H:%M'); cores $CPUS"
# (anything an earlier start left is moved aside, so each run starts from the shipped get-up
# and its log.csv is its own)
old=$(ls -d "$OUT"/edge-* "$OUT"/checks-*.tsv "$OUT"/summary.txt "$OUT"/picks.txt 2>/dev/null)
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
  echo "D-116 edge get-ups ($began to $(date '+%H:%M')): stopped by a signal before the end; see launch.log and the runs' logs." > "$OUT/summary.txt"
  exit 143
}
trap stop TERM INT HUP

fail() {
  log "did not start: $*"
  echo "D-116 edge get-ups ($began): did not start: $*" > "$OUT/summary.txt"
  exit 1
}

for f in "$PY" clips/getup-140_02.gmcl clips/getup-140_08.gmcl "$P/getup-140_02.gmpl" \
  "$P/getup-140_08.gmpl" "$OUT/from/getup-140_02.pt" "$OUT/from/getup-140_08.pt"; do
  [ -e "$f" ] || fail "$f is missing"
done
# (a no-op when the binaries are up to date; nice 19, on the run's cores)
if ! taskset -c "$CPUS" nice -n 19 cargo build --release -p lab --bins >> "$OUT/launch.log" 2>&1; then
  fail "cargo build -p lab failed (launch.log)"
fi

run() { # name clip from back log-std cpu
  local left=$((END - $(date +%s))) m back=()
  m=${EDGE_MIN:-$((left / 60 - 3))}
  if [ "$m" -lt 2 ]; then
    log "$1: no time left"
    return
  fi
  [ "$4" = 1 ] && back=(LAB_EDGE_BACK=1)
  log "$1: from $3, half its episodes across an edge ($([ "$4" = 1 ] && echo back off it || echo toward it)), $m min on core $6"
  env LAB_EDGE=0.5 LAB_EDGE_HEIGHTS=$HEIGHTS "${back[@]}" \
    timeout --signal=TERM --kill-after=60 "$left" taskset -c "$6" nice -n 19 "$PY" train/ppo.py \
    --task getup --mode track --motion "$2" --share 0.5 --body bodies/city-zombie.gmbd \
    --envs 16 --snapshot-every "$SNAP" --minutes "$m" --resume "$OUT/from/$3.pt" --log-std "$5" \
    --run "$OUT/$1" >> "$OUT/$1.log" 2>&1
  log "$1: ended ($?): $(grep '^done:' "$OUT/$1.log" | tail -1)"
}

i=0
for r in "${RUNS[@]}"; do
  run $r "${CPU[$i]}" &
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
  [ -s "$OUT/summary.txt" ] || echo "D-116 edge get-ups ($began to $ended): trained; the summary did not finish by $(date -d "@$SUMMARY_BY" '+%H:%M'): run launch.sh summary" > "$OUT/summary.txt"
fi
log "$(head -1 "$OUT/summary.txt")"
log "end"
