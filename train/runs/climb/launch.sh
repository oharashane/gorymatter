#!/bin/bash
# D-98: the city zombie's two town walks taught to step up 0.25 to 0.5 m, overnight.
#
#   /home/shane/Desktop/gorymatter-climb/train/runs/climb/launch.sh           the night's run
#   /home/shane/Desktop/gorymatter-climb/train/runs/climb/launch.sh summary   the summary again
#
# Each walk trains on a core of its own (taskset, CLIMB_CPUS "8,9"; two cores in all), nice 19,
# the trainer on the CPU, 16 environments, resumed from the walk that ships (train/runs/climb/
# from/, made from the shipped files by train/unfold.py), as the kerb rounds were (D-22, D-55):
#   round 1, the step: in 80% of episodes a slab across the way (LAB_KERBS), 0.05 to 0.5 m
#     high (LAB_KERB_HEIGHTS), 1.5 to 4 m deep, its near edge 0.6 to 2.5 m ahead, to be stepped
#     up onto and walked off; no hand-overs;
#   round 2, the kerb round again with the same slabs, in 60% of episodes: 40% of episodes
#     raised from the floor by the get-ups first (LAB_FROM_FLOOR), half the rest taking over
#     from the idle's or the run's stride (LAB_FROM); resumed from round 1's end.
# Round 1 has 47% of the time to the deadline, round 2 the rest. Training stops by the
# deadline (07:40, or 7 h 40 min after the start if sooner; CLIMB_DEADLINE=HH:MM), each round
# by its own clock with a timeout behind it. Then the summary, by 07:55: each walk as it ships,
# each round's end and round 2's last snapshots in the lab (`lab policy FILE walk`: 20 fresh
# episodes on the flat and on a slab of 0.25, 0.4 and 0.5 m), the pick of each (on its feet
# on the flat in 19 or more of 20, then most often both feet up on the slabs), written to
# summary.txt (its first line is the summary) and picks.txt (what measure.sh measures).
# Logs: launch.log, and each round's walk-*.log; each round's files in walk-*/ (checkpoint.pt,
# latest.gmpl, it*.gmpl every 200 iterations, log.csv).
#
# Safe from a systemd timer or cron: absolute paths, its environment set here, nothing read
# from a terminal, one at a time (flock), and its children killed with it.
# (Smoke test only: CLIMB_ROUND1_MIN, CLIMB_ROUND2_MIN and CLIMB_SNAPSHOT shorten it.)

set -u
ROOT=/home/shane/Desktop/gorymatter-climb
OUT=$ROOT/train/runs/climb
PY=/home/shane/Desktop/gorymatter/train/.venv/bin/python
LAB=$ROOT/target/release/lab
P=policies/city-zombie

export HOME=/home/shane
export PATH=/home/shane/.cargo/bin:/usr/local/bin:/usr/bin:/bin
export GORYMATTER_ROOT=$ROOT
export OMP_NUM_THREADS=1 MKL_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 CUDA_VISIBLE_DEVICES=
export CARGO_BUILD_JOBS=2
unset LAB_KERBS LAB_KERB_HEIGHTS LAB_FROM LAB_FROM_SHARE LAB_FROM_FLOOR LAB_FROM_FLOOR_SHARE \
  LAB_JOBS LAB_RSI LAB_TOPPLE LAB_RATE LAB_CLIP LAB_BODY LAB_SHARE LAB_SHOVE_RAMP
cd "$ROOT" || exit 1
mkdir -p "$OUT"

