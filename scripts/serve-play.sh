#!/bin/bash
# The gorymatter user service (D-22; blue-green, D-33): the router on port 8090, localhost and
# the tailnet, in front of the game's releases (scripts/deploy.sh makes and switches them).
# After a boot the releases, units of their own, are gone: the current one is started again on
# its port, or, with none (or it will not start), one is made from what is built. Waits up to a
# minute for the tailnet address; without one it serves localhost only, and systemd restarts it
# later to try again.
cd "$(dirname "$0")/.."
STATE=${GORYMATTER_STATE:-$HOME/.local/share/gorymatter}
PREFIX=${GORYMATTER_PREFIX:-gorymatter}
FRONT=${GORYMATTER_FRONT:-8090}
export GORYMATTER_STATE="$STATE" GORYMATTER_PREFIX="$PREFIX"
if [ -f "$STATE/current" ]; then
  read -r PORT BUILD < "$STATE/current"
  if ! systemctl --user is-active --quiet "$PREFIX-$BUILD"; then
    scripts/release-start.sh "$BUILD" "$PORT" || scripts/deploy.sh --no-build
  fi
else
  scripts/deploy.sh --no-build
fi
TIP=""
if [ -z "${GORYMATTER_LOCAL_ONLY:-}" ]; then
  for _ in $(seq 60); do
    TIP=$(tailscale ip -4 2>/dev/null | head -1)
    [ -n "$TIP" ] && break
    sleep 1
  done
fi
if [ -n "$TIP" ]; then
  exec ./target/release/router --state "$STATE" --bind "127.0.0.1:$FRONT" --bind "$TIP:$FRONT"
fi
echo "serve-play: no tailnet address; localhost only" >&2
exec ./target/release/router --state "$STATE" --bind "127.0.0.1:$FRONT"
