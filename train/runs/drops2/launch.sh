#!/bin/bash
# The second drop get-up run (D-186's third addition), at two of the slope walk's weak spots:
#   hang-side     the city zombie's side get-up from the gravity wand's grab: after the drop night
#                 (getup-139_18-drop) the slope walker grabbed, held 1 s and let go was up again
#                 within 15 s in 8 of 15 (play's grab_drop_measured); the lab's drops now hang the
#                 body from its chest first as the grab does (LAB_DROP_HANG), and from those it
#                 stood 14 of 20 (the night's rigid drops 20 of 20)
#   strong-front  the strong zombie's face-down get-up (getup-140_02 on the strong body): on the
#                 slope walk it lands on its front 11 times in 23 shoves and stands 3; from a real
#                 fall onto its front in the lab 2 of 20
#
#   /home/shane/gorymatter-worktrees/dropnight2/train/runs/drops2/launch.sh           the run
#   /home/shane/gorymatter-worktrees/dropnight2/train/runs/drops2/launch.sh summary   the summary again
#   /home/shane/gorymatter-worktrees/dropnight2/train/runs/drops2/launch.sh measure   the measure again
#
# Each resumes from the get-up that ships (its actor in its round's checkpoint, train/unfold.py, in
# from/); 0.6 of its episodes from a real fall, the rest laid in the capture's first frame as it
# trained:
#   hang-side     getup-139_18-drop, seed 3: every fall a hang drop, dropped again until it lies on its
#                 side as the brain judges it (LAB_DROP_LIE, LAB_DROP_LIES)
#   strong-front  the strong zombie's getup-140_02, seed 4: every fall a shove from behind onto its
#                 front (LAB_TOPPLE_FRONT, as the front night trained the city zombie's)
# Two runs, each on a core of its own (DROP_CPUS "8,9"), nice 19, 16 environments, a snapshot every
# 400 iterations, log std -1.6. Training runs DROP_HOURS (6); then the summary (about 40 minutes),
# each run's end and its last 12 snapshots and the get-up that ships, in the lab (20 episodes each):
#   laid     laid in the capture's first frame (keep all but one of what ships)
#   trained  hang-side: hang drops onto the side; strong-front: shoved from behind onto the front
#   other    hang-side: the night's rigid drops onto the side (keep all but two); strong-front:
#            shoved any way (keep all but two)
# The pick of each: most stood from what it trains for, of those that keep; ties by laid. In
# summary.txt and picks.txt (hang-side's, then strong-front's). Then the measure in play (about 30
# minutes, the same cores), with the picks in the brains against the brains as they are:
# grab_drop_measured on the slope walk and on -kerb, getup_lie_measured for the city zombie's three
# walks and for the strong zombie on its two (ZOMBIE_KIND): measure.txt.
# Logs: launch.log, and each run's log; each run's files in its own directory.
#
# Safe from a systemd timer: absolute paths, its environment set here, nothing read from a
# terminal, one at a time (flock), and its children killed with it.
# (Smoke test only: DROP_MIN, DROP_SNAPSHOT and DROP_CPUS shorten or move it.)

set -u
ROOT=/home/shane/gorymatter-worktrees/dropnight2
OUT=$ROOT/train/runs/drops2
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
  LAB_SLOPES LAB_SLOPE_GRADES LAB_SLOPE_STEEP LAB_DROP LAB_DROP_HEIGHTS LAB_DROP_LIE LAB_DROP_LIES LAB_DROP_HANG
cd "$ROOT" || exit 1
mkdir -p "$OUT"

