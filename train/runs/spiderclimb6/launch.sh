#!/bin/bash
# D-187's fifth addition: the spider over a wall's top onto its roof, learned (the owner, 2026-11-24:
# "let's give a shot to spiders getting on the roof"). Every policy so far and the hand-written move
# over the top reached the deck in 0 of 14 lab walls; the best climb (climb-i it030400, the new legs,
# gripping feet) holds on 24 of 24. Here each episode on a wall with a deck starts at the top
# (LAB_CLIMB_WARM: climb-i takes it up the face to where the move over begins), paid for turning over
# toward the deck and for being on it (LAB_CLIMB_PAY=crest), walls 2 to 6 m, all with decks, 25 s:
#   crest-a  with the hand-written move over the top as its scaffold (LAB_CLIMB_CREST=1)   (core 8)
#   crest-b  without it: the climbing walk at the top, its corrections alone                 (core 9)
# Both from climb-i it030400 (resume-pick.pt, rebuilt by train/runs/spiderclimb3/fromgmpl.py), seed 8,
# share 0.5, 16 environments, nice 19. Start it detached (setsid nohup ... < /dev/null &).
#
#   /home/shane/gorymatter-worktrees/climbnight6/train/runs/spiderclimb6/launch.sh           the run
#   /home/shane/gorymatter-worktrees/climbnight6/train/runs/spiderclimb6/launch.sh summary   the summary again
#
# The summary: each run's end and last 10 snapshots in the lab from the floor (no warm start), 24
# walls from seed 9000 with 35 s episodes (LAB_CLIMB_SECS=35) and each run's own scaffold; climb-i the
# same way as the reference; judged by the decks first, then the honest measure.
# (Smoke test only: CLIMB_MIN, CLIMB_MINUTES, CLIMB_SNAPSHOT, CLIMB_CPUS and CLIMB_ROOT.)

set -u
ROOT=${CLIMB_ROOT:-/home/shane/gorymatter-worktrees/climbnight6}
OUT=$ROOT/train/runs/spiderclimb6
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
  LAB_CLIMB_PAY LAB_CLIMB_TRACE LAB_CLIMB_CHOOSE LAB_CLIMB_STICK LAB_CLIMB_SHEAR \
  LAB_CLIMB_LIE_UP LAB_CLIMB_CREST LAB_CLIMB_CREST_BARE LAB_CLIMB_TOP_HOLD LAB_CLIMB_TRACE_EVERY \
  LAB_CLIMB_WARM LAB_CLIMB_SECS LAB_CLIMB_GRIP LAB_CLIMB_DRAW LAB_CLIMB_LIE_STALL LAB_CREST_LET
cd "$ROOT" || exit 1
mkdir -p "$OUT"

CPUS=${CLIMB_CPUS:-8,9}
IFS=, read -r -a CPU <<< "$CPUS"
SNAP=${CLIMB_SNAPSHOT:-100}
# name, seed, share, what it starts from (a checkpoint), its pay, its knobs (comma-separated)
RESUME=$OUT/resume-pick.pt
FIRST=$OUT/climb-i-pick.gmpl
G_KNOBS=LAB_CLIMB_CREST=1
H_KNOBS=LAB_CLIMB_SECS=35
RUNS=("crest-a 8 0.5 $RESUME crest LAB_CLIMB_CREST=1,LAB_CLIMB_WARM=$FIRST,LAB_CLIMB_HEIGHTS=2,6,LAB_CLIMB_DECK=1" "crest-b 8 0.5 $RESUME crest LAB_CLIMB_WARM=$FIRST,LAB_CLIMB_HEIGHTS=2,6,LAB_CLIMB_DECK=1")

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

# check RUN LABEL FILE CPU [KNOB=V ...]: the lab's summary line for FILE (its pay not set: the
# first night's 20 s episodes and walls; the climb's knobs as given), a line to checks-RUN.tsv: the
# run, the label, the file, the line
check() {
  local line run=$1 label=$2 file=$3 cpu=$4
  shift 4
  line=$(env -i HOME="$HOME" PATH="$PATH" GORYMATTER_ROOT="$ROOT" "$@" \
    taskset -c "$cpu" nice -n 19 "$LAB" spider-climb "$file" "$EPISODES" "$SEED0" 2>&1 | grep '^spider-climb, ')
  echo "$run	$label	$file	$line" >> "$OUT/checks-$run.tsv"
}

