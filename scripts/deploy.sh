#!/bin/bash
# Blue-green deploy (D-33; the owner, 2026-11-01): builds the game and makes a release of it (its
# own copy of the files it reads; the lab's replays stay the repo's), starts it beside the one
# running, and once it answers makes it current. New joiners go to it; players on the old one
# are told a new build is up and switch when they like (N). The old one stops itself a minute
# after its last player leaves; one two builds behind is stopped here, its players sent on.
#   scripts/deploy.sh            build, release, switch
#   scripts/deploy.sh --no-build release what target/release/play already is
set -euo pipefail
cd "$(dirname "$0")/.."
STATE=${GORYMATTER_STATE:-$HOME/.local/share/gorymatter}
# (units named PREFIX-BUILD: a trial in a folder of its own takes a prefix of its own)
PREFIX=${GORYMATTER_PREFIX:-gorymatter}
PORTS=${GORYMATTER_PORTS:-8100-8149}
mkdir -p "$STATE/releases"
[ "${1:-}" = "--no-build" ] || cargo build --release -p play -p router
# the lab's wiki (D-73), made from the repo as it stands: demo/wiki/data.json, which every
# release serves at /lab/ (their demo is this one, linked below); a wiki that fails to make
# leaves the last one up and the deploy goes on
[ "${1:-}" = "--no-build" ] || cargo run --release -q -p lab --bin wiki \
  || echo "deploy: the wiki was not remade; /lab/ shows the last one" >&2
dirty=""
git diff --quiet HEAD -- crates vehicles policies clips bodies || dirty="-dirty"
BUILD="$(date +%Y%m%d-%H%M%S)-$(git rev-parse --short HEAD)$dirty"
R="$STATE/releases/$BUILD"
mkdir -p "$R/target/release" "$R/crates/play"
cp target/release/play "$R/target/release/play"
cp -r crates/play/web "$R/crates/play/web"
cp -r vehicles policies clips bodies "$R/"
ln -s "$PWD/demo" "$R/demo"
# a port nothing listens on
PORT=""
for p in $(seq "${PORTS%-*}" "${PORTS#*-}"); do
  if ! (exec 3<>"/dev/tcp/127.0.0.1/$p") 2>/dev/null; then PORT=$p; break; fi
done
[ -n "$PORT" ] || { echo "deploy: no free port in $PORTS" >&2; exit 1; }
UNIT="$PREFIX-$BUILD"
GORYMATTER_STATE="$STATE" GORYMATTER_PREFIX="$PREFIX" scripts/release-start.sh "$BUILD" "$PORT"
echo "deploy: $BUILD starting on $PORT"
# ready when it answers (its world built, listening): up to three minutes
ready=""
for _ in $(seq 180); do
  if curl -fs -o /dev/null "http://127.0.0.1:$PORT/hub" 2>/dev/null; then ready=1; break; fi
  if ! systemctl --user is-active --quiet "$UNIT"; then break; fi
  read -r -t 1 < /dev/zero || true
done
if [ -z "$ready" ]; then
  echo "deploy: $BUILD did not come up; the current build stays" >&2
  journalctl --user -u "$UNIT" -n 20 --no-pager >&2 || true
  systemctl --user stop "$UNIT" 2>/dev/null || true
  rm -rf "$R"
  exit 1
fi
# the current one becomes the previous; the new one current (each written whole)
if [ -f "$STATE/current" ]; then cp "$STATE/current" "$STATE/previous.new" && mv "$STATE/previous.new" "$STATE/previous"; fi
echo "$PORT $BUILD" > "$STATE/current.new" && mv "$STATE/current.new" "$STATE/current"
echo "deploy: $BUILD is current on $PORT"
# a release two builds behind still running is stopped (its players are sent to this one)
KEEP=" $BUILD $(awk '{print $2}' "$STATE/previous" 2>/dev/null || true) "
for u in $(systemctl --user list-units --plain --no-legend --all "$PREFIX-*.service" | awk '{print $1}'); do
  b=${u#"$PREFIX"-}; b=${b%.service}
  # (releases only: their names begin with the date; the router's own unit is never one)
  case "$b" in [0-9][0-9][0-9][0-9][0-9][0-9][0-9][0-9]-*) ;; *) continue ;; esac
  case "$KEEP" in *" $b "*) ;; *) echo "deploy: stopping $b, two builds behind"; systemctl --user stop "$u" || true ;; esac
done
# the release folders: the newest five kept, and whatever is current or previous
ls -1d "$STATE"/releases/*/ 2>/dev/null | head -n -5 | while read -r d; do
  b=$(basename "$d"); case "$KEEP" in *" $b "*) ;; *) rm -rf "$d" ;; esac
done