CPUS=${CLIMB_CPUS:-8,9}
CPU_A=${CPUS%%,*}
CPU_B=${CPUS##*,}
SNAP=${CLIMB_SNAPSHOT:-200}
# name, clip, correction share, where it starts, the file that ships
W16=(16_15 clips/walk-16_15.gmcl 0.5 "$OUT/from/walk-16_15-kerb.pt" "$P/walk-16_15-kerb.gmpl")
W104=(104_02 clips/walk-104_02.gmcl 1.0 "$OUT/from/walk-104_02-r100-kerb.pt" "$P/walk-104_02-r100-kerb.gmpl")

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

# check WALK LABEL FILE CPU: the policy in the lab on the flat and on slabs of three heights,
# a line each to checks-WALK.tsv
check() {
  local h out up secs dist on
  for h in 0 0.25 0.4 0.5; do
    if [ "$h" = 0 ]; then
      out=$(env -i HOME="$HOME" PATH="$PATH" GORYMATTER_ROOT="$ROOT" \
        taskset -c "$4" nice -n 19 "$LAB" policy "$3" walk 2>&1)
    else
      out=$(env -i HOME="$HOME" PATH="$PATH" GORYMATTER_ROOT="$ROOT" LAB_KERBS=1 \
        LAB_KERB_HEIGHTS="$h,$h" taskset -c "$4" nice -n 19 "$LAB" policy "$3" walk 2>&1)
    fi
    up=$(sed -n 's/^walk, 20 fresh episodes: \([0-9]*\) of 20 .*/\1/p' <<< "$out")
    secs=$(sed -n 's/^walk, 20 fresh episodes: .* mean \([0-9.]*\) s, .*/\1/p' <<< "$out")
    dist=$(sed -n 's/.* mean \([0-9.-]*\) m forward.*/\1/p' <<< "$out")
    on=$(sed -n 's/^a kerb.s slab .*upright, in \([0-9]*\)$/\1/p' <<< "$out")
    printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$1" "$2" "$3" "$h" "${up:--}" "${secs:--}" \
      "${dist:--}" "${on:--}" >> "$OUT/checks-$1.tsv"
  done
}

# checks for one walk: as it ships, each round's end, round 2's last 24 snapshots (its last
# 4,800 iterations, about the last two hours; 5 s a policy)
checks() { # name shipped cpu
  local f r1=train/runs/climb/walk-$1-step r2=train/runs/climb/walk-$1-step-ho
  : > "$OUT/checks-$1.tsv"
  check "$1" "ships" "$2" "$3"
  [ -f "$r1/latest.gmpl" ] && check "$1" "round 1 end" "$r1/latest.gmpl" "$3"
  [ -f "$r2/latest.gmpl" ] && check "$1" "round 2 end" "$r2/latest.gmpl" "$3"
  for f in $(ls "$r2"/it*.gmpl 2>/dev/null | sort | tail -24); do
    check "$1" "round 2 $(basename "$f" .gmpl)" "$f" "$3"
  done
}

summary() {
  local began=${1:-} ended=${2:-}
  log "summary: checking each walk in the lab"
  checks "${W16[0]}" "${W16[4]}" "$CPU_A" &
  checks "${W104[0]}" "${W104[4]}" "$CPU_B" &
  wait
  python3 - "$OUT" "$began" "$ended" "${W16[0]}" "${W104[0]}" <<'PY'
import os, sys
out, began, ended, names = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4:]
H = ["0.25", "0.4", "0.5"]
def num(s):
    try:
        return float(s)
    except ValueError:
        return -1.0
lines, picks, table = [], [], []
for name in names:
    rows = {}
    path = os.path.join(out, f"checks-{name}.tsv")
    for line in open(path) if os.path.exists(path) else []:
        walk, label, f, h, up, secs, dist, on = line.rstrip("\n").split("\t")
        rows.setdefault((label, f), {})[h] = (num(up), num(secs), num(dist), num(on))
    def cell(r):
        flat = r.get("0", (-1, -1, -1, -1))
        return flat, [r.get(h, (-1, -1, -1, -1)) for h in H]
    def score(item):
        (label, f), r = item
        flat, steps = cell(r)
        return (flat[0] >= 19, sum(s[3] for s in steps), sum(s[0] for s in steps), flat[2])
    trained = [i for i in rows.items() if i[0][0] != "ships"]
    ships = [i for i in rows.items() if i[0][0] == "ships"]
    def say(r):
        flat, steps = cell(r)
        return (f"on the flat up {flat[0]:.0f} of 20, {flat[2]:.2f} m; both feet up on a slab of "
                f"0.25/0.4/0.5 m in {'/'.join(f'{s[3]:.0f}' for s in steps)} of 20")
    base = f" (as it ships: {say(ships[0][1])})" if ships else ""
    if not trained:
        lines.append(f"{name}: nothing trained{base}")
        continue
    (label, f), r = max(trained, key=score)
    picks.append(f)
    lines.append(f"{name}: picked {f} ({label}): {say(r)}{base}")
    for (label, f), r in rows.items():
        flat, steps = cell(r)
        table.append(f"{name}\t{label}\t{flat[0]:.0f}\t{flat[2]:.2f}\t"
                     + "\t".join(f"{s[0]:.0f}\t{s[3]:.0f}\t{s[2]:.2f}" for s in steps) + f"\t{f}")
when = f"{began} to {ended}" if began else "summary made again"
head = (f"D-98 climb ({when}): " + "; ".join(lines)
        + ". Lab only, fresh episodes; the town's measure is measure.sh.")
with open(os.path.join(out, "summary.txt"), "w") as fh:
    fh.write(head + "\n\n")
    fh.write("walk\tpolicy\tflat: up of 20\tflat: m\t"
             + "\t".join(f"{h} m: up\t{h} m: onto it\t{h} m: m" for h in H) + "\tfile\n")
    fh.write("\n".join(table) + "\n")
with open(os.path.join(out, "picks.txt"), "w") as fh:
    fh.write("".join(p + "\n" for p in picks))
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
DL=${CLIMB_DEADLINE:-07:40}
END=$(date -d "today $DL" +%s)
[ "$END" -le "$START" ] && END=$(date -d "tomorrow $DL" +%s)
[ "$END" -gt $((START + 460 * 60)) ] && END=$((START + 460 * 60))
SUMMARY_BY=$((END + 15 * 60))
began=$(date -d "@$START" '+%F %H:%M')
log "start: training until $(date -d "@$END" '+%F %H:%M'), the summary by $(date -d "@$SUMMARY_BY" '+%H:%M'); cores $CPU_A and $CPU_B"
# (anything an earlier start left is moved aside, so each round starts from where it should
# and its log.csv is its own)
old=$(ls -d "$OUT"/walk-* "$OUT"/checks-*.tsv "$OUT"/summary.txt "$OUT"/picks.txt 2>/dev/null)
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
  echo "D-98 climb ($began to $(date '+%H:%M')): stopped by a signal before the end; see launch.log and the rounds' logs." > "$OUT/summary.txt"
  exit 143
}
trap stop TERM INT HUP