# checks for one run: its end and its last 10 snapshots, with its climb's knobs
checks() { # name cpu knob
  local f r=$OUT/$1
  : > "$OUT/checks-$1.tsv"
  [ -f "$r/latest.gmpl" ] && check "$1" "end" "$r/latest.gmpl" "$2" "$3" LAB_CLIMB_SECS=35
  for f in $(ls "$r"/it*.gmpl 2>/dev/null | sort | tail -10); do
    check "$1" "$(basename "$f" .gmpl)" "$f" "$2" "$3" LAB_CLIMB_SECS=35
  done
}

summary() {
  local began=${1:-} ended=${2:-} i=0 r
  log "summary: checking each run in the lab"
  : > "$OUT/checks-ref.tsv"
  : > "$OUT/checks-first.tsv"
  : > "$OUT/checks-first-g.tsv"
  : > "$OUT/checks-first-h.tsv"
  check ref ref ref "${CPU[0]}" LAB_CLIMB_SECS=35 &
  check first first "$FIRST" "${CPU[1]:-${CPU[0]}}" LAB_CLIMB_SECS=35 &
  wait
  check first-g first-g "$FIRST" "${CPU[0]}" "$G_KNOBS" LAB_CLIMB_SECS=35 &
  check first-h first-h "$FIRST" "${CPU[1]:-${CPU[0]}}" "$H_KNOBS" &
  wait
  checks crest-a "${CPU[0]}" "$G_KNOBS" &
  checks crest-b "${CPU[1]:-${CPU[0]}}" "$H_KNOBS" &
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
deck_key = lambda r: (r["deck"], r["held"], r["high"], -r["down"])
for name, what in (("ref", "the hand-written climb alone"),
                   ("first", "climb-i it030400"),
                   ("first-g", "climb-i with the move over the top"),
                   ("first-h", "climb-i plainly")):
    got = rows(name)
    if got:
        lines.append(f"{what}: {say(got[0])}")
for name, k, what in (("crest-a", deck_key, "with the move over the top"), ("crest-b", deck_key, "plainly")):
    got = rows(name)
    if not got:
        lines.append(f"{name}: nothing trained")
        continue
    best = max(got, key=k)
    picks.append(best["file"])
    lines.append(f"{name} picked {best['file']} ({best['label']}, measured {what}): {say(best)}")
    table += [f"{name}\t{r['label']}\t{say(r)}\t{r['file']}" for r in got]
when = f"{began} to {ended}" if began else "summary made again"
head = f"Spider over the top ({when}): " + " || ".join(lines) + f". Lab only, {n} walls from seed 9000."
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
END=$((START + ${CLIMB_MINUTES:-420} * 60))
if [ -n "${CLIMB_DEADLINE:-}" ]; then
  DL=$(date -d "today $CLIMB_DEADLINE" +%s)
  [ "$DL" -le "$START" ] && DL=$(date -d "tomorrow $CLIMB_DEADLINE" +%s)
  [ "$DL" -lt "$END" ] && END=$DL
fi
SUMMARY_BY=$((END + 40 * 60))
began=$(date -d "@$START" '+%F %H:%M')
log "start: training until $(date -d "@$END" '+%F %H:%M'), the summary by $(date -d "@$SUMMARY_BY" '+%H:%M'); cores $CPUS"
# (anything an earlier start left is moved aside, so each run starts from scratch)
old=$(ls -d "$OUT"/crest-a "$OUT"/crest-b "$OUT"/crest-*.log "$OUT"/checks-*.tsv "$OUT"/summary.txt "$OUT"/picks.txt 2>/dev/null)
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

run() { # name seed share from pay knobs cpu
  local left=$((END - $(date +%s))) m from=() knobs=()
  m=${CLIMB_MIN:-$((left / 60 - 3))}
  if [ "$m" -lt 2 ]; then
    log "$1: no time left"
    return
  fi
  [ "$4" != scratch ] && from=(--resume "$4")
  # (the knobs: KNOB=V pairs, comma-separated; a value may itself hold one comma, as LO,HI)
  knobs=($(echo "$6" | sed -E 's/,(LAB_)/ \1/g'))
  log "$1: from $4, seed $2, share $3, pay $5, knobs ${knobs[*]}, $m min on core $7"
  env LAB_CLIMB_PAY=$5 "${knobs[@]}" timeout --signal=TERM --kill-after=60 "$left" taskset -c "$7" nice -n 19 "$PY" train/ppo.py \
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
