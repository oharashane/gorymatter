#!/bin/bash
# The city zombie's two walks trained on slopes (D-186's addition, Q151; the owner, 2026-11-16:
# "train on slopes, timing doesn't matter", and "go ahead and train at any time"). On 1 m hills
# zombies fell 121 times in the three-minute horde against 89 on the level (D-186).
#
#   /home/shane/gorymatter-worktrees/hills2/train/runs/slopes/launch.sh           the run
#   /home/shane/gorymatter-worktrees/hills2/train/runs/slopes/launch.sh summary   the summary again
#
# Each walk the city zombie is dealt resumes from the snapshot that ships (its actor in its
# round's checkpoint, train/unfold.py, in from/), tracking its clip at its share as it trained, with
# its -fl and -kerb rounds' knobs kept (a sidewalk's step across the way in 60% of episodes, 40%
# raised from the floor by the get-ups that ship, half the rest taking over from the idle's or the
# run's stride), and the floor tilted in 80% of episodes (LAB_SLOPES): grades of 0 to 2.3% (the
# 1 m hills), a quarter of them 2.3 to 4.5% (the 2 m hills), the way uphill any way round the walk
# (up, down, across and between), a kerb on the slope as on the level:
#   slope-16_15    walk-16_15-kerb (clips/walk-16_15.gmcl, share 0.5), seed 1
#   slope-104_02   walk-104_02-r100-kerb (clips/walk-104_02.gmcl, share 1.0), seed 2
# Two runs, each on a core of its own (taskset, SLOPE_CPUS "8,9"), nice 19, the trainer on the CPU,
# 16 environments, a snapshot every 200 iterations, at the exploration they shipped with (log std
# -1.2). Training runs SLOPE_HOURS (4) hours; then the summary (about 40 minutes): each run's end
# and its last 12 snapshots, and the walk that ships, in the lab (`lab policy FILE walk`, 20
# episodes each):
#   level      the level floor (it must keep what it had: no more than one fewer up)
#   kerb       a sidewalk's step across the way, every episode (no more than one fewer up)
#   gentle     slopes of 0 to 2.3%, any way (the 1 m hills)
#   steep      slopes of 2.3 to 4.5%, any way (the 2 m hills)
#   both       a slope (as trained) and a kerb on it, every episode
#   floor      raised from the floor by the get-ups first (no more than two fewer up)
# The pick of each run: most up on gentle, steep and both together, of those keeping level, kerb and
# floor; ties by the metres walked on slopes. In summary.txt (its first line the summary) and
# picks.txt (slope-16_15's, then slope-104_02's), which the measure puts in the town
# (train/runs/slopes/measure.sh: play's mix_measured on 1 m hills and on the level).
# Logs: launch.log, and each run's slope-*.log; each run's files in slope-*/.
#
# Safe from a systemd timer: absolute paths, its environment set here, nothing read from a
# terminal, one at a time (flock), and its children killed with it.
# (Smoke test only: SLOPE_MIN, SLOPE_SNAPSHOT and SLOPE_CPUS shorten or move it.)

set -u
ROOT=/home/shane/gorymatter-worktrees/hills2
OUT=$ROOT/train/runs/slopes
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
  LAB_CLIP LAB_BODY LAB_SHARE LAB_SHOVE_RAMP LAB_TRACE LAB_EDGE LAB_EDGE_HEIGHTS LAB_EDGE_BACK \
  LAB_SLOPES LAB_SLOPE_GRADES LAB_SLOPE_STEEP
cd "$ROOT" || exit 1
mkdir -p "$OUT"

CPUS=${SLOPE_CPUS:-8,9}
IFS=, read -r -a CPU <<< "$CPUS"
SNAP=${SLOPE_SNAPSHOT:-200}
HOURS=${SLOPE_HOURS:-4}
FLOOR=$P/getup-140_08-edge.gmpl,$P/getup-140_02.gmpl
FROM=$P/idle-city-zombie-fl.gmpl,$P/run-city-zombie-s175-kerb.gmpl
# name, seed, the walk that ships, its clip, its share, the round's checkpoint it was cut from
RUNS=(
  "slope-16_15 1 walk-16_15-kerb clips/walk-16_15.gmcl 0.5 /home/shane/Desktop/gorymatter/train/runs/walk-city-zombie-16_15-kerb/checkpoint.pt"
  "slope-104_02 2 walk-104_02-r100-kerb clips/walk-104_02.gmcl 1.0 /home/shane/gorymatter-worktrees/horde/train/runs/walk-city-zombie-104_02-r100-kerb/checkpoint.pt"
)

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

