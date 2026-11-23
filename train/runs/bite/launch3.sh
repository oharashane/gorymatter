#!/bin/bash
# D-185's learned bite, round three (bite5): from round two's pick (round2-a it056000), the
# window and a player lying drawn more (LAB_BITE_DRAW: standing 0.2, the window 0.3, the jeep and
# the bike 0.1 each, lying 0.3), and at those two, within `lab::bite::REACH_FALL` (0.35 m) of their
# body, a bow past the walk's fall is no fall (the reach probe, bite5: the lying player's body
# is touched only with the chest about level, which ended every episode; the game's brain lets
# the learned bite reach the same way). Two runs side by side:
#   round3-a  seed 3, exploration log std -1.2, the lab's fall (the chest's up under 0.3)
#   round3-b  seed 4, log std -1.2, the game brain's fall (the chest's up under 0.5,
#             LAB_BITE_FALL_UP=0.5) everywhere but within reach
# Each on a core of its own (BITE_CPUS "8,9"), nice 19, 16 environments, a snapshot every 500
# iterations, 7 h 15 min at most (BITE_DEADLINE=HH:MM sooner). Then the summary: each run's end
# and last 10 snapshots in the lab under the lab's own rule, 20 episodes of each target; the
# pick of each run the most bitten, then the most stayed up. summary.txt, picks.txt, launch.log.
#
#   /home/shane/gorymatter-worktrees/bite5/train/runs/bite/launch3.sh           the run
#   /home/shane/gorymatter-worktrees/bite5/train/runs/bite/launch3.sh summary   the summary again
#
# Round two's note follows, from launch.sh.
# D-185's learned bite, round two (bite4): from round one's pick, half its episodes from any way
# round and from 0.6 m, more of the window and of a player lying (lab::bite::Kind::draw).
# Round one's note follows. D-185's learned bite, trained through a night: the lab's `bite` task (crates/lab/src/bite.rs),
# a correction on the city zombie's steerable walk (walk-16_15, share 0.5) told toward a player
# standing (any way round), in an open jeep, on an e-bike, behind a sedan's broken front window or
# lying at its feet, and paid for its head on their body (the game's 5 cm contact, its 1.2 s hold).
#
#   /home/shane/gorymatter-worktrees/bite4/train/runs/bite/launch.sh           the night's run
#   /home/shane/gorymatter-worktrees/bite4/train/runs/bite/launch.sh summary   the summary again
#
# Each run resumes from the steer policy's checkpoint widened for the bite's observation
# (train/runs/bite/widen.py: zero weights on the target's 11 numbers, so it starts walking as the
# steer policy does), in from/steer-16_15-bite.pt, made from the main checkout's
# train/runs/steer-city-zombie-16_15/checkpoint.pt if it is not there:
#   round2-a  seed 1, exploration log std -1.2 (round one: bite-a, from the steer policy)
#   round2-b  seed 2, exploration log std -1.0
# (the reward's knobs at their defaults, `lab::bite::close_k`, `touch_pay`, `pose_share`: of two
# 45-minute tries, paying its head on them twice as much, at -0.9, bit less and fell more)
# Two runs, each on a core of its own (taskset, BITE_CPUS "8,9"), nice 19, the trainer on the CPU,
# 16 environments, a snapshot every 500 iterations (about 15 minutes: a core did about 2,200
# samples a second in the smoke test). Training stops by the deadline (07:15, or 7 h 15 min after
# the start if sooner; BITE_DEADLINE=HH:MM). Then the summary, by 07:55: each run's
# end and its last 10 snapshots in the lab, 20 episodes of each target (`lab policy FILE bite`
# with LAB_BITE_KIND): bitten of 20 (by contact), seconds to the first bite, stayed up the full
# 10 s. The pick of each run: most bitten over the five targets, ties by stayed up, then by
# seconds to the bite. In summary.txt (its first line the summary) and picks.txt (round2-a's, then
# round2-b's, then the better of the two). The game hands over with PLAY_BITE_POLICY (D-185).
# Logs: launch.log, and each run's bite-*.log; each run's files in bite-*/.
#
# Safe from a systemd timer: absolute paths, its environment set here, nothing read from a
# terminal, one at a time (flock), and its children killed with it.
# (Smoke test only: BITE_MIN, BITE_SNAPSHOT and BITE_CPUS shorten or move it.)
set -u
ROOT=/home/shane/gorymatter-worktrees/bite5
OUT=$ROOT/train/runs/bite
PY=/home/shane/Desktop/gorymatter/train/.venv/bin/python
LAB=$ROOT/target/release/lab
STEER=/home/shane/Desktop/gorymatter/train/runs/steer-city-zombie-16_15/checkpoint.pt
FROM=$OUT/from/round2-a-56000.pt
PICK=/home/shane/gorymatter-worktrees/bite4/train/runs/bite/round2-a
KINDS="standing jeep bike window lying"

