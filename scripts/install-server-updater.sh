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
[[ -f "$WORKER" && ! -L "$WORKER" ]] || { echo "Keep the official updater worker alongside this script"; exit 1; }
[[ -d /opt/uulink/data && -f /opt/uulink/uulink-server && -f /opt/uulink/data/config.toml ]] || { echo "Only the standard /opt/uulink standalone layout is supported";exit 1; }
for path in /opt/uulink /opt/uulink/data /opt/uulink/data/config.toml /opt/uulink/uulink-server;do [[ ! -L "$path" ]] || { echo "Unsupported symlink in install layout";exit 1; };done
[[ "$(stat -c %u /opt/uulink)" = 0 && "$(stat -c %u /opt/uulink/uulink-server)" = 0 ]] || { echo "Install directory and binary must be owned by root";exit 1; }
mode=$(stat -c %a /opt/uulink); (( (8#$mode & 0022) == 0 )) || { echo "Unsafe install directory permissions";exit 1; }
systemctl is-active --quiet uulink || { echo "Existing service must be running and healthy";exit 1; }
WD="$(systemctl show uulink -p WorkingDirectory --value)"
[[ "$WD" = /opt/uulink ]] || { echo "Non-standard service working directory; manual review required";exit 1; }
BASE_VERSION="$(curl -fsS --max-time 3 "http://127.0.0.1:$PORT/api/health" | python3 -c 'import json,re,sys; v=json.load(sys.stdin).get("version"); assert isinstance(v,str) and re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+",v); print(v)')"
BASE_INITIALIZED="$(curl -fsS --max-time 3 "http://127.0.0.1:$PORT/api/setup/status" | python3 -c 'import json,sys; d=json.load(sys.stdin); assert isinstance(d.get("initialized"),bool); print(str(d["initialized"]).lower())')"
health_matches() {
  curl -fsS --max-time 3 "http://127.0.0.1:$PORT/api/health" | python3 -c 'import json,sys; assert json.load(sys.stdin).get("version")==sys.argv[1]' "$BASE_VERSION" &&
  curl -fsS --max-time 3 "http://127.0.0.1:$PORT/api/setup/status" | python3 -c 'import json,sys; d=json.load(sys.stdin); assert str(d.get("initialized")).lower()==sys.argv[1] and d.get("db_mode")=="sqlite"' "$BASE_INITIALIZED"
}
health_matches || { echo "Existing version, initialization or SQLite health check failed";exit 1; }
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
for path in /etc/uulink/update-public.pem /etc/systemd/system/uulink.service.d/60-signed-updater.conf /usr/local/libexec/uulink-upgrade-worker.py /etc/systemd/system/uulink-updater.path /etc/systemd/system/uulink-updater.service /var/lib/uulink-updater/enabled /var/lib/uulink-updater/requests;do
  [[ ! -e "$path" && ! -L "$path" ]] || { echo "Existing updater config found; review manually before replacing";exit 1; }
done
# Parent directories must not be writable by the future service account.
ensure_root_dir(){
  local path="$1" mode="$2"
  if [[ -e "$path" || -L "$path" ]];then
    [[ -d "$path" && ! -L "$path" && "$(stat -c %u "$path")" = 0 ]] || { echo "Unsafe root directory: $path";return 1; }
    local current;current="$(stat -c %a "$path")";(( (8#$current & 0022) == 0 )) || { echo "Writable root directory: $path";return 1; }
    if [[ "$mode" = 0700 ]];then (( (8#$current & 0077) == 0 )) || { echo "Backup directory is not private: $path";return 1; };fi
  else install -d -m "$mode" -o root -g root "$path";fi
}
ensure_root_dir /etc/uulink 0755
ensure_root_dir /usr/local/libexec 0755
ensure_root_dir /var/lib/uulink-updater 0755
ensure_root_dir /etc/systemd/system/uulink.service.d 0755
ensure_root_dir /var/backups/uulink 0700
if ! id "$SERVICE_USER" >/dev/null 2>&1;then useradd --system --no-create-home --shell /usr/sbin/nologin "$SERVICE_USER";fi
SERVICE_GROUP="$(id -gn "$SERVICE_USER")"
[[ "$(id -u "$SERVICE_USER")" != 0 ]] || exit 1

STAMP="$(date -u +%Y%m%dT%H%M%SZ)-$$"
BACKUP="/var/backups/uulink/bootstrap-$STAMP"
install -d -m 0700 -o root -g root "$BACKUP"
STOP_ATTEMPT=0; CHANGED=0; BACKUP_READY=0; WATCHER_TOUCHED=0; SUCCESS=0
wait_health(){
  local n
  for n in {1..25};do if health_matches;then return 0;fi;sleep 1;done
  return 1
}
bootstrap_rollback(){
  local rc="$1" restored=1
  trap - EXIT INT TERM
  if ((SUCCESS));then return 0;fi
  set +e
  echo "Bootstrap failed (exit $rc). Restoring prior service configuration; backup: $BACKUP" >&2
  if ((WATCHER_TOUCHED));then systemctl disable --now uulink-updater.path >/dev/null 2>&1;systemctl stop uulink-updater.service >/dev/null 2>&1;fi
  if ((STOP_ATTEMPT));then
    if ! systemctl stop uulink;then
      echo "Cannot stop the service safely; no data replacement attempted. Manual recovery required." >&2
      exit 1
    fi
    rm -f /etc/systemd/system/uulink.service.d/60-signed-updater.conf || restored=0
    if ((CHANGED));then
      # Do not discard the attempted data tree: preserve it even if restore fails.
      if ((!BACKUP_READY)) || ! mv /opt/uulink/data "/opt/uulink/data.failed.bootstrap.$STAMP" ||
         ! tar --same-owner -xzf "$BACKUP/data.tar.gz" -C /opt/uulink;then restored=0;fi
    fi
  fi
  rm -f /var/lib/uulink-updater/enabled /etc/uulink/update-public.pem /usr/local/libexec/uulink-upgrade-worker.py /etc/systemd/system/uulink-updater.path /etc/systemd/system/uulink-updater.service || restored=0
  # Never delete a possibly nonempty requests directory.
  rmdir /var/lib/uulink-updater/requests 2>/dev/null || true
  if ((STOP_ATTEMPT));then
    systemctl daemon-reload || restored=0
    if ((restored));then systemctl start uulink && wait_health || restored=0;fi
  fi
  if ((restored));then echo "Original configuration restored; verify service and backup before retrying." >&2
  else echo "ROLLBACK FAILED: preserve backup and failed data tree; use local administrator recovery before restarting." >&2;fi
  exit 1
}
trap 'bootstrap_rollback "$?"' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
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
echo "Stopping existing service for consistent data backup..."
STOP_ATTEMPT=1
systemctl stop uulink
# Repeat the tree safety check while the service is stopped; reject links and special files.
if find /opt/uulink/data \( -type l -o \! -type f -a \! -type d -o -type f -links +1 \) -print -quit | grep -q .;then
  echo "Unsafe link or special file in stopped data tree; manual review required";exit 1
fi
tar --numeric-owner -C /opt/uulink -czf "$BACKUP/data.tar.gz" data
# Verify all archive bytes against the stopped source before any ownership or configuration change.
PYTHONDONTWRITEBYTECODE=1 python3 - "$WORKER" "$BACKUP/data.tar.gz" /opt/uulink <<'PY'
import importlib.util,pathlib,sys
spec=importlib.util.spec_from_file_location("uulink_bootstrap_verify",sys.argv[1])
worker=importlib.util.module_from_spec(spec);spec.loader.exec_module(worker)
worker.INSTALL=pathlib.Path(sys.argv[3]);worker.DATA=worker.INSTALL/"data"
worker.verify_archive(pathlib.Path(sys.argv[2]))
PY
cp -p /opt/uulink/uulink-server "$BACKUP/uulink-server"
cmp -s /opt/uulink/uulink-server "$BACKUP/uulink-server"
BACKUP_READY=1
CHANGED=1
cat > /etc/systemd/system/uulink.service.d/60-signed-updater.conf <<EOF
[Service]
User=$SERVICE_USER
Group=$SERVICE_GROUP
NoNewPrivileges=true
Environment=UULINK_UPDATE_DIR=/var/lib/uulink-updater
EOF
chown -hR "$SERVICE_USER:$SERVICE_GROUP" /opt/uulink/data
systemctl daemon-reload
systemctl start uulink
wait_health || { echo "Updated service did not pass baseline health check" >&2;exit 1; }
WATCHER_TOUCHED=1
systemctl enable --now uulink-updater.path
install -m 0644 -o root -g root /dev/null /var/lib/uulink-updater/enabled
SUCCESS=1
echo "Trusted signed updater installed. Backup retained: $BACKUP"
echo "A server version with the admin update endpoints is required. Only signed higher-version official releases can be installed from the UI."
