#!/bin/bash
# Dark magic's caster for dev (D-203): caster/dark_caster.py copied into the dev state folder
# ($STATE/caster, never run from the repo), its venv made there or refreshed when
# caster/requirements.txt changed, and the user unit gorymatter-dev-caster.service written,
# enabled and restarted. It listens on 127.0.0.1:$CASTER_PORT (8461) only; systemd loads
# ~/.config/gorymatter/caster.env through EnvironmentFile= (none there: it starts anyway, and
# every cast says "no key yet"). Dev only: stable has no caster yet.
#   scripts/caster-start.sh        (scripts/deploy.sh runs it on a dev deploy)
# Restart: systemctl --user restart gorymatter-dev-caster; its log:
#   journalctl --user -u gorymatter-dev-caster -n 50 --no-pager
set -euo pipefail
cd "$(dirname "$0")/.."
STATE=${GORYMATTER_STATE:-$HOME/.local/share/gorymatter-dev}
PREFIX=${GORYMATTER_PREFIX:-gorymatter-dev}
CASTER_PORT=${GORYMATTER_CASTER_PORT:-8461}
[ "$PREFIX" = gorymatter-dev ] || { echo "caster-start: dev only (prefix $PREFIX)" >&2; exit 2; }
C="$STATE/caster"
mkdir -p "$C"
cp caster/dark_caster.py "$C/dark_caster.py.new" && mv "$C/dark_caster.py.new" "$C/dark_caster.py"
want=$(sha256sum caster/requirements.txt | cut -d' ' -f1)
have=$(cat "$C/requirements.sha256" 2>/dev/null || true)
if [ ! -x "$C/venv/bin/python" ] || [ "$want" != "$have" ]; then
  echo "caster-start: making the caster's venv in $C/venv"
  python3 -m venv "$C/venv"
  "$C/venv/bin/pip" install -q -r caster/requirements.txt
  echo "$want" > "$C/requirements.sha256"
fi
UNIT=$HOME/.config/systemd/user/$PREFIX-caster.service
mkdir -p "$(dirname "$UNIT")"
cat > "$UNIT.new" <<UNITFILE
[Unit]
Description=$PREFIX-caster — dark magic's caster for dev, loopback $CASTER_PORT (D-203)
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
WorkingDirectory=$C
Environment=GORYMATTER_STATE=$STATE
Environment=GORYMATTER_CASTER_PORT=$CASTER_PORT
EnvironmentFile=-%h/.config/gorymatter/caster.env
ExecStart=$C/venv/bin/python -I $C/dark_caster.py
Restart=on-failure
RestartSec=5
NoNewPrivileges=true
PrivateTmp=true

[Install]
WantedBy=default.target
UNITFILE
mv "$UNIT.new" "$UNIT"
systemctl --user daemon-reload
systemctl --user enable --quiet "$PREFIX-caster.service"
systemctl --user restart "$PREFIX-caster.service"
for _ in $(seq 20); do
  if curl -fs -o /dev/null "http://127.0.0.1:$CASTER_PORT/health" 2>/dev/null; then
    echo "caster-start: $PREFIX-caster up on 127.0.0.1:$CASTER_PORT"; exit 0
  fi
  read -r -t 0.5 < /dev/zero || true
done
echo "caster-start: $PREFIX-caster did not answer; journalctl --user -u $PREFIX-caster" >&2
exit 1
