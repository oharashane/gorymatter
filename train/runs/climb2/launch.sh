#!/bin/bash
# D-108: a step-up skill for the city zombie, learned from a capture of a person stepping up,
# overnight.
#
#   /home/shane/Desktop/gorymatter-climb2/train/runs/climb2/launch.sh           the night's run
#   /home/shane/Desktop/gorymatter-climb2/train/runs/climb2/launch.sh summary   the summary again
#
# The clip is CMU 88_02 from 23.3 to 25.5 s (clips/stepup-88_02.gmcl): from a stand, three
# quick steps, the right foot up onto a platform about 0.63 m high, a push, the left up beside
# it, standing on top. A separate skill, not the walk: the climb task in track mode (a step
# across the way, paid for getting both feet up on it upright, then for standing there, and
# for staying near the clip), on the city zombie's body, from scratch.
# Four runs, each on a core of its own (taskset, CLIMB_CPUS "8,9,10,11"), nice 19, the
# trainer on the CPU, 16 environments, a snapshot every 200 iterations:
#   stepup-s05       the clip at full amplitude from its first frame (warm 0), share 0.5
#   stepup-s10       the same, share 1.0
#   stepup-warm-s05  the clip scaled in over its first second as every gait is, share 0.5
#   stepup-warm-s10  the same, share 1.0
# Round 1 (47% of the time to the deadline): fresh episodes, the body standing, the step
# 0.3 to 0.6 m high (LAB_STEP_HEIGHTS), its face 1.2 to 2.0 m ahead (LAB_STEP_FRONT), 6 m
# across and 10 m deep. Round 2 (the rest), resumed from round 1's end: the step 0.25 to
# 0.6 m, and half the episodes handed over from one of the town's two walks (LAB_FROM), which
# walks the body up from farther off and hands over at 1.2 to 2.0 m from the step, as the
# brain's walk would hand over to the step-up when it sees a step ahead.
# Training stops by the deadline (07:40, or 7 h 40 min after the start if sooner;
# CLIMB_DEADLINE=HH:MM), each round by its own clock with a timeout behind it. Then the
# summary, by 07:55: each run's round ends and round 2's last 6 snapshots in the lab
# (`lab policy FILE climb`, 20 episodes: the step 0.25, 0.4 and 0.5 m high, 1.6 m ahead;
# fresh, and handed over from each town walk), and the two walks as they ship on the same
# steps, for the comparison; the pick of each run (most often both feet up and still up at
# 10 s) in summary.txt (its first line is the summary) and picks.txt (measure.sh's).
# Logs: launch.log, and each round's stepup-*.log; each round's files in stepup-*/.
#
# Safe from a systemd timer or cron: absolute paths, its environment set here, nothing read
# from a terminal, one at a time (flock), and its children killed with it.
# (Smoke test only: CLIMB_ROUND1_MIN, CLIMB_ROUND2_MIN and CLIMB_SNAPSHOT shorten it.)

set -u
ROOT=/home/shane/Desktop/gorymatter-climb2
OUT=$ROOT/train/runs/climb2
PY=/home/shane/Desktop/gorymatter/train/.venv/bin/python
LAB=$ROOT/target/release/lab
P=policies/city-zombie
WALKS="$P/walk-16_15-kerb.gmpl $P/walk-104_02-r100-kerb.gmpl"

export HOME=/home/shane
export PATH=/home/shane/.cargo/bin:/usr/local/bin:/usr/bin:/bin
export GORYMATTER_ROOT=$ROOT
export OMP_NUM_THREADS=1 MKL_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 CUDA_VISIBLE_DEVICES=
export CARGO_BUILD_JOBS=3
unset LAB_KERBS LAB_KERB_HEIGHTS LAB_STEP_HEIGHTS LAB_STEP_FRONT LAB_FROM LAB_FROM_SHARE \
  LAB_FROM_FLOOR LAB_FROM_FLOOR_SHARE LAB_JOBS LAB_RSI LAB_TOPPLE LAB_RATE LAB_CLIP LAB_BODY \
  LAB_SHARE LAB_SHOVE_RAMP LAB_TRACE
cd "$ROOT" || exit 1
mkdir -p "$OUT"

CPUS=${CLIMB_CPUS:-8,9,10,11}
IFS=, read -r -a CPU <<< "$CPUS"
SNAP=${CLIMB_SNAPSHOT:-200}
# name, clip, correction share
RUNS=("stepup-s05 clips/stepup-88_02.gmcl 0.5"
  "stepup-s10 clips/stepup-88_02.gmcl 1.0"
  "stepup-warm-s05 clips/stepup-88_02-warm.gmcl 0.5"
  "stepup-warm-s10 clips/stepup-88_02-warm.gmcl 1.0")
