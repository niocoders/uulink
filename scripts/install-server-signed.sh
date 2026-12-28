#!/usr/bin/env bash
# UULink v0.4.1 signed, clean standalone Linux x86_64 installation.
# Download and inspect this script before invoking; supply a separately trusted PUBLIC key.
set -euo pipefail
umask 077

VERSION=0.4.1
BASE="https://github.com/niocoders/uulink/releases/download/v${VERSION}"
ASSET=uulink-server-linux-x86_64
INSTALL_DIR=/opt/uulink
UNIT=/etc/systemd/system/uulink.service
SERVICE_USER=uulink
PORT=9527
LISTEN=127.0.0.1
KEY=""
CHECK_ONLY=0

die(){ printf 'ERROR: %s\n' "$*" >&2; exit 1; }
usage(){
  cat <<'EOF'
Usage: bash install-server-signed.sh --public-key /path/update-public.pem [--check-only]
       sudo bash install-server-signed.sh --public-key /path/update-public.pem [--port 9527] [--listen 0.0.0.0]

Uses the fixed signed v0.4.1 release. Defaults to loopback for safe initial setup.
--listen 0.0.0.0 is an explicit opt-in for a trusted network only; it does not open a firewall.
Refuses any existing installation, service or updater; back it up and migrate separately.
--check-only verifies the downloads and performs no installation (no root required).
EOF
}
while (($#)); do
  case "$1" in
    --public-key) [[ $# -ge 2 ]] || die "Missing public key path"; KEY="$2"; shift 2;;
    --port) [[ $# -ge 2 ]] || die "Missing port"; PORT="$2"; shift 2;;
    --listen) [[ $# -ge 2 ]] || die "Missing listen address"; LISTEN="$2"; shift 2;;
    --check-only) CHECK_ONLY=1; shift;;
    -h|--help) usage; exit 0;;
    *) die "Unknown option: $1";;
  esac
done
[[ "$PORT" =~ ^[0-9]{1,5}$ ]] && ((10#$PORT>=1 && 10#$PORT<=65535)) || die "Invalid port"
PORT=$((10#$PORT))
[[ "$LISTEN" = 127.0.0.1 || "$LISTEN" = 0.0.0.0 ]] || die "Listen address must be 127.0.0.1 or 0.0.0.0"
[[ "$(uname -s)" = Linux && "$(uname -m)" = x86_64 ]] || die "Linux x86_64 only"
for cmd in curl openssl python3 mktemp install; do command -v "$cmd" >/dev/null || die "Missing $cmd"; done
[[ -n "$KEY" && -f "$KEY" && ! -L "$KEY" ]] || die "Supply the trusted local public PEM; never supply a private key"
# Accept only public PEM (including PKCS#1 RSA public key), never a private key.
grep -Eq '^-----BEGIN (RSA )?PUBLIC KEY-----[[:space:]]*$' "$KEY" || die "Expected public PEM"
if grep -q 'PRIVATE KEY' "$KEY"; then die "Private keys are not accepted"; fi
openssl pkey -pubin -in "$KEY" -noout >/dev/null 2>&1 || die "Invalid public PEM"

if ((!CHECK_ONLY)); then
  [[ "$(id -u)" = 0 ]] || die "Install requires root or sudo"
  for cmd in systemctl getent useradd id flock stat; do command -v "$cmd" >/dev/null || die "Missing $cmd"; done
  [[ -d /run/systemd/system ]] || die "A running systemd host is required"
  # Refuse other deployments, remnants and updater configurations; never overwrite existing files.
  refuse_existing(){
    for p in "$INSTALL_DIR" "$UNIT" "${UNIT}.d" /etc/uulink /etc/systemd/system/uulink-updater.service /etc/systemd/system/uulink-updater.path /usr/local/libexec/uulink-upgrade-worker.py /var/lib/uulink-updater; do
      [[ ! -e "$p" && ! -L "$p" ]] || die "Existing installation/configuration: $p. Back up and review before reinstall."
    done
    local state
    state="$(systemctl show uulink.service --property=LoadState --value)" || die "Cannot inspect existing service"
    [[ "$state" = "not-found" ]] || die "Existing uulink service; do not overwrite it"
  }
  # /run/lock may be writable by other users on some distributions; use root-only /run.
  [[ "$(stat -c %u /run)" = 0 && ! -L /run ]] || die "Unsafe /run"
  for parent in /opt /etc/systemd/system; do
    [[ -d "$parent" && ! -L "$parent" && "$(stat -c %u "$parent")" = 0 ]] || die "Unsafe installation parent: $parent"
    mode="$(stat -c %a "$parent")"
    (( (8#$mode & 0022) == 0 )) || die "Installation parent writable by non-root: $parent"
  done
  exec 8>/run/uulink-signed-install.lock
  flock -n 8 || die "Another UULink installation is running"
  refuse_existing
  if getent passwd "$SERVICE_USER" >/dev/null || getent group "$SERVICE_USER" >/dev/null; then
    die "Existing uulink account/group; review previous installation before reinstall."
  fi
fi

TMP="$(mktemp -d)"
trap 'rm -rf -- "$TMP"' EXIT
install -m 0600 "$KEY" "$TMP/update-public.pem"
download(){
  curl --fail --location --silent --show-error --proto '=https' --proto-redir '=https' \
    --connect-timeout 15 --max-time 300 --retry 2 --max-filesize "$2" \
    "$BASE/$1" -o "$TMP/$1"
}
download latest.json 1048576
download latest.json.sig 2048
openssl dgst -sha256 -verify "$TMP/update-public.pem" -signature "$TMP/latest.json.sig" "$TMP/latest.json" >/dev/null || die "Release signature invalid: use the public key matching the release signing key"
# Check the signed manifest before downloading the asset.
python3 - "$TMP/latest.json" "$VERSION" "$BASE" "$ASSET" <<'PY'
import json, re, sys
path, version, base, filename = sys.argv[1:]
with open(path, encoding="utf-8") as stream:
    manifest = json.load(stream)
asset = manifest.get("server_linux_x64")
if (manifest.get("version") != version or manifest.get("tag") != "v"+version
    or not isinstance(asset, dict) or asset.get("filename") != filename
    or asset.get("url") != base+"/"+filename or type(asset.get("size")) is not int
    or not 4 <= asset["size"] <= 200*1024*1024
    or not isinstance(asset.get("sha256"), str)
    or not re.fullmatch(r"[0-9a-f]{64}", asset["sha256"])):
    raise SystemExit("Signed manifest does not describe the fixed Linux release.")
PY
download "$ASSET" 209715200
python3 - "$TMP" "$ASSET" <<'PY'
import hashlib, json, pathlib, sys
root, filename = pathlib.Path(sys.argv[1]), sys.argv[2]
asset = json.loads((root/"latest.json").read_text(encoding="utf-8"))["server_linux_x64"]
binary = root/filename
if binary.stat().st_size != asset["size"]:
    raise SystemExit("Signed package size mismatch.")
digest = hashlib.sha256()
with binary.open("rb") as f:
    if f.read(4) != b"\x7fELF":
        raise SystemExit("Package is not a Linux ELF binary.")
    f.seek(0)
    for chunk in iter(lambda: f.read(1024*1024), b""):
        digest.update(chunk)
if digest.hexdigest() != asset["sha256"]:
    raise SystemExit("Signed package SHA-256 mismatch.")
PY
printf 'Signature, SHA-256 and size verified for v%s.\n' "$VERSION"
if ((CHECK_ONLY)); then exit 0; fi

# Recheck before any write to the target. Keep the new installation on failure for recovery.
refuse_existing
python3 - "$LISTEN" "$PORT" <<'PY'
import socket, sys
with socket.socket() as sock:
    try:
        sock.bind((sys.argv[1], int(sys.argv[2])))
    except OSError as exc:
        raise SystemExit("Listen port unavailable: "+str(exc))
PY
if [[ "$LISTEN" = 0.0.0.0 ]]; then
  printf '%s\n' "WARNING: setup page listens on all interfaces; restrict access to your authorized private network before starting." >&2
fi
useradd --system --user-group --no-create-home --shell "$(command -v nologin || printf /sbin/nologin)" "$SERVICE_USER"
[[ "$(id -u "$SERVICE_USER")" != 0 ]] || die "Invalid service user"
install -d -m 0755 -o root -g root "$INSTALL_DIR"
install -d -m 0700 -o "$SERVICE_USER" -g "$SERVICE_USER" "$INSTALL_DIR/data"
install -m 0755 -o root -g root "$TMP/$ASSET" "$INSTALL_DIR/uulink-server"

# Restrict the service to its dedicated account and writable data directory.
cat > "$TMP/uulink.service" <<EOF
[Unit]
Description=UULink Remote Desktop Server
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
User=$SERVICE_USER
Group=$SERVICE_USER
WorkingDirectory=$INSTALL_DIR
Environment=UULINK_BIND=$LISTEN:$PORT
Environment=UULINK_CONFIG=$INSTALL_DIR/data/config.toml
ExecStart=$INSTALL_DIR/uulink-server
Restart=on-failure
RestartSec=3
LimitNOFILE=65535
UMask=0077

[Install]
WantedBy=multi-user.target
EOF
install -m 0644 -o root -g root "$TMP/uulink.service" "$UNIT"
systemctl daemon-reload
if ! systemctl start uulink.service; then
  systemctl stop uulink.service || true
  die "Startup failed; installation retained for diagnostics, not enabled at boot. Check journalctl -u uulink."
fi
for _ in {1..25}; do
  if systemctl is-active --quiet uulink.service &&\
     curl --silent --fail --max-time 2 --noproxy '*' "http://127.0.0.1:$PORT/api/health" |
      python3 -c 'import json,sys; assert json.load(sys.stdin).get("version") == sys.argv[1]' "$VERSION" 2>/dev/null &&
     curl --silent --fail --max-time 2 --noproxy '*' "http://127.0.0.1:$PORT/api/setup/status" |
      python3 -c 'import json,sys; assert json.load(sys.stdin).get("initialized") is False' 2>/dev/null; then
    if ! systemctl enable uulink.service; then
      systemctl disable uulink.service || true
      systemctl stop uulink.service || true
      die "Unable to enable service; installation retained for diagnostics."
    fi
    printf 'Installed v%s; setup URL: http://127.0.0.1:%s (listen %s).\n' "$VERSION" "$PORT" "$LISTEN"
    printf '%s\n' "Complete the setup wizard with default SQLite before configuring the signed updater. Firewall left unchanged."
    exit 0
  fi
  sleep 1
done
systemctl stop uulink.service || true
die "Health check failed; installation retained for diagnostics, not enabled at boot. Check journalctl -u uulink."