export HOME=/home/shane
export PATH=/home/shane/.cargo/bin:/usr/local/bin:/usr/bin:/bin
export GORYMATTER_ROOT=$ROOT
export OMP_NUM_THREADS=1 MKL_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 CUDA_VISIBLE_DEVICES=
export CARGO_BUILD_JOBS=2
unset LAB_KERBS LAB_KERB_HEIGHTS LAB_STEP_HEIGHTS LAB_STEP_FRONT LAB_FROM LAB_FROM_SHARE \
  LAB_FROM_FLOOR LAB_FROM_FLOOR_SHARE LAB_JOBS LAB_RSI LAB_TOPPLE LAB_TOPPLE_FRONT LAB_RATE \
  LAB_CLIP LAB_BODY LAB_SHARE LAB_SHOVE_RAMP LAB_TRACE LAB_EDGE LAB_EDGE_HEIGHTS LAB_EDGE_BACK \
  LAB_BITE_KIND LAB_BITE_DRAW LAB_BITE_FALL_UP LAB_BITE_REACH_FALL LAB_BITE_NOFALL
cd "$ROOT" || exit 1
mkdir -p "$OUT"

CPUS=${BITE_CPUS:-8,9}
IFS=, read -r -a CPU <<< "$CPUS"
SNAP=${BITE_SNAPSHOT:-500}
# name, seed, the exploration's log std
RUNS=("round3-a 3 -1.2 0" "round3-b 4 -1.2 0.5")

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

# check RUN LABEL FILE CPU: each target's bitten of 20, seconds to the first bite and stayed up,
# a line to checks-RUN.tsv
check() {
  local k line row="$1	$2	$3"
  for k in $KINDS; do
    line=$(env -i HOME="$HOME" PATH="$PATH" GORYMATTER_ROOT="$ROOT" LAB_BITE_KIND="$k" \
      taskset -c "$4" nice -n 19 "$LAB" policy "$3" bite 2>&1 | grep '^bite, 20 fresh episodes')
    row="$row	$(echo "$line" | sed -n 's/.*bitten in \([0-9]*\) of 20, mean \([0-9.]*\) s to the first bite.* \([0-9]*\) stayed up the full.*/\1	\2	\3/p')"
  done
  echo "$row" >> "$OUT/checks-$1.tsv"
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
  for r in "${RUNS[@]}"; do
    set -- $r
    checks "$1" "${CPU[$((i % ${#CPU[@]}))]}" &
    i=$((i + 1))
  done
  wait
  python3 - "$OUT" "$began" "$ended" $KINDS <<'PY'
import os, sys
out, began, ended, kinds = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4:]
def rows(name):
    path = os.path.join(out, f"checks-{name}.tsv")
    got = []
    for line in open(path) if os.path.exists(path) else []:
        f = line.rstrip("\n").split("\t")
        if len(f) < 3 + 3 * len(kinds):
            continue
        num = lambda s: int(s) if s.isdigit() else 0
        sec = lambda s: float(s) if s.replace(".", "", 1).isdigit() else 0.0
        per = {k: (num(f[3 + 3 * i]), sec(f[4 + 3 * i]), num(f[5 + 3 * i])) for i, k in enumerate(kinds)}
        got.append(dict(label=f[1], file=f[2], per=per,
                        bitten=sum(p[0] for p in per.values()), up=sum(p[2] for p in per.values()),
                        secs=sum(p[1] * p[0] for p in per.values()) / max(1, sum(p[0] for p in per.values()))))
    return got
def say(r):
    return ", ".join(f"{k} {r['per'][k][0]}/20 ({r['per'][k][1]:.1f} s, up {r['per'][k][2]})" for k in kinds) + \
        f"; {r['bitten']}/{20 * len(kinds)} bitten, {r['up']} stayed up"
lines, picks, table, best_all = [], [], [], []
for name in ("round3-a", "round3-b"):
    got = rows(name)
    if not got:
        lines.append(f"{name}: nothing trained")
        continue
    best = max(got, key=lambda r: (r["bitten"], r["up"], -r["secs"]))
    picks.append(best["file"])
    best_all.append(best)
    lines.append(f"{name} picked {best['file']} ({best['label']}): {say(best)}")
    table += [f"{name}\t{r['label']}\t{say(r)}\t{r['file']}" for r in got]