# lab CPU KNOBS... -- ARGS...: the lab's lines for a policy, its environment clean
lab() {
  local cpu=$1
  shift
  local knobs=()
  while [ "$1" != "--" ]; do knobs+=("$1"); shift; done
  shift
  env -i HOME="$HOME" PATH="$PATH" GORYMATTER_ROOT="$ROOT" "${knobs[@]}" taskset -c "$cpu" \
    nice -n 19 "$LAB" policy "$@" 2>&1
}

UP='s/^walk, 20 fresh episodes: \([0-9]*\) of 20 stayed up the full 10 s, mean [0-9.]* s, mean \([-0-9.]*\) m forward.*/\1\t\2/p'
SLOPE='s/^on a slope in [0-9]* of 20 .*: stayed up the full 10 s in \([0-9]*\), mean \([-0-9.]*\) m forward/\1\t\2/p'

# check RUN LABEL FILE CPU: a line to checks-RUN.tsv (up of 20 and metres forward for each)
check() {
  local level kerb gentle steep both floor
  level=$(lab "$4" -- "$3" walk | sed -n "$UP")
  kerb=$(lab "$4" LAB_KERBS=1 -- "$3" walk | sed -n "$UP")
  gentle=$(lab "$4" LAB_SLOPES=1 LAB_SLOPE_GRADES=0,0.023 LAB_SLOPE_STEEP=0,0 -- "$3" walk | sed -n "$SLOPE")
  steep=$(lab "$4" LAB_SLOPES=1 LAB_SLOPE_GRADES=0.023,0.045 LAB_SLOPE_STEEP=0,0 -- "$3" walk | sed -n "$SLOPE")
  both=$(lab "$4" LAB_SLOPES=1 LAB_KERBS=1 -- "$3" walk | sed -n "$SLOPE")
  floor=$(lab "$4" LAB_FROM_FLOOR="$FLOOR" LAB_FROM_FLOOR_SHARE=1 -- "$3" walk | sed -n "$UP")
  printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$1" "$2" "$3" "${level:--	-}" "${kerb:--	-}" \
    "${gentle:--	-}" "${steep:--	-}" "${both:--	-}" "${floor:--	-}" >> "$OUT/checks-$1.tsv"
}

# checks for one run: its end and its last 12 snapshots
checks() { # name cpu
  local f r=train/runs/slopes/$1
  : > "$OUT/checks-$1.tsv"
  [ -f "$r/latest.gmpl" ] && check "$1" "end" "$r/latest.gmpl" "$2"
  for f in $(ls "$r"/it*.gmpl 2>/dev/null | sort | tail -12); do
    check "$1" "$(basename "$f" .gmpl)" "$f" "$2"
  done
}

summary() {
  local began=${1:-} ended=${2:-} i=0 r
  log "summary: checking each run in the lab"
  : > "$OUT/checks-ships-16_15.tsv"
  : > "$OUT/checks-ships-104_02.tsv"
  check ships-16_15 "walk-16_15-kerb" "$P/walk-16_15-kerb.gmpl" "${CPU[0]}" &
  check ships-104_02 "walk-104_02-r100-kerb" "$P/walk-104_02-r100-kerb.gmpl" "${CPU[$((1 % ${#CPU[@]}))]}" &
  wait
  for r in "${RUNS[@]}"; do
    set -- $r
    checks "$1" "${CPU[$((i % ${#CPU[@]}))]}" &
    i=$((i + 1))
  done
  wait
  python3 - "$OUT" "$began" "$ended" <<'PY'
import os, sys
out, began, ended = sys.argv[1:4]
KEYS = ["level", "kerb", "gentle", "steep", "both", "floor"]
def rows(name):
    path = os.path.join(out, f"checks-{name}.tsv")
    got = []
    for line in open(path) if os.path.exists(path) else []:
        f = line.rstrip("\n").split("\t")
        if len(f) < 15:
            continue
        num = lambda s: int(s) if s.isdigit() else 0
        dist = lambda s: float(s) if s.replace(".", "", 1).replace("-", "", 1).isdigit() else 0.0
        r = dict(label=f[1], file=f[2])
        for k, key in enumerate(KEYS):
            r[key] = num(f[3 + 2 * k])
            r[key + "_m"] = dist(f[4 + 2 * k])
        got.append(r)
    return got
def say(r):
    return (f"level {r['level']}/20, kerb {r['kerb']}/20, slopes to 2.3% {r['gentle']}/20 "
            f"({r['gentle_m']:.1f} m), 2.3 to 4.5% {r['steep']}/20 ({r['steep_m']:.1f} m), a slope "
            f"and a kerb {r['both']}/20, from the floor {r['floor']}/20")
lines, picks, table = [], [], []
for name, ships_name in (("slope-16_15", "ships-16_15"), ("slope-104_02", "ships-104_02")):
    ship = rows(ships_name)
    ship = ship[0] if ship else None
    got = rows(name)
    if not got:
        lines.append(f"{name}: nothing trained")
        picks.append("")
        continue
    keep = [r for r in got if ship is None or (r["level"] >= ship["level"] - 1
            and r["kerb"] >= ship["kerb"] - 1 and r["floor"] >= ship["floor"] - 2)]
    if not keep:
        lines.append(f"{name}: no snapshot kept the level, the kerb and the floor as it ships")
        keep = got
    best = max(keep, key=lambda r: (r["gentle"] + r["steep"] + r["both"],
                                    r["gentle_m"] + r["steep_m"] + r["both_m"]))
    picks.append(best["file"])
    lines.append(f"{name} picked {best['file']} ({best['label']}): {say(best)}; as it ships: "
                 + (say(ship) if ship else "not checked"))
    table += [f"{name}\t{r['label']}\t{say(r)}\t{r['file']}" for r in got]
when = f"{began} to {ended}" if began else "summary made again"
head = f"Slope walking ({when}): " + " || ".join(lines) + ". Lab only, 20 episodes each."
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
END=$((START + HOURS * 3600))
[ -n "${SLOPE_MIN:-}" ] && END=$((START + SLOPE_MIN * 60 + 120))
SUMMARY_BY=$((END + 45 * 60))
began=$(date -d "@$START" '+%F %H:%M')
log "start: training until $(date -d "@$END" '+%F %H:%M'), the summary by $(date -d "@$SUMMARY_BY" '+%H:%M'); cores $CPUS"
# (anything an earlier start left is moved aside, so each run starts from the walk that ships)
old=$(ls -d "$OUT"/slope-* "$OUT"/checks-*.tsv "$OUT"/summary.txt "$OUT"/picks.txt 2>/dev/null)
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
  echo "Slope walking ($began to $(date '+%H:%M')): stopped by a signal before the end; see launch.log and the runs' logs." > "$OUT/summary.txt"
  exit 143
}
trap stop TERM INT HUP

