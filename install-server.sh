#!/usr/bin/env bash
# ============================================================
# UULink 超轻量 Rust 服务端 3 秒一键安装脚本（全静态 musl 版 · 兼容所有 Linux）
# 支持：Alibaba Cloud Linux 2/3/4、CentOS 7/8/9、Ubuntu、Debian、Rocky、腾讯/华为云
# 内存占用：常驻约 15–25 MB（1核 512M 即可流畅运行）
#
# 国内服务器一键安装（自带加速镜像）：
#   curl -fsSL https://gh-proxy.com/https://raw.githubusercontent.com/niocoders/uulink/main/install-server.sh | sudo MIRROR_PREFIX=https://gh-proxy.com/ bash
#
# 海外服务器一键安装：
#   curl -fsSL https://raw.githubusercontent.com/niocoders/uulink/main/install-server.sh | sudo bash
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
  echo "[ERROR] 当前预编译二进制仅支持 x86_64，检测到架构: ${ARCH}（可通过 docker compose 构建）" >&2
  exit 1
fi

echo "[*] 创建安装目录 ${INSTALL_DIR} ..."
mkdir -p "${INSTALL_DIR}/data"

TMP_BIN="${BIN_PATH}.tmp"
rm -f "$TMP_BIN"

download_ok=0
CANDIDATES=()
if [[ -n "$MIRROR_PREFIX" ]]; then
  CANDIDATES+=("${MIRROR_PREFIX%/}/${RELEASE_URL}")
fi
CANDIDATES+=(
  "$RELEASE_URL"
  "https://gh-proxy.com/${RELEASE_URL}"
  "https://ghfast.top/${RELEASE_URL}"
)

for url in "${CANDIDATES[@]}"; do
  echo "[*] 正在下载 UULink 全静态服务端二进制 (~4MB): ${url}"
  if curl -fL --connect-timeout 10 --retry 2 --progress-bar "$url" -o "$TMP_BIN"; then
    # 校验 ELF 魔数 (\x7fELF)，防止代理返回 HTML 错误页
    MAGIC="$(head -c 4 "$TMP_BIN" | od -An -tx1 | tr -d ' \n')"
    if [[ "$MAGIC" == "7f454c46" ]]; then
      download_ok=1
      break
    else
      echo "[WARN] 下载文件不是有效的 Linux ELF 可执行文件，尝试备用源..."
      rm -f "$TMP_BIN"
    fi
  else
    echo "[WARN] 当前源下载失败，尝试下一个镜像源..."
  fi
done

if [[ "$download_ok" -ne 1 ]]; then
  echo "[ERROR] 所有下载源均失败，请检查服务器外网连通性或手动上传 uulink-server-linux-x86_64 至 ${BIN_PATH}" >&2
  exit 1
fi

chmod 0755 "$TMP_BIN"

if systemctl is-active --quiet uulink 2>/dev/null; then
  systemctl stop uulink || true
fi
mv -f "$TMP_BIN" "$BIN_PATH"

# 兼容开启了 SELinux 的 RHEL / CentOS / Alibaba Cloud Linux
restorecon -v "$BIN_PATH" >/dev/null 2>&1 || chcon -t bin_t "$BIN_PATH" >/dev/null 2>&1 || true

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
systemctl enable uulink >/dev/null 2>&1 || true
systemctl restart uulink

# 自动放行系统内置防火墙（ufw / firewalld）
if command -v ufw >/dev/null 2>&1 && ufw status 2>/dev/null | grep -qi 'active'; then
  ufw allow "${PORT}/tcp" >/dev/null 2>&1 || true
  ufw allow 13389:13489/tcp >/dev/null 2>&1 || true
elif command -v firewall-cmd >/dev/null 2>&1 && firewall-cmd --state >/dev/null 2>&1; then
  firewall-cmd --permanent --add-port="${PORT}/tcp" >/dev/null 2>&1 || true
  firewall-cmd --permanent --add-port=13389-13489/tcp >/dev/null 2>&1 || true
  firewall-cmd --reload >/dev/null 2>&1 || true
fi

echo "[*] 正在自检本机服务监听状态 (http://127.0.0.1:${PORT}/api/setup/status) ..."
HEALTH_JSON=""
for _ in {1..12}; do
  if HEALTH_JSON="$(curl -fsS --max-time 2 "http://127.0.0.1:${PORT}/api/setup/status" 2>/dev/null)"; then
    if [[ -n "$HEALTH_JSON" ]]; then
      break
    fi
  fi
  sleep 0.5
done

if [[ -z "$HEALTH_JSON" ]]; then
  echo ""
  echo "[ERROR] 服务启动自检未通过！以下是 systemd 错误日志：" >&2
  systemctl status uulink --no-pager -l >&2 || true
  journalctl -u uulink -n 30 --no-pager >&2 || true
  exit 1
fi

# 获取国内/海外均可快速响应的公网 IP + 内网 IP
LOCAL_IP="$(hostname -I 2>/dev/null | awk '{print $1}' || echo '127.0.0.1')"
PUBLIC_IP=""
for ip_api in "http://members.3322.org/dyndns/getip" "http://icanhazip.com" "https://ifconfig.me/ip" "https://api.ipify.org"; do
  CAND_IP="$(curl -4 -fsSL --max-time 3 "$ip_api" 2>/dev/null | tr -d '[:space:]' || true)"
  if [[ "$CAND_IP" =~ ^[0-9]+\.[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    PUBLIC_IP="$CAND_IP"
    break
  fi
done

echo ""
echo "============================================================"
echo "[OK] UULink 服务端已启动并通过本机 ${PORT} 端口健康自检！"
echo "============================================================"
if [[ -n "$PUBLIC_IP" ]]; then
  echo "  👉 外网浏览器访问地址:  http://${PUBLIC_IP}:${PORT}"
fi
echo "  👉 内网访问地址:        http://${LOCAL_IP}:${PORT}"
echo ""
echo "  ⚠️ 【阿里云 / 腾讯云 / 华为云 必看】"
echo "  如果浏览器打不开上面的外网地址，请登录云服务器控制台："
echo "  进入「ECS 实例 -> 安全组 -> 配置规则 -> 入方向」添加放行："
echo "    1) 协议: TCP   端口范围: ${PORT}          授权对象: 0.0.0.0/0 （Web 管理台 & 客户端连接）"
echo "    2) 协议: TCP   端口范围: 13389/13489    授权对象: 0.0.0.0/0 （Windows MSTSC 3389 穿透）"
echo ""
echo "  运维命令：systemctl status uulink | journalctl -u uulink -f"
echo "============================================================"