HEIGHTS="0.25 0.4 0.5"
FRONT=1.6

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

# check NAME LABEL FILE CPU: the policy on the step at each height, fresh and handed over
# from each town walk (a walk as it ships: fresh only), a line each to checks-NAME.tsv
check() {
  local h out start from up on
  for h in $HEIGHTS; do
    for start in fresh $WALKS; do
      from=()
      if [ "$start" != fresh ]; then
        [[ "$2" == ships* ]] && continue
        from=(LAB_FROM="$start" LAB_FROM_SHARE=1)
      fi
      out=$(env -i HOME="$HOME" PATH="$PATH" GORYMATTER_ROOT="$ROOT" LAB_STEP_HEIGHTS="$h,$h" \
        LAB_STEP_FRONT="$FRONT,$FRONT" "${from[@]}" taskset -c "$4" nice -n 19 "$LAB" policy "$3" \
        climb 2>&1)
      on=$(sed -n 's/^climb, 20 fresh episodes: climbed \([0-9]*\) of 20.*/\1/p' <<< "$out")
      up=$(sed -n 's/^the step .*still up at 10 s in \([0-9]*\) of 20$/\1/p' <<< "$out")
      printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$1" "$2" "$3" "$h" "$(basename "$start" .gmpl)" \
        "${on:--}" "${up:--}" >> "$OUT/checks-$1.tsv"
    done
  done
}

# checks for one run: each round's end and round 2's last 6 snapshots
checks() { # name cpu
  local f r1=train/runs/climb2/$1 r2=train/runs/climb2/$1-ho
  : > "$OUT/checks-$1.tsv"
  [ -f "$r1/latest.gmpl" ] && check "$1" "round 1 end" "$r1/latest.gmpl" "$2"
  [ -f "$r2/latest.gmpl" ] && check "$1" "round 2 end" "$r2/latest.gmpl" "$2"
  for f in $(ls "$r2"/it*.gmpl 2>/dev/null | sort | tail -6); do
    check "$1" "round 2 $(basename "$f" .gmpl)" "$f" "$2"
  done
}

summary() {
  local began=${1:-} ended=${2:-} i=0 r w
  log "summary: checking each run in the lab"
  : > "$OUT/checks-ships.tsv"
  for r in "${RUNS[@]}"; do
    set -- $r
    checks "$1" "${CPU[$i]}" &
    i=$((i + 1))
  done
  wait
  for w in $WALKS; do
    check ships "ships $(basename "$w" .gmpl)" "$w" "${CPU[0]}"
  done
  python3 - "$OUT" "$began" "$ended" $HEIGHTS -- $(for r in "${RUNS[@]}"; do echo "${r%% *}"; done) <<'PY'
import os, sys
args = sys.argv[1:]
out, began, ended = args[:3]
cut = args.index("--")
H, names = args[3:cut], args[cut + 1:]
def rows(name):
    got = {}
    path = os.path.join(out, f"checks-{name}.tsv")
    for line in open(path) if os.path.exists(path) else []:
        run, label, f, h, start, on, up = line.rstrip("\n").split("\t")
        num = lambda s: int(s) if s.isdigit() else 0
        got.setdefault((label, f), {})[(h, start)] = (num(on), num(up))
    return got
def say(r, starts):
    parts = []
    for s in starts:
        parts.append(f"{s}: " + "/".join(f"{r.get((h, s), (0, 0))[1]}" for h in H))
    return "; ".join(parts)
starts = ["fresh", "walk-16_15-kerb", "walk-104_02-r100-kerb"]
lines, picks, table = [], [], []
for name in names:
    got = rows(name)
    if not got:
        lines.append(f"{name}: nothing trained")
        continue
    score = lambda item: (sum(v[1] for v in item[1].values()), sum(v[0] for v in item[1].values()))
    (label, f), r = max(got.items(), key=score)
    picks.append((score(((label, f), r)), f))
    lines.append(f"{name} picked {f} ({label}): both feet up and still up at 10 s, of 20, on steps of "
                 f"{'/'.join(H)} m, {say(r, starts)}")
    for (label, f), r in got.items():
        table.append(f"{name}\t{label}\t" + "\t".join(
            f"{r.get((h, s), ('-', '-'))[0]}\t{r.get((h, s), ('-', '-'))[1]}" for s in starts for h in H) + f"\t{f}")
ships = rows("ships")
base = "; ".join(f"{label[6:]} {say(r, ['fresh'])[7:]}" for (label, f), r in ships.items())
when = f"{began} to {ended}" if began else "summary made again"
head = (f"D-108 step-up ({when}): " + " || ".join(lines)
        + f" || the walks as they ship, fresh: {base}. Lab only; the step 1.6 m ahead at the start.")
with open(os.path.join(out, "summary.txt"), "w") as fh:
    fh.write(head + "\n\n")
    fh.write("run\tpolicy\t" + "\t".join(f"{s} {h} m: climbed\t{s} {h} m: and up at 10 s" for s in starts for h in H) + "\tfile\n")
    fh.write("\n".join(table) + "\n")
with open(os.path.join(out, "picks.txt"), "w") as fh:
    fh.write("".join(f + "\n" for _, f in sorted(picks, reverse=True)))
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
log "start: training until $(date -d "@$END" '+%F %H:%M'), the summary by $(date -d "@$SUMMARY_BY" '+%H:%M'); cores $CPUS"
# (anything an earlier start left is moved aside, so each round starts from where it should
# and its log.csv is its own)
old=$(ls -d "$OUT"/stepup-* "$OUT"/checks-*.tsv "$OUT"/summary.txt "$OUT"/picks.txt 2>/dev/null)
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
  echo "D-108 step-up ($began to $(date '+%H:%M')): stopped by a signal before the end; see launch.log and the rounds' logs." > "$OUT/summary.txt"
  exit 143
}
trap stop TERM INT HUP

