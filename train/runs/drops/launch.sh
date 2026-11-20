#!/bin/bash
# The city zombie's get-ups from the side and from the front, trained on drops (D-186's addition).
# A zombie the gravity wand held limp by its chest and let go, on the 104_02 walk trained on slopes,
# hangs straight and lands square on its side the same way nearly every time; the brain hands that
# to the side get-up (139_18), whose capture starts rolled well onto the back, and it fails there:
# up again within 15 s in 5 of 15 drops (play's grab_drop_measured) against 11 of 15 on the walk
# before. Forced, the back's got up in 7 and the front's in 8.
#
#   /home/shane/gorymatter-worktrees/dropnight/train/runs/drops/launch.sh           the run
#   /home/shane/gorymatter-worktrees/dropnight/train/runs/drops/launch.sh summary   the summary again
#   /home/shane/gorymatter-worktrees/dropnight/train/runs/drops/launch.sh measure   the measure again
#
# Each run resumes from the get-up that ships (its actor in its round's checkpoint, train/unfold.py,
# in from/). A share of its episodes start from a real fall (LAB_TOPPLE), and of those the share
# dropped (LAB_DROP: standing, motors off, lifted 1.0 to 1.4 m clear, drifting and turning a little,
# let fall), dropped again until the body lies as the brain would hand this get-up (LAB_DROP_LIE
# with LAB_DROP_LIES, the three get-ups' starting lies); the rest laid in the capture's first frame
# as it trained, so it keeps the capture's start:
#   side   getup-139_18, seed 1: 0.6 of its episodes from a fall, all of them drops onto the side
#   front  getup-140_02, seed 2: 0.6 from a fall, half of them drops onto the front, the rest shoved
#          from behind onto it (LAB_TOPPLE_FRONT, as the front night trained)
# Two runs, each on a core of its own (taskset, DROP_CPUS "8,9"), nice 19, the trainer on the CPU,
# 16 environments, a snapshot every 400 iterations, at the exploration the front night resumed at
# (the log of its std -1.6). Training runs DROP_HOURS (6); then the summary (about 40 minutes):
# each run's end and its last 12 snapshots, and the get-up that ships, in the lab (`lab policy FILE
# getup`, 20 episodes each):
#   laid     laid in the capture's first frame (keep all but one of what ships)
#   drop     dropped, lying as the brain hands it this get-up (what the run trains for)
#   fell     side: shoved any way; front: shoved from behind onto the front (keep all but two)
#   walk     front only, as the front night: the walk on its feet 10 s after it (keep what ships)
# The pick of each run: most stood from a drop, of those that keep; ties by laid, then fell. In
# summary.txt (its first line the summary) and picks.txt (side's, then front's). Then the measure
# in play (about 30 minutes, on the same cores): grab_drop_measured (15 drops) and
# getup_lie_measured (each of the town's two walks shoved from 12 ways at 150 and 250 N·s), with the
# picks in the brain against the brain as it is: measure.txt.
# Logs: launch.log, and each run's drop-*.log; each run's files in drop-*/.
#
# Safe from a systemd timer: absolute paths, its environment set here, nothing read from a
# terminal, one at a time (flock), and its children killed with it.
# (Smoke test only: DROP_MIN, DROP_SNAPSHOT and DROP_CPUS shorten or move it.)

set -u
ROOT=/home/shane/gorymatter-worktrees/dropnight
OUT=$ROOT/train/runs/drops
PY=/home/shane/Desktop/gorymatter/train/.venv/bin/python
LAB=$ROOT/target/release/lab
P=policies/city-zombie
# (the starting lies of the back's, the front's and the side's get-ups the brain has, as
# gmat::brain::starting_lie reads them, to two places)
LIES="0.11,0.04,0.99,0.64,-0.11,0.76,-0.22,-0.07,-0.97,-0.58,-0.04,-0.81,-0.62,0.12,0.78,-0.95,-0.03,0.31"