fail() {
  log "did not start: $*"
  echo "D-98 climb ($began): did not start: $*" > "$OUT/summary.txt"
  exit 1
}

for f in "$PY" "${W16[3]}" "${W104[3]}" "${W16[4]}" "${W104[4]}"; do
  [ -e "$f" ] || fail "$f is missing"
done
# (a no-op when the binaries are up to date; two jobs, nice 19, on the run's two cores)
if ! taskset -c "$CPUS" nice -n 19 cargo build --release -p lab --bins >> "$OUT/launch.log" 2>&1; then
  fail "cargo build -p lab failed (launch.log)"
fi

# train CPU CLIP SHARE RESUME RUN MINUTES: one round, its knobs in the environment
train() {
  local left=$((END - $(date +%s)))
  if [ "$left" -lt 120 ]; then
    log "$5: no time left"
    return 1
  fi
  timeout --signal=TERM --kill-after=60 "$left" taskset -c "$1" nice -n 19 "$PY" train/ppo.py \
    --task walk --mode track --motion "$2" --share "$3" --body bodies/city-zombie.gmbd \
    --envs 16 --log-std -1.2 --snapshot-every "$SNAP" --minutes "$6" --resume "$4" \
    --run "$OUT/$5" >> "$OUT/$5.log" 2>&1
}

# minutes from now to the deadline, less a margin for a round's end (its 40 lab episodes)
minutes_left() { echo $(((END - $(date +%s)) / 60 - 3)); }

walk() { # name clip share start shipped cpu
  local r1=walk-$1-step r2=walk-$1-step-ho m1 m2 from rc
  m1=${CLIMB_ROUND1_MIN:-$(((END - START) * 47 / 100 / 60))}
  log "$1: round 1, the step, $m1 min on core $6"
  (
    export LAB_KERBS=0.8 LAB_KERB_HEIGHTS=0.05,0.5
    train "$6" "$2" "$3" "$4" "$r1" "$m1"
  )
  rc=$?
  log "$1: round 1 ended ($rc): $(grep '^done:' "$OUT/$r1.log" | tail -1)"
  from=$OUT/$r1/checkpoint.pt
  [ -f "$from" ] || from=$4
  m2=${CLIMB_ROUND2_MIN:-$(minutes_left)}
  log "$1: round 2, the kerb round's hand-overs with the step, $m2 min on core $6, from $from"
  (
    export LAB_KERBS=0.6 LAB_KERB_HEIGHTS=0.05,0.5
    export LAB_FROM_FLOOR=$P/getup-140_08.gmpl,$P/getup-140_02.gmpl LAB_FROM_FLOOR_SHARE=0.4
    export LAB_FROM=$P/idle-city-zombie-fl.gmpl,$P/run-city-zombie-kerb.gmpl LAB_FROM_SHARE=0.5
    train "$6" "$2" "$3" "$from" "$r2" "$m2"
  )
  rc=$?
  log "$1: round 2 ended ($rc): $(grep '^done:' "$OUT/$r2.log" | tail -1)"
}

walk "${W16[@]}" "$CPU_A" &
sleep 5
walk "${W104[@]}" "$CPU_B" &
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
  [ -s "$OUT/summary.txt" ] || echo "D-98 climb ($began to $ended): trained; the summary did not finish by $(date -d "@$SUMMARY_BY" '+%H:%M'): run launch.sh summary" > "$OUT/summary.txt"
fi
log "$(head -1 "$OUT/summary.txt")"
log "end"
