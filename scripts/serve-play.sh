#!/bin/bash
# Runs the game server (the game, the lab, the hub) on localhost and the tailnet, port 8090,
# for the gorymatter user service. Waits up to a minute for the tailnet address after a boot;
# without one it serves localhost only, and systemd restarts it later to try again.
cd "$(dirname "$0")/.."
TIP=""
for _ in $(seq 60); do
  TIP=$(tailscale ip -4 2>/dev/null | head -1)
  [ -n "$TIP" ] && break
  sleep 1
done
if [ -n "$TIP" ]; then
  exec ./target/release/play --bind 127.0.0.1:8090 --bind "$TIP:8090"
fi
echo "serve-play: no tailnet address; localhost only" >&2
exec ./target/release/play --bind 127.0.0.1:8090