export HOME=/home/shane
export PATH=/home/shane/.cargo/bin:/usr/local/bin:/usr/bin:/bin
export GORYMATTER_ROOT=$ROOT
export OMP_NUM_THREADS=1 MKL_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 CUDA_VISIBLE_DEVICES=
export CARGO_BUILD_JOBS=2
unset LAB_KERBS LAB_KERB_HEIGHTS LAB_STEP_HEIGHTS LAB_STEP_FRONT LAB_FROM LAB_FROM_SHARE \
  LAB_FROM_FLOOR LAB_FROM_FLOOR_SHARE LAB_JOBS LAB_RSI LAB_TOPPLE LAB_TOPPLE_FRONT LAB_RATE \
  LAB_CLIP LAB_BODY LAB_SHARE LAB_SHOVE_RAMP LAB_TRACE LAB_EDGE LAB_EDGE_HEIGHTS LAB_EDGE_BACK \
  LAB_SLOPES LAB_SLOPE_GRADES LAB_SLOPE_STEEP LAB_DROP LAB_DROP_HEIGHTS LAB_DROP_LIE LAB_DROP_LIES
cd "$ROOT" || exit 1
mkdir -p "$OUT"

CPUS=${DROP_CPUS:-8,9}
IFS=, read -r -a CPU <<< "$CPUS"
SNAP=${DROP_SNAPSHOT:-400}
HOURS=${DROP_HOURS:-6}
BACK=$P/getup-140_08-edge.gmpl
WALK=$P/walk-16_15-kerb.gmpl
# name, seed, the get-up that ships, its clip, the round's checkpoint, the share from a fall, the
# share of those dropped, the way a drop must lie, the share of the shoved ones onto the front
RUNS=(
  "drop-side 1 getup-139_18 clips/getup-139_18.gmcl /home/shane/Desktop/gorymatter/train/runs/getup-city-zombie-139_18/checkpoint.pt 0.6 1 side 0"
  "drop-front 2 getup-140_02 clips/getup-140_02.gmcl /home/shane/gorymatter-worktrees/getup2/train/runs/front/from/getup-140_02.pt 0.6 0.5 front 1"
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

GOT='s/^getup, 20 fresh episodes from the floor: \([0-9]*\) of 20 got to their feet, mean \([0-9.]*\) s to stand.*/\1\t\2/p'

# check RUN LABEL FILE CPU WAY: laid, drop, fell, walk, a line to checks-RUN.tsv
check() {
  local laid drop fell walk front=0
  [ "$5" = front ] && front=1
  laid=$(lab "$4" -- "$3" getup | sed -n "$GOT")
  drop=$(lab "$4" LAB_TOPPLE=1 LAB_DROP=1 LAB_DROP_LIE="$5" LAB_DROP_LIES="$LIES" -- "$3" getup | sed -n "$GOT")
  fell=$(lab "$4" LAB_TOPPLE=1 LAB_TOPPLE_FRONT=$front -- "$3" getup | sed -n "$GOT")
  walk=-
  if [ "$5" = front ]; then
    walk=$(lab "$4" LAB_FROM_FLOOR="$BACK,$3" LAB_FROM_FLOOR_SHARE=1 LAB_TOPPLE_FRONT=1 -- "$WALK" walk \
      | sed -n 's/^walk, 20 fresh episodes: \([0-9]*\) of 20 stayed up the full 10 s.*/\1/p')
  fi
  printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$1" "$2" "$3" "${laid:--	-}" "${drop:--	-}" \
    "${fell:--	-}" "${walk:--}" >> "$OUT/checks-$1.tsv"
}

# checks for one run: its end and its last 12 snapshots
checks() { # name cpu way
  local f r=train/runs/drops/$1
  : > "$OUT/checks-$1.tsv"
  [ -f "$r/latest.gmpl" ] && check "$1" "end" "$r/latest.gmpl" "$2" "$3"
  for f in $(ls "$r"/it*.gmpl 2>/dev/null | sort | tail -12); do
    check "$1" "$(basename "$f" .gmpl)" "$f" "$2" "$3"
  done
}

summary() {
  local began=${1:-} ended=${2:-}
  log "summary: checking each run in the lab"
  : > "$OUT/checks-ships-side.tsv"
  : > "$OUT/checks-ships-front.tsv"
  check ships-side getup-139_18 "$P/getup-139_18.gmpl" "${CPU[0]}" side &
  check ships-front getup-140_02 "$P/getup-140_02.gmpl" "${CPU[$((1 % ${#CPU[@]}))]}" front &
  wait
  checks drop-side "${CPU[0]}" side &
  checks drop-front "${CPU[$((1 % ${#CPU[@]}))]}" front &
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
        got.append(dict(label=f[1], file=f[2], laid=num(f[3]), laid_s=sec(f[4]), drop=num(f[5]),
                        drop_s=sec(f[6]), fell=num(f[7]), fell_s=sec(f[8]), walk=f[9]))
    return got
def say(r):
    w = "" if r["walk"] in ("-", "") else f", the walk on its feet after it {r['walk']}/20"
    return (f"laid {r['laid']}/20 in {r['laid_s']:.1f} s, dropped {r['drop']}/20 in "
            f"{r['drop_s']:.1f} s, from a shove {r['fell']}/20 in {r['fell_s']:.1f} s{w}")
lines, picks, table = [], [], []
for name, way in (("drop-side", "side"), ("drop-front", "front")):
    ship = rows(f"ships-{way}")
    ship = ship[0] if ship else None
    got = rows(name)
    if not got:
        lines.append(f"{name}: nothing trained")
        picks.append("")
        continue
    def keeps(r):
        if ship is None:
            return True
        ok = r["laid"] >= ship["laid"] - 1 and r["fell"] >= ship["fell"] - 2
        if way == "front" and ship["walk"].isdigit():
            ok = ok and r["walk"].isdigit() and int(r["walk"]) >= int(ship["walk"])
        return ok
    keep = [r for r in got if keeps(r)]
    if not keep:
        lines.append(f"{name}: no snapshot kept laid, the shove and the walk as it ships")
        keep = got
    best = max(keep, key=lambda r: (r["drop"], r["laid"], r["fell"]))
    picks.append(best["file"])
    lines.append(f"{name} picked {best['file']} ({best['label']}): {say(best)}; as it ships: "
                 + (say(ship) if ship else "not checked"))
    table += [f"{name}\t{r['label']}\t{say(r)}\t{r['file']}" for r in got]
when = f"{began} to {ended}" if began else "summary made again"
head = f"Drop get-ups ({when}): " + " || ".join(lines) + ". Lab only, 20 episodes each."
with open(os.path.join(out, "summary.txt"), "w") as fh:
    fh.write(head + "\n\n" + "\n".join(table) + "\n")
with open(os.path.join(out, "picks.txt"), "w") as fh:
    fh.write("".join(f + "\n" for f in picks))
print(head)
PY
}

# ---------------------------------------------------------------- the measure in play

# the brain as it is and with the picks, each in a root of its own (links to the worktree but the
# city zombie's brain, and the picks as getup-139_18-drop.gmpl and getup-140_02-drop.gmpl)
measure() {
  local side front T m="$OUT/measure.txt"
  side=$(sed -n 1p "$OUT/picks.txt" 2>/dev/null)
  front=$(sed -n 2p "$OUT/picks.txt" 2>/dev/null)
  T=$(ls -t "$ROOT"/target/release/deps/play-* 2>/dev/null | grep -v '\.d$' | head -1)
  [ -n "$T" ] || { echo "Drop get-ups' measure: play's tests are not built" > "$m"; return; }
  echo "Drop get-ups in play ($(date '+%F %H:%M')): the side pick ${side:-none}, the front pick ${front:-none}" > "$m"
  for which in ships picks; do
    local R=$OUT/root-$which
    rm -rf "$R"; mkdir -p "$R/policies/city-zombie"
    for e in "$ROOT"/*; do [ "$(basename "$e")" = policies ] || ln -s "$e" "$R/"; done
    for e in "$ROOT"/policies/*; do [ "$(basename "$e")" = city-zombie ] || ln -s "$e" "$R/policies/"; done
    for e in "$ROOT"/policies/city-zombie/*; do [ "$(basename "$e")" = brain.toml ] || ln -s "$e" "$R/policies/city-zombie/"; done
    cp "$ROOT/$P/brain.toml" "$R/$P/brain.toml"
    if [ $which = picks ]; then
      [ -n "$side" ] && cp "$side" "$R/$P/getup-139_18-drop.gmpl" && \
        sed -i 's/^getup_side = "getup-139_18"$/getup_side = "getup-139_18-drop"/' "$R/$P/brain.toml"
      [ -n "$front" ] && cp "$front" "$R/$P/getup-140_02-drop.gmpl" && \
        sed -i 's/^getup_front = "getup-140_02"$/getup_front = "getup-140_02-drop"/' "$R/$P/brain.toml"
    fi
    echo "== $which: $(grep -E '^getup_(side|front)' "$R/$P/brain.toml" | tr '\n' ' ')" >> "$m"
    (cd "$ROOT/crates/play" && env GORYMATTER_ROOT="$R" MIX_THREADS=2 taskset -c "$CPUS" nice -n 19 "$T" \
      --ignored --nocapture --test-threads=1 --exact wand::tests::grab_drop_measured \
      tests::stepup::getup_lie_measured 2>&1 | grep -E '^GRABDROP:|^GETUPLIE') >> "$m"
  done
  log "measure done: $m"
}

if [ "${1:-}" = summary ]; then
  summary "${2:-}" "${3:-}"
  exit 0
fi
if [ "${1:-}" = measure ]; then
  measure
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
[ -n "${DROP_MIN:-}" ] && END=$((START + DROP_MIN * 60 + 120))
SUMMARY_BY=$((END + 45 * 60))
began=$(date -d "@$START" '+%F %H:%M')
log "start: training until $(date -d "@$END" '+%F %H:%M'), the summary by $(date -d "@$SUMMARY_BY" '+%H:%M'); cores $CPUS"
old=$(ls -d "$OUT"/drop-* "$OUT"/checks-*.tsv "$OUT"/summary.txt "$OUT"/picks.txt "$OUT"/measure.txt 2>/dev/null)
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
  echo "Drop get-ups ($began to $(date '+%H:%M')): stopped by a signal before the end; see launch.log and the runs' logs." > "$OUT/summary.txt"
  exit 143
}
trap stop TERM INT HUP

fail() {
  log "did not start: $*"
  echo "Drop get-ups ($began): did not start: $*" > "$OUT/summary.txt"
  exit 1
}

for f in "$PY" clips/getup-139_18.gmcl clips/getup-140_02.gmcl "$P/getup-139_18.gmpl" "$P/getup-140_02.gmpl" "$BACK" "$WALK"; do
  [ -e "$f" ] || fail "$f is missing"
done
mkdir -p "$OUT/from"
for r in "${RUNS[@]}"; do
  set -- $r
  if [ ! -e "$OUT/from/$3.pt" ]; then
    [ -e "$5" ] || fail "$5 is missing"
    if [ "$3" = getup-140_02 ]; then
      # (already the shipped actor in its round's checkpoint: the front night's, D-179's addition)
      cp "$5" "$OUT/from/$3.pt" || fail "copying $5 failed"
    else
      taskset -c "$CPUS" nice -n 19 "$PY" train/unfold.py "$P/$3.gmpl" "$5" "$OUT/from/$3.pt" \
        >> "$OUT/launch.log" 2>&1 || fail "unfold.py $3 failed (launch.log)"
    fi
  fi
done
if ! taskset -c "$CPUS" nice -n 19 cargo build --release -p lab --bins >> "$OUT/launch.log" 2>&1; then
  fail "cargo build -p lab failed (launch.log)"
fi

run() { # name seed ships clip checkpoint topple drop lie front cpu
  local left=$((END - $(date +%s))) m
  m=${DROP_MIN:-$((left / 60 - 3))}
  if [ "$m" -lt 2 ]; then
    log "$1: no time left"
    return
  fi
  log "$1: from $3, seed $2, $6 from a fall, $7 of those dropped onto the $8, $m min on core ${10}"
  env LAB_TOPPLE="$6" LAB_DROP="$7" LAB_DROP_LIE="$8" LAB_DROP_LIES="$LIES" LAB_TOPPLE_FRONT="$9" \
    timeout --signal=TERM --kill-after=60 "$((left + 60))" taskset -c "${10}" nice -n 19 "$PY" train/ppo.py \
    --task getup --mode track --motion "$4" --share 0.5 \
    --body bodies/city-zombie.gmbd --envs 16 --snapshot-every "$SNAP" --minutes "$m" \
    --resume "$OUT/from/$3.pt" --log-std -1.6 --seed "$2" \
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
  [ -s "$OUT/summary.txt" ] || echo "Drop get-ups ($began to $ended): trained; the summary did not finish by $(date -d "@$SUMMARY_BY" '+%H:%M'): run launch.sh summary" > "$OUT/summary.txt"
fi
log "$(head -1 "$OUT/summary.txt")"
timeout --signal=TERM --kill-after=30 5400 "$OUT/launch.sh" measure > /dev/null 2>&1 &
wait $!
log "$(head -1 "$OUT/measure.txt" 2>/dev/null)"
log "end"