CPUS=${DROP_CPUS:-8,9}
IFS=, read -r -a CPU <<< "$CPUS"
SNAP=${DROP_SNAPSHOT:-400}
HOURS=${DROP_HOURS:-6}
SP=policies/city-zombie-strong
# name, seed, the get-up that ships, its clip, its body, the round's checkpoint
RUNS=(
  "hang-side 3 $P/getup-139_18-drop.gmpl clips/getup-139_18.gmcl bodies/city-zombie.gmbd /home/shane/gorymatter-worktrees/dropnight/train/runs/drops/drop-side/checkpoint.pt"
  "strong-front 4 $SP/getup-140_02.gmpl clips/getup-140_02.gmcl bodies/city-zombie-strong.gmbd /home/shane/gorymatter-worktrees/horde/train/runs/getup-city-zombie-strong-140_02/checkpoint.pt"
)
# a run's knobs: hang-side every fall a hang drop onto the side; strong-front every fall onto the front
knobs() {
  case $1 in
    hang-side) echo "LAB_TOPPLE=0.6 LAB_DROP=1 LAB_DROP_HANG=1 LAB_DROP_LIE=side LAB_DROP_LIES=$LIES" ;;
    strong-front) echo "LAB_TOPPLE=0.6 LAB_TOPPLE_FRONT=1" ;;
  esac
}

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

# check RUN LABEL FILE CPU: laid, trained, other, a line to checks-RUN.tsv
check() {
  local laid trained other
  laid=$(lab "$4" -- "$3" getup | sed -n "$GOT")
  case $1 in
    *side*)
      trained=$(lab "$4" LAB_TOPPLE=1 LAB_DROP=1 LAB_DROP_HANG=1 LAB_DROP_LIE=side LAB_DROP_LIES="$LIES" -- "$3" getup | sed -n "$GOT")
      other=$(lab "$4" LAB_TOPPLE=1 LAB_DROP=1 LAB_DROP_LIE=side LAB_DROP_LIES="$LIES" -- "$3" getup | sed -n "$GOT") ;;
    *)
      trained=$(lab "$4" LAB_TOPPLE=1 LAB_TOPPLE_FRONT=1 -- "$3" getup | sed -n "$GOT")
      other=$(lab "$4" LAB_TOPPLE=1 -- "$3" getup | sed -n "$GOT") ;;
  esac
  printf '%s\t%s\t%s\t%s\t%s\t%s\n' "$1" "$2" "$3" "${laid:--	-}" "${trained:--	-}" \
    "${other:--	-}" >> "$OUT/checks-$1.tsv"
}

# checks for one run: its end and its last 12 snapshots
checks() { # name cpu
  local f r=train/runs/drops2/$1
  : > "$OUT/checks-$1.tsv"
  [ -f "$r/latest.gmpl" ] && check "$1" "end" "$r/latest.gmpl" "$2"
  for f in $(ls "$r"/it*.gmpl 2>/dev/null | sort | tail -12); do
    check "$1" "$(basename "$f" .gmpl)" "$f" "$2"
  done
}

summary() {
  local began=${1:-} ended=${2:-}
  log "summary: checking each run in the lab"
  : > "$OUT/checks-ships-side.tsv"
  : > "$OUT/checks-ships-front.tsv"
  check ships-side getup-139_18-drop "$P/getup-139_18-drop.gmpl" "${CPU[0]}" &
  check ships-front strong-getup-140_02 "$SP/getup-140_02.gmpl" "${CPU[$((1 % ${#CPU[@]}))]}" &
  wait
  checks hang-side "${CPU[0]}" &
  checks strong-front "${CPU[$((1 % ${#CPU[@]}))]}" &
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
        got.append(dict(label=f[1], file=f[2], laid=num(f[3]), laid_s=sec(f[4]), trained=num(f[5]),
                        trained_s=sec(f[6]), other=num(f[7]), other_s=sec(f[8])))
    return got
WORDS = {"hang-side": ("hang drops onto its side", "the night's drops onto its side"),
         "strong-front": ("shoved onto its front", "shoved any way")}
def say(name, r):
    t, o = WORDS[name]
    return (f"laid {r['laid']}/20 in {r['laid_s']:.1f} s, {t} {r['trained']}/20 in "
            f"{r['trained_s']:.1f} s, {o} {r['other']}/20 in {r['other_s']:.1f} s")
lines, picks, table = [], [], []
for name, ships in (("hang-side", "ships-side"), ("strong-front", "ships-front")):
    ship = rows(ships)
    ship = ship[0] if ship else None
    got = rows(name)
    if not got:
        lines.append(f"{name}: nothing trained")
        picks.append("")
        continue
    keep = [r for r in got if ship is None or (r["laid"] >= ship["laid"] - 1 and r["other"] >= ship["other"] - 2)]
    if not keep:
        lines.append(f"{name}: no snapshot kept laid and the other as it ships")
        keep = got
    best = max(keep, key=lambda r: (r["trained"], r["laid"], r["other"]))
    picks.append(best["file"])
    lines.append(f"{name} picked {best['file']} ({best['label']}): {say(name, best)}; as it ships: "
                 + (say(name, ship) if ship else "not checked"))
    table += [f"{name}\t{r['label']}\t{say(name, r)}\t{r['file']}" for r in got]
when = f"{began} to {ended}" if began else "summary made again"
head = f"Drop get-ups, the second run ({when}): " + " || ".join(lines) + ". Lab only, 20 episodes each."
with open(os.path.join(out, "summary.txt"), "w") as fh:
    fh.write(head + "\n\n" + "\n".join(table) + "\n")
with open(os.path.join(out, "picks.txt"), "w") as fh:
    fh.write("".join(f + "\n" for f in picks))
print(head)
PY
}

