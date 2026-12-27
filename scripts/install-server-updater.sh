#!/usr/bin/env bash
# Install the signed, local-only systemd update executor for the standard standalone UULink deployment.
# Dry-run unless --apply. For an existing root-run service, --migrate-service-user explicitly opts in.
set -euo pipefail
KEY=""; APPLY=0; MIGRATE=0; PORT=9527
while (($#)); do
  case "$1" in
    --public-key) KEY="${2:?missing public key path}";shift 2;;
    --port) PORT="${2:?missing port}";shift 2;;
    --migrate-service-user) MIGRATE=1;shift;;
    --apply) APPLY=1;shift;;
    --help) printf '%s\n' "Usage: sudo bash install-server-updater.sh --public-key update-public.pem [--port 9527] [--migrate-service-user] --apply";exit 0;;
    *) echo "Unknown argument" >&2;exit 2;;
  esac
done
[[ "$PORT" =~ ^[0-9]{1,5}$ ]] && ((10#$PORT>=1 && 10#$PORT<=65535)) || { echo 'Invalid health port';exit 2; }
for cmd in python3 openssl curl systemctl tar getent install;do command -v "$cmd" >/dev/null || { echo "Missing dependency: $cmd";exit 1; };done
[[ -n "$KEY" && -f "$KEY" && ! -L "$KEY" ]] || { echo "Provide the locally trusted PUBLIC signing PEM with --public-key; never provide a private key.";exit 2; }
openssl pkey -pubin -in "$KEY" -noout >/dev/null 2>&1 || { echo "Not a valid public key";exit 2; }
SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
WORKER="$SCRIPT_DIR/uulink-upgrade-worker.py"
[[ -f "$WORKER" ]] || { echo "Keep the official updater worker alongside this script"; exit 1; }
[[ -d /opt/uulink/data && -f /opt/uulink/uulink-server && -f /opt/uulink/data/config.toml ]] || { echo "Only the standard /opt/uulink standalone layout is supported";exit 1; }
for path in /opt/uulink /opt/uulink/data /opt/uulink/data/config.toml /opt/uulink/uulink-server;do [[ ! -L "$path" ]] || { echo "Unsupported symlink in install layout";exit 1; };done
[[ "$(stat -c %u /opt/uulink)" = 0 && "$(stat -c %u /opt/uulink/uulink-server)" = 0 ]] || { echo "Install directory and binary must be owned by root";exit 1; }
mode=$(stat -c %a /opt/uulink); (( (8#$mode & 0022) == 0 )) || { echo "Unsafe install directory permissions";exit 1; }
systemctl is-active --quiet uulink || { echo "Existing service must be running and healthy";exit 1; }
WD="$(systemctl show uulink -p WorkingDirectory --value)"
[[ "$WD" = /opt/uulink ]] || { echo "Non-standard service working directory; manual review required";exit 1; }
curl -fsS --max-time 3 "http://127.0.0.1:$PORT/api/health" | python3 -c 'import json,sys; assert json.load(sys.stdin).get("version")'
grep -Eq "^db_mode[[:space:]]*=[[:space:]]*[\"']sqlite[\"'][[:space:]]*$" /opt/uulink/data/config.toml || { echo "External/unsupported DB config requires a dedicated migration plan";exit 1; }
grep -Eq "^sqlite_path[[:space:]]*=[[:space:]]*[\"'](data/uulink\.db|/opt/uulink/data/uulink\.db)[\"'][[:space:]]*$" /opt/uulink/data/config.toml || { echo "Custom database path requires manual backup plan";exit 1; }
if find /opt/uulink/data -type l -print -quit | grep -q .;then echo "Symlink in data tree; manual review required";exit 1;fi
SERVICE_USER="$(systemctl show uulink -p User --value)"
if [[ -z "$SERVICE_USER" || "$SERVICE_USER" = root || "$SERVICE_USER" = 0 ]];then
  ((MIGRATE)) || { echo "Existing server runs as root; pass --migrate-service-user to explicitly migrate to an unprivileged dedicated account.";exit 1; }
  SERVICE_USER=uulink
fi
[[ "$SERVICE_USER" =~ ^[a-z_][a-z0-9_-]*$ && "$SERVICE_USER" != root ]] || { echo "Unsupported service identity";exit 1; }
echo "Plan: install root-owned signed updater; service user $SERVICE_USER; local health port $PORT; preserve /opt/uulink/data; no firewall changes."
if ((!APPLY));then echo "Dry run complete. Run again with --apply after choosing a maintenance window and ending sessions.";exit 0;fi
[[ "$(id -u)" = 0 ]] || { echo "Apply requires sudo/root on your own server";exit 1; }
# Refuse to overwrite pre-existing/custom updater configuration without review.
for path in /etc/uulink/update-public.pem /etc/systemd/system/uulink.service.d/60-signed-updater.conf /usr/local/libexec/uulink-upgrade-worker.py /etc/systemd/system/uulink-updater.path /etc/systemd/system/uulink-updater.service;do
  [[ ! -e "$path" && ! -L "$path" ]] || { echo "Existing updater config found; review manually before replacing";exit 1; }
done
if ! id "$SERVICE_USER" >/dev/null 2>&1;then useradd --system --no-create-home --shell /usr/sbin/nologin "$SERVICE_USER";fi
SERVICE_GROUP="$(id -gn "$SERVICE_USER")"
[[ "$(id -u "$SERVICE_USER")" != 0 ]] || exit 1
install -d -m 0755 -o root -g root /etc/uulink /usr/local/libexec /var/lib/uulink-updater /etc/systemd/system/uulink.service.d
install -d -m 0700 -o root -g root /var/backups/uulink
install -d -m 0700 -o "$SERVICE_USER" -g "$SERVICE_GROUP" /var/lib/uulink-updater/requests
install -m 0644 -o root -g root "$KEY" /etc/uulink/update-public.pem
install -m 0755 -o root -g root "$WORKER" /usr/local/libexec/uulink-upgrade-worker.py
cat > /etc/systemd/system/uulink-updater.service <<EOF
[Unit]
Description=UULink signed update worker
After=network-online.target

[Service]
Type=oneshot
User=root
ExecStart=/usr/bin/python3 /usr/local/libexec/uulink-upgrade-worker.py
Environment=UULINK_HEALTH_PORT=$PORT
UMask=0077
NoNewPrivileges=true
PrivateTmp=true
ProtectHome=true
ProtectSystem=full
TimeoutStartSec=900
EOF
cat > /etc/systemd/system/uulink-updater.path <<'EOF'
[Unit]
Description=Watch fixed UULink update request paths

[Path]
PathExists=/var/lib/uulink-updater/requests/check
PathExists=/var/lib/uulink-updater/requests/apply
PathExists=/var/lib/uulink-updater/requests/db-migrate
Unit=uulink-updater.service

[Install]
WantedBy=multi-user.target
EOF
STAMP="$(date -u +%Y%m%dT%H%M%SZ)"
BACKUP="/var/backups/uulink/bootstrap-$STAMP"
install -d -m 0700 "$BACKUP"
echo "Stopping existing service for consistent data backup..."
systemctl stop uulink
if ! tar --numeric-owner -C /opt/uulink -czf "$BACKUP/data.tar.gz" data;then systemctl start uulink;exit 1;fi
cp -p /opt/uulink/uulink-server "$BACKUP/uulink-server"
cat > /etc/systemd/system/uulink.service.d/60-signed-updater.conf <<EOF
[Service]
User=$SERVICE_USER
Group=$SERVICE_GROUP
NoNewPrivileges=true
Environment=UULINK_UPDATE_DIR=/var/lib/uulink-updater
EOF
chown -hR "$SERVICE_USER:$SERVICE_GROUP" /opt/uulink/data
systemctl daemon-reload
systemctl start uulink || true
healthy=0
for _ in {1..25};do
  if curl -fsS --max-time 2 "http://127.0.0.1:$PORT/api/health" >/dev/null;then healthy=1;break;fi
  sleep 1
done
if ((!healthy));then
  echo "Health check failed; rolling back service configuration/data ownership." >&2
  systemctl stop uulink || true
  rm -f /etc/systemd/system/uulink.service.d/60-signed-updater.conf
  mv /opt/uulink/data "/opt/uulink/data.failed.bootstrap.$STAMP"
  tar --same-owner -xzf "$BACKUP/data.tar.gz" -C /opt/uulink
  systemctl daemon-reload
  systemctl start uulink
  exit 1
fi
systemctl daemon-reload
systemctl enable --now uulink-updater.path
install -m 0644 -o root -g root /dev/null /var/lib/uulink-updater/enabled
echo "Trusted signed updater installed. Backup retained: $BACKUP"
echo "A server version with the admin update endpoints is required. Only signed higher-version official releases can be installed from the UI."