fail() {
  log "did not start: $*"
  echo "D-108 step-up ($began): did not start: $*" > "$OUT/summary.txt"
  exit 1
}

for f in "$PY" clips/stepup-88_02.gmcl clips/stepup-88_02-warm.gmcl $WALKS \
  "$P/getup-140_08.gmpl"; do
  [ -e "$f" ] || fail "$f is missing"
done
# (a no-op when the binaries are up to date; nice 19, on the run's cores)
if ! taskset -c "$CPUS" nice -n 19 cargo build --release -p lab --bins >> "$OUT/launch.log" 2>&1; then
  fail "cargo build -p lab failed (launch.log)"
fi

# train CPU CLIP SHARE RUN MINUTES [RESUME]: one round, its knobs in the environment
train() {
  local left=$((END - $(date +%s))) resume=()
  if [ "$left" -lt 120 ]; then
    log "$4: no time left"
    return 1
  fi
  [ -n "${6:-}" ] && resume=(--resume "$6" --log-std -1.2)
  timeout --signal=TERM --kill-after=60 "$left" taskset -c "$1" nice -n 19 "$PY" train/ppo.py \
    --task climb --mode track --motion "$2" --share "$3" --body bodies/city-zombie.gmbd \
    --envs 16 --snapshot-every "$SNAP" --minutes "$5" "${resume[@]}" \
    --run "$OUT/$4" >> "$OUT/$4.log" 2>&1
}

# minutes from now to the deadline, less a margin for a round's end (its 40 lab episodes)
minutes_left() { echo $(((END - $(date +%s)) / 60 - 3)); }

run() { # name clip share cpu
  local r1=$1 r2=$1-ho m1 m2 rc from=()
  m1=${CLIMB_ROUND1_MIN:-$(((END - START) * 47 / 100 / 60))}
  log "$1: round 1, fresh steps, $m1 min on core $4"
  (
    export LAB_STEP_HEIGHTS=0.3,0.6 LAB_STEP_FRONT=1.2,2.0
    train "$4" "$2" "$3" "$r1" "$m1"
  )
  rc=$?
  log "$1: round 1 ended ($rc): $(grep '^done:' "$OUT/$r1.log" | tail -1)"
  if [ ! -f "$OUT/$r1/checkpoint.pt" ]; then
    log "$1: no checkpoint from round 1; round 2 not run"
    return
  fi
  m2=${CLIMB_ROUND2_MIN:-$(minutes_left)}
  log "$1: round 2, half handed over from the town's walks, $m2 min on core $4"
  (
    export LAB_STEP_HEIGHTS=0.25,0.6 LAB_STEP_FRONT=1.2,2.0
    export LAB_FROM=${WALKS// /,} LAB_FROM_SHARE=0.5
    train "$4" "$2" "$3" "$r2" "$m2" "$OUT/$r1/checkpoint.pt"
  )
  rc=$?
  log "$1: round 2 ended ($rc): $(grep '^done:' "$OUT/$r2.log" | tail -1)"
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
  [ -s "$OUT/summary.txt" ] || echo "D-108 step-up ($began to $ended): trained; the summary did not finish by $(date -d "@$SUMMARY_BY" '+%H:%M'): run launch.sh summary" > "$OUT/summary.txt"
fi
log "$(head -1 "$OUT/summary.txt")"
log "end"