# ---------------------------------------------------------------- the measure in play

# the brains as they are and with the picks, each in a root of its own (links to the worktree but
# the two brains, and the picks as getup-139_18-hang.gmpl and the strong zombie's getup-140_02-front.gmpl)
measure() {
  local side front T m="$OUT/measure.txt"
  side=$(sed -n 1p "$OUT/picks.txt" 2>/dev/null)
  front=$(sed -n 2p "$OUT/picks.txt" 2>/dev/null)
  T=$(ls -t "$ROOT"/target/release/deps/play-* 2>/dev/null | grep -v '\.d$' | head -1)
  [ -n "$T" ] || { echo "The second drop run's measure: play's tests are not built" > "$m"; return; }
  echo "The second drop run in play ($(date '+%F %H:%M')): the side pick ${side:-none}, the strong zombie's front pick ${front:-none}" > "$m"
  for which in ships picks; do
    local R=$OUT/root-$which
    rm -rf "$R"; mkdir -p "$R/$P" "$R/$SP"
    for e in "$ROOT"/*; do [ "$(basename "$e")" = policies ] || ln -s "$e" "$R/"; done
    for e in "$ROOT"/policies/*; do case "$(basename "$e")" in city-zombie|city-zombie-strong) ;; *) ln -s "$e" "$R/policies/" ;; esac; done
    for d in "$P" "$SP"; do
      for e in "$ROOT/$d"/*; do [ "$(basename "$e")" = brain.toml ] || ln -s "$e" "$R/$d/"; done
      cp "$ROOT/$d/brain.toml" "$R/$d/brain.toml"
    done
    if [ $which = picks ]; then
      [ -n "$side" ] && cp "$side" "$R/$P/getup-139_18-hang.gmpl" && \
        sed -i 's/^getup_side = "getup-139_18-drop"$/getup_side = "getup-139_18-hang"/' "$R/$P/brain.toml"
      [ -n "$front" ] && cp "$front" "$R/$SP/getup-140_02-front.gmpl" && \
        sed -i 's/^getup_front = "getup-140_02"$/getup_front = "getup-140_02-front"/' "$R/$SP/brain.toml"
    fi
    echo "== $which: the city zombie's $(grep -E '^getup_side' "$R/$P/brain.toml"), the strong zombie's $(grep -E '^getup_front' "$R/$SP/brain.toml")" >> "$m"
    for w in walk-104_02-r100-slope walk-104_02-r100-kerb; do
      (cd "$ROOT/crates/play" && env GORYMATTER_ROOT="$R" GRAB_WALK=$w taskset -c "$CPUS" nice -n 19 "$T" \
        --ignored --nocapture --test-threads=1 --exact wand::tests::grab_drop_measured 2>&1 | grep -E '^GRABDROP:') >> "$m"
    done
    (cd "$ROOT/crates/play" && env GORYMATTER_ROOT="$R" MIX_THREADS=2 taskset -c "$CPUS" nice -n 19 "$T" \
      --ignored --nocapture --test-threads=1 --exact tests::stepup::getup_lie_measured 2>&1 | grep -E '^GETUPLIE') >> "$m"
    (cd "$ROOT/crates/play" && env GORYMATTER_ROOT="$R" MIX_THREADS=2 ZOMBIE_KIND=city-zombie-strong \
      GETUP_WALKS=policies/city-zombie/walk-104_02-r100-kerb.gmpl,policies/city-zombie/walk-104_02-r100-slope.gmpl \
      taskset -c "$CPUS" nice -n 19 "$T" --ignored --nocapture --test-threads=1 --exact tests::stepup::getup_lie_measured 2>&1 \
      | grep -E '^GETUPLIE' | sed 's/^GETUPLIE /GETUPLIE strong /') >> "$m"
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
old=$(ls -d "$OUT"/hang-side "$OUT"/strong-front "$OUT"/hang-side.log "$OUT"/strong-front.log "$OUT"/checks-*.tsv "$OUT"/summary.txt "$OUT"/picks.txt "$OUT"/measure.txt 2>/dev/null)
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
  echo "The second drop run ($began to $(date '+%H:%M')): stopped by a signal before the end; see launch.log and the runs' logs." > "$OUT/summary.txt"
  exit 143
}
trap stop TERM INT HUP

fail() {
  log "did not start: $*"
  echo "The second drop run ($began): did not start: $*" > "$OUT/summary.txt"
  exit 1
}

for f in "$PY" clips/getup-139_18.gmcl clips/getup-140_02.gmcl "$P/getup-139_18-drop.gmpl" "$SP/getup-140_02.gmpl" bodies/city-zombie-strong.gmbd; do
  [ -e "$f" ] || fail "$f is missing"
done
mkdir -p "$OUT/from"
for r in "${RUNS[@]}"; do
  set -- $r
  if [ ! -e "$OUT/from/$1.pt" ]; then
    [ -e "$6" ] || fail "$6 is missing"
    taskset -c "$CPUS" nice -n 19 "$PY" train/unfold.py "$3" "$6" "$OUT/from/$1.pt" \
      >> "$OUT/launch.log" 2>&1 || fail "unfold.py $1 failed (launch.log)"
  fi
done
if ! taskset -c "$CPUS" nice -n 19 cargo build --release -p lab --bins >> "$OUT/launch.log" 2>&1; then
  fail "cargo build -p lab failed (launch.log)"
fi

run() { # name seed ships clip body checkpoint cpu
  local left=$((END - $(date +%s))) m
  m=${DROP_MIN:-$((left / 60 - 3))}
  if [ "$m" -lt 2 ]; then
    log "$1: no time left"
    return
  fi
  log "$1: from $3 on $5, seed $2, $(knobs "$1"), $m min on core $7"
  env $(knobs "$1") \
    timeout --signal=TERM --kill-after=60 "$((left + 60))" taskset -c "$7" nice -n 19 "$PY" train/ppo.py \
    --task getup --mode track --motion "$4" --share 0.5 \
    --body "$5" --envs 16 --snapshot-every "$SNAP" --minutes "$m" \
    --resume "$OUT/from/$1.pt" --log-std -1.6 --seed "$2" \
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
  [ -s "$OUT/summary.txt" ] || echo "The second drop run ($began to $ended): trained; the summary did not finish by $(date -d "@$SUMMARY_BY" '+%H:%M'): run launch.sh summary" > "$OUT/summary.txt"
fi
log "$(head -1 "$OUT/summary.txt")"
timeout --signal=TERM --kill-after=30 5400 "$OUT/launch.sh" measure > /dev/null 2>&1 &
wait $!
log "$(head -1 "$OUT/measure.txt" 2>/dev/null)"
log "end"
