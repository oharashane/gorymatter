#!/bin/bash
# The gorymatter user service (D-22; blue-green, D-33): the router on port 8090, localhost and
# the tailnet, in front of the game's releases (scripts/deploy.sh makes and switches them).
# After a boot the releases, units of their own, are gone: the current one is started again on
# its port, or, with none (or it will not start), one is made from what is built. Waits up to a
# minute for the tailnet address; without one it serves localhost only, and systemd restarts it
# later to try again.
#
# The public listener (D-114), for gorymatter.com's tunnel: 127.0.0.1:8089, every connection
# behind the invite gate. Only when the env file is there (GORYMATTER_PUBLIC_ENV, else
# ~/.config/gorymatter/public.env), owned by this user and readable by nobody else (chmod 600),
# holding GORYMATTER_INVITE=<word> and, if wanted, GORYMATTER_ADMIN_KEY=<key>. Without the file,
# no public listener; with it but no word, the router refuses to start that listener. The file
# is read just before the router starts, so nothing else this script runs sees what is in it.
#
# Stable and dev (D-122): this script is both services. gorymatter.service runs it as it is
# (stable: 8090 and the public listener, the releases in ~/.local/share/gorymatter on
# 8100-8149); gorymatter-dev.service runs it with its own environment (GORYMATTER_STATE
# ~/.local/share/gorymatter-dev, GORYMATTER_PREFIX gorymatter-dev, GORYMATTER_PORTS 8150-8189,
# GORYMATTER_FRONT 8091, and a GORYMATTER_PUBLIC_ENV that is not there, so no public listener).
cd "$(dirname "$0")/.."
STATE=${GORYMATTER_STATE:-$HOME/.local/share/gorymatter}
PREFIX=${GORYMATTER_PREFIX:-gorymatter}
PORTS=${GORYMATTER_PORTS:-8100-8149}
FRONT=${GORYMATTER_FRONT:-8090}
PUBLIC_ENV=${GORYMATTER_PUBLIC_ENV:-$HOME/.config/gorymatter/public.env}
PUBLIC_PORT=${GORYMATTER_PUBLIC_PORT:-8089}
export GORYMATTER_STATE="$STATE" GORYMATTER_PREFIX="$PREFIX" GORYMATTER_PORTS="$PORTS"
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
PUBLIC=()
if [ -f "$PUBLIC_ENV" ]; then
  if [ -O "$PUBLIC_ENV" ] && [ $((8#$(stat -c %a "$PUBLIC_ENV") & 8#077)) -eq 0 ]; then
    set -a
    # shellcheck source=/dev/null
    . "$PUBLIC_ENV"
    set +a
    PUBLIC=(--public "127.0.0.1:$PUBLIC_PORT")
  else
    echo "serve-play: $PUBLIC_ENV is not this user's alone (chmod 600 it); no public listener" >&2
  fi
fi
if [ -n "$TIP" ]; then
  exec ./target/release/router --state "$STATE" --bind "127.0.0.1:$FRONT" --bind "$TIP:$FRONT" "${PUBLIC[@]}"
fi
echo "serve-play: no tailnet address; localhost only" >&2
exec ./target/release/router --state "$STATE" --bind "127.0.0.1:$FRONT" "${PUBLIC[@]}"
