#!/usr/bin/env bash
# ============================================================
# UULink 超轻量 Rust 服务端 3 秒一键安装脚本（无需 Docker / MySQL / Redis）
# 内存占用：约 20–40 MB（1核 512M 小鸡即可流畅运行）
#
# 一键运行：
#   curl -fsSL https://raw.githubusercontent.com/niocoders/uulink/main/install-server.sh | sudo bash
#
# 可选环境变量：
#   UULINK_PORT=9527
#   MIRROR_PREFIX=https://gh-proxy.com/
# ============================================================

set -euo pipefail

INSTALL_DIR="/opt/uulink"
BIN_PATH="${INSTALL_DIR}/uulink-server"
PORT="${UULINK_PORT:-9527}"
MIRROR_PREFIX="${MIRROR_PREFIX:-}"
RELEASE_URL="https://github.com/niocoders/uulink/releases/latest/download/uulink-server-linux-x86_64"

if [[ "${EUID:-$(id -u)}" -ne 0 ]]; then
  echo "[ERROR] 请使用 root 或 sudo 运行本脚本" >&2
  exit 1
fi

ARCH="$(uname -m)"
if [[ "$ARCH" != "x86_64" && "$ARCH" != "amd64" ]]; then
  echo "[ERROR] 当前仅提供 x86_64 预编译二进制，检测到架构: ${ARCH}（可通过 docker compose 源码构建）" >&2
  exit 1
fi

DL_URL="$RELEASE_URL"
if [[ -n "$MIRROR_PREFIX" ]]; then
  DL_URL="${MIRROR_PREFIX%/}/${RELEASE_URL}"
fi

echo "[*] 创建安装目录 ${INSTALL_DIR} ..."
mkdir -p "${INSTALL_DIR}/data"

echo "[*] 正在下载 UULink 单体服务端二进制 (~10MB)..."
curl -fL --progress-bar "$DL_URL" -o "${BIN_PATH}.tmp"
chmod +x "${BIN_PATH}.tmp"

if systemctl is-active --quiet uulink 2>/dev/null; then
  systemctl stop uulink
fi
mv -f "${BIN_PATH}.tmp" "$BIN_PATH"

echo "[*] 写入 systemd 守护服务 /etc/systemd/system/uulink.service ..."
cat > /etc/systemd/system/uulink.service <<EOF
[Unit]
Description=UULink Ultra-Lightweight Remote Desktop Server
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
WorkingDirectory=${INSTALL_DIR}
Environment=UULINK_BIND=0.0.0.0:${PORT}
Environment=UULINK_CONFIG=${INSTALL_DIR}/data/config.toml
ExecStart=${BIN_PATH}
Restart=always
RestartSec=3
LimitNOFILE=65535

[Install]
WantedBy=multi-user.target
EOF

systemctl daemon-reload
systemctl enable --now uulink

# 自动尝试放行常见防火墙端口（Web/信令 9527 + Windows MSTSC 隧道 13389-13489）
if command -v ufw >/dev/null 2>&1 && ufw status 2>/dev/null | grep -qi 'active'; then
  ufw allow "${PORT}/tcp" || true
  ufw allow 13389:13489/tcp || true
elif command -v firewall-cmd >/dev/null 2>&1 && firewall-cmd --state >/dev/null 2>&1; then
  firewall-cmd --permanent --add-port="${PORT}/tcp" || true
  firewall-cmd --permanent --add-port=13389-13489/tcp || true
  firewall-cmd --reload || true
fi

PUBLIC_IP="$(curl -4 -fsSL --max-time 4 https://api.ipify.org 2>/dev/null || hostname -I | awk '{print $1}')"

echo ""
echo "============================================================"
echo "[OK] UULink 服务端已启动成功！（常驻内存仅约 25MB）"
echo "============================================================"
echo "  请立刻在浏览器打开初始化向导页面完成配置："
echo "    http://${PUBLIC_IP}:${PORT}"
echo ""
echo "  首次访问可在网页中选择："
echo "    1) ⚡ 一键自动安装（内置 SQLite，零依赖 3 秒上线）"
echo "    2) ⚙️ 自定义数据库（支持外部 MySQL/Postgres 测试）与中继配置"
echo ""
echo "  安全组建议放行 TCP 端口："
echo "    - ${PORT}（Web 管理台 / 网页在线远控 / 客户端信令）"
echo "    - 13389–13489（Windows 原生 MSTSC 穿透隧道）"
echo "  常用命令：systemctl status uulink | journalctl -u uulink -f"
echo "============================================================"