fail() {
  log "did not start: $*"
  echo "Slope walking ($began): did not start: $*" > "$OUT/summary.txt"
  exit 1
}

for f in "$PY" clips/walk-16_15.gmcl clips/walk-104_02.gmcl ${FLOOR//,/ } ${FROM//,/ }; do
  [ -e "$f" ] || fail "$f is missing"
done
mkdir -p "$OUT/from"
for r in "${RUNS[@]}"; do
  set -- $r
  # (the walk that ships, its actor in its round's checkpoint, if not made already)
  if [ ! -e "$OUT/from/$3.pt" ]; then
    [ -e "$6" ] || fail "$6 is missing"
    taskset -c "$CPUS" nice -n 19 "$PY" train/unfold.py "$P/$3.gmpl" "$6" "$OUT/from/$3.pt" \
      >> "$OUT/launch.log" 2>&1 || fail "unfold.py $3 failed (launch.log)"
  fi
done
# (a no-op when the binaries are up to date; nice 19, on the run's cores)
if ! taskset -c "$CPUS" nice -n 19 cargo build --release -p lab --bins >> "$OUT/launch.log" 2>&1; then
  fail "cargo build -p lab failed (launch.log)"
fi

run() { # name seed walk clip share checkpoint cpu
  local left=$((END - $(date +%s))) m
  m=${SLOPE_MIN:-$((left / 60 - 3))}
  if [ "$m" -lt 2 ]; then
    log "$1: no time left"
    return
  fi
  log "$1: from $3, seed $2, $m min on core $7"
  env LAB_SLOPES=0.8 LAB_SLOPE_GRADES=0,0.023 LAB_SLOPE_STEEP=0.25,0.045 LAB_KERBS=0.6 \
    LAB_FROM_FLOOR="$FLOOR" LAB_FROM_FLOOR_SHARE=0.4 LAB_FROM="$FROM" LAB_FROM_SHARE=0.5 \
    timeout --signal=TERM --kill-after=60 "$((left + 60))" taskset -c "$7" nice -n 19 "$PY" train/ppo.py \
    --task walk --mode track --motion "$4" --share "$5" \
    --body bodies/city-zombie.gmbd --envs 16 --snapshot-every "$SNAP" --minutes "$m" \
    --resume "$OUT/from/$3.pt" --log-std -1.2 --seed "$2" \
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
  [ -s "$OUT/summary.txt" ] || echo "Slope walking ($began to $ended): trained; the summary did not finish by $(date -d "@$SUMMARY_BY" '+%H:%M'): run launch.sh summary" > "$OUT/summary.txt"
fi
log "$(head -1 "$OUT/summary.txt")"
log "end"