if best_all:
    top = max(best_all, key=lambda r: (r["bitten"], r["up"], -r["secs"]))
    picks.append(top["file"])
when = f"{began} to {ended}" if began else "summary made again"
head = f"Bite round three ({when}): " + " || ".join(lines) + ". Lab only, 20 episodes of each target."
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
  log "launch3.sh started again while it runs: left alone"
  exit 1
fi

START=$(date +%s)
DL=${BITE_DEADLINE:-07:15}
END=$(date -d "today $DL" +%s)
[ "$END" -le "$START" ] && END=$(date -d "tomorrow $DL" +%s)
[ "$END" -gt $((START + 435 * 60)) ] && END=$((START + 435 * 60))
SUMMARY_BY=$((END + 40 * 60))
began=$(date -d "@$START" '+%F %H:%M')
log "start: training until $(date -d "@$END" '+%F %H:%M'), the summary by $(date -d "@$SUMMARY_BY" '+%H:%M'); cores $CPUS"
# (anything an earlier start left is moved aside, so each run starts from the widened steer)
old=$(ls -d "$OUT"/round3-a "$OUT"/round3-b "$OUT"/round3-*.log "$OUT"/checks-*.tsv "$OUT"/summary.txt "$OUT"/picks.txt 2>/dev/null)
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
  echo "Bite round three ($began to $(date '+%H:%M')): stopped by a signal before the end; see launch.log and the runs' logs." > "$OUT/summary.txt"
  exit 143
}
trap stop TERM INT HUP

fail() {
  log "did not start: $*"
  echo "Bite round three ($began): did not start: $*" > "$OUT/summary.txt"
  exit 1
}

for f in "$PY" clips/walk-16_15.gmcl bodies/city-zombie.gmbd bodies/lq-player.gmbd; do
  [ -e "$f" ] || fail "$f is missing"
done
if [ ! -e "$FROM" ]; then
  [ -e "$PICK/it056000.gmpl" ] || fail "$PICK/it056000.gmpl is missing"
  mkdir -p "$OUT/from"
  taskset -c "$CPUS" nice -n 19 "$PY" train/unfold.py "$PICK/it056000.gmpl" "$PICK/checkpoint.pt" "$FROM" \
    >> "$OUT/launch.log" 2>&1 || fail "unfold.py failed (launch.log)"
fi
# (a no-op when the binaries are up to date; nice 19, on the run's cores)
if ! taskset -c "$CPUS" nice -n 19 cargo build --release -p lab --bins >> "$OUT/launch.log" 2>&1; then
  fail "cargo build -p lab failed (launch.log)"
fi

run() { # name seed log_std fall_up cpu
  local left=$((END - $(date +%s))) m
  m=${BITE_MIN:-$((left / 60 - 3))}
  if [ "$m" -lt 2 ]; then
    log "$1: no time left"
    return
  fi
  local fall=()
  [ "$4" != 0 ] && fall=(LAB_BITE_FALL_UP="$4")
  log "$1: from round two's pick (round2-a it056000), seed $2, log std $3, fall up $4 (0: the lab's 0.3), $m min on core $5"
  timeout --signal=TERM --kill-after=60 "$left" env LAB_BITE_DRAW=0.2,0.3,0.1,0.1,0.3 "${fall[@]}" \
    taskset -c "$5" nice -n 19 "$PY" train/ppo.py \
    --task bite --mode track --motion clips/walk-16_15.gmcl --share 0.5 \
    --body bodies/city-zombie.gmbd --envs 16 --snapshot-every "$SNAP" --minutes "$m" \
    --eval-every 0 --resume "$FROM" --log-std "$3" --seed "$2" \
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
timeout --signal=TERM --kill-after=30 "$left" "$OUT/launch3.sh" summary "$began" "$ended" \
  > /dev/null 2>&1 &
wait $!
rc=$?
if [ "$rc" != 0 ]; then
  log "summary did not finish ($rc)"
  [ -s "$OUT/summary.txt" ] || echo "Bite round three ($began to $ended): trained; the summary did not finish by $(date -d "@$SUMMARY_BY" '+%H:%M'): run launch.sh summary" > "$OUT/summary.txt"
fi
log "$(head -1 "$OUT/summary.txt")"
log "end"
