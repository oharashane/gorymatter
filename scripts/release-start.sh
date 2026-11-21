#!/bin/bash
# Starts release BUILD (a folder in $STATE/releases) on 127.0.0.1:PORT as its own user unit,
# gorymatter-BUILD (blue-green, D-33): its own copy of the files it reads (GORYMATTER_ROOT), told
# its build and where the router keeps the current one, so it can tell its players when it is
# no longer current and stop once they have gone. Restarted if it fails; not when it retires.
set -euo pipefail
BUILD=$1 PORT=$2
STATE=${GORYMATTER_STATE:-$HOME/.local/share/gorymatter}
# (units named PREFIX-BUILD: a trial in a folder of its own takes a prefix of its own)
PREFIX=${GORYMATTER_PREFIX:-gorymatter}
R="$STATE/releases/$BUILD"
[ -x "$R/target/release/play" ] || { echo "release-start: no release $BUILD" >&2; exit 1; }
# dev's releases ask dark magic's caster beside them and publish casts onto branches of the main
# repo (D-203; `GORYMATTER_CASTER`, `GORYMATTER_PUBLISH_REPO` given win); stable has neither yet
EXTRA=()
if [ "$PREFIX" = gorymatter-dev ]; then
  EXTRA+=(--setenv=GORYMATTER_CASTER="${GORYMATTER_CASTER:-127.0.0.1:8461}")
  EXTRA+=(--setenv=GORYMATTER_PUBLISH_REPO="${GORYMATTER_PUBLISH_REPO:-$HOME/Desktop/gorymatter}")
fi
systemd-run --user --quiet --collect --unit="$PREFIX-$BUILD" "${EXTRA[@]}" \
  --property=Restart=on-failure --property=RestartSec=3 \
  --working-directory="$R" \
  --setenv=GORYMATTER_ROOT="$R" --setenv=GORYMATTER_BUILD="$BUILD" --setenv=GORYMATTER_STATE="$STATE" \
  "$R/target/release/play" --bind "127.0.0.1:$PORT"
