#!/bin/bash
# Blue-green deploy (D-33; the owner, 2026-11-01): builds the game and makes a release of it (its
# own copy of the files it reads; the lab's replays stay the repo's), starts it beside the one
# running, and once it answers makes it current. New joiners go to it; players on the old one
# are told a new build is up and switch when they like (N). The old one stops itself a minute
# after its last player leaves; one two builds behind is stopped here, its players sent on.
#   scripts/deploy.sh            build, release, switch, on dev (the tailnet's 8091, D-122)
#   scripts/deploy.sh --stable   the same on stable (gorymatter.com and the tailnet's 8090), only
#                                once the owner has played the build on dev and said yes
#   scripts/deploy.sh --no-build release what target/release/play already is
set -euo pipefail
cd "$(dirname "$0")/.."
# Stable and dev (D-122) are two folders of state, two prefixes of units and two ranges of
# ports. A service names its own in the environment, --stable names stable's, and with neither
# this is a dev deploy. (A trial in a folder of its own takes a prefix of its own.)
BUILD_IT=1
for a in "$@"; do
  case "$a" in
    --no-build) BUILD_IT="" ;;
    --stable) GORYMATTER_STATE=$HOME/.local/share/gorymatter GORYMATTER_PREFIX=gorymatter GORYMATTER_PORTS=8100-8149 ;;
    *) echo "deploy: unknown argument $a (--stable, --no-build)" >&2; exit 2 ;;
  esac
done
STATE=${GORYMATTER_STATE:-$HOME/.local/share/gorymatter-dev}
PREFIX=${GORYMATTER_PREFIX:-gorymatter-dev}
PORTS=${GORYMATTER_PORTS:-8150-8189}
mkdir -p "$STATE/releases"
[ -z "$BUILD_IT" ] || cargo build --release -p play -p router
# the lab's wiki (D-73), made from the repo as it stands: demo/wiki/data.json, which every
# release serves at /lab/ (their demo is this one, linked below); a wiki that fails to make
# leaves the last one up and the deploy goes on
# (and its tour, D-210: each car, creature and prop made alone by this build for the wiki to turn,
# and the small copies of the films the tour's pages name; either failing leaves the last ones)
[ -z "$BUILD_IT" ] || nice -n 19 target/release/play --tour demo/wiki > /dev/null \
  || echo "deploy: the tour's models were not remade; /lab/ shows the last ones" >&2
[ -z "$BUILD_IT" ] || nice -n 19 python3 scripts/wiki-films.py \
  || echo "deploy: the tour's films were not remade" >&2
[ -z "$BUILD_IT" ] || cargo run --release -q -p lab --bin wiki \
  || echo "deploy: the wiki was not remade; /lab/ shows the last one" >&2
dirty=""
git diff --quiet HEAD -- crates vehicles policies clips bodies things screens || dirty="-dirty"
BUILD="$(date +%Y%m%d-%H%M%S)-$(git rev-parse --short HEAD)$dirty"
R="$STATE/releases/$BUILD"
mkdir -p "$R/target/release" "$R/crates/play"
cp target/release/play "$R/target/release/play"
cp -r crates/play/web "$R/crates/play/web"
# (and the screens' animations, D-178: read at the start and again when a file changes)
cp -r vehicles policies clips bodies things screens "$R/"
ln -s "$PWD/demo" "$R/demo"
# a port nothing listens on
PORT=""
for p in $(seq "${PORTS%-*}" "${PORTS#*-}"); do
  if ! (exec 3<>"/dev/tcp/127.0.0.1/$p") 2>/dev/null; then PORT=$p; break; fi
done
[ -n "$PORT" ] || { echo "deploy: no free port in $PORTS" >&2; exit 1; }
UNIT="$PREFIX-$BUILD"
# dark magic's caster beside dev's releases (D-203; not on stable yet): refreshed before the release
# that asks it starts; a caster that will not come up leaves the deploy going (casts fizzle)
if [ "$PREFIX" = gorymatter-dev ]; then
  GORYMATTER_STATE="$STATE" GORYMATTER_PREFIX="$PREFIX" scripts/caster-start.sh \
    || echo "deploy: the caster did not come up; dark magic fizzles until it does" >&2
fi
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
echo "deploy: $BUILD is current on $PORT ($PREFIX)"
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
