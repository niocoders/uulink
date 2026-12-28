# UULink — 超轻量跨平台远程桌面

[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)
[![Release](https://img.shields.io/github/v/release/niocoders/uulink)](https://github.com/niocoders/uulink/releases)
[![Build & Release](https://github.com/niocoders/uulink/actions/workflows/build-release.yml/badge.svg)](https://github.com/niocoders/uulink/actions/workflows/build-release.yml)

**Rust + Tauri 2 + Vue 3** 自部署远程办公与技术支持软件。单文件 Linux 服务端内置网页、SQLite 默认零外部数据库依赖，支持桌面客户端和浏览器控制。仅用于本人或明确获得设备所有者授权的设备。

## 最新正式版：v0.4.1

[发布说明与全部下载](https://github.com/niocoders/uulink/releases/tag/v0.4.1) · [正式版签名构建](https://github.com/niocoders/uulink/actions/runs/52308181467)

| 平台 | 安装包 |
|---|---|
| Windows x64 客户端 | [EXE](https://github.com/niocoders/uulink/releases/download/v0.4.1/UULink_0.4.1_x64-setup.exe) / [MSI](https://github.com/niocoders/uulink/releases/download/v0.4.1/UULink_0.4.1_x64_en-US.msi) |
| Linux x64 客户端 | [DEB](https://github.com/niocoders/uulink/releases/download/v0.4.1/UULink_0.4.1_amd64.deb) |
| Linux x86_64 服务端 | [静态二进制](https://github.com/niocoders/uulink/releases/download/v0.4.1/uulink-server-linux-x86_64) |
| Windows x86_64 服务端 | [EXE](https://github.com/niocoders/uulink/releases/download/v0.4.1/uulink-server-windows-x86_64.exe) |
| Android 控制端 | [CI 调试 APK 构建](https://github.com/niocoders/uulink/actions/runs/52307330821)（非正式签名应用，登录 GitHub 下载 Artifact） |

四个 Windows/Linux 构建和发布签名已通过；[数据库集成测试](https://github.com/niocoders/uulink/actions/runs/52307330663)、[Android 构建及 lint](https://github.com/niocoders/uulink/actions/runs/52307330821) 通过。实际设备安装、独立 systemd VM 升级/回滚、长时间运行及帧率/延迟仍需验收。不是 UU / ToDesk 同等级性能承诺。

## 一、功能概览

| 功能 | 当前支持及边界 |
|---|---|
| 服务端初始化 | 浏览器初始化向导，默认 SQLite，注册策略和网络设置 |
| Web 远程控制 | 浏览器画面、键鼠、组合键、显示器切换；WebSocket 中继与 WebRTC DataChannel，直连取决于实际网络 |
| 桌面客户端 | Windows/Linux Tauri 2；设备绑定、连接状态、画质配置、系统托盘及本机授权被控 |
| 画质与弱网 | JPEG 画面、最新帧优先、有界队列、动态画质/FPS；预设最高目标 120 FPS，4K/144Hz、硬件编解码未实测 |
| 多屏与隐私 | 多屏切换；隐私屏为软件遮罩，不等于硬件级黑屏 |
| 文件与剪贴板 | 受限共享目录与文本剪贴板；单文件 25 MiB 上限，禁止覆盖 |
| 全局管理 | 管理员独立后台、账号创建/停用/启用/重置、全站设备状态、审计、数据库和更新；管理员无权直接接管其他账号设备 |
| 数据库 | SQLite / MySQL / PostgreSQL，维护迁移保留账号、设备、审计等数据；非空目标拒绝覆盖，非在线热切换 |
| 一键更新 | Linux standalone systemd + 默认 SQLite 首次安装可信升级器后，管理后台验证官方签名、维护备份和回滚；客户端签名校验并明确确认安装 |
| Android | 手机控制电脑、触控板/拖动/文本输入；目前是控制端调试候选，不支持手机被控 |
| RDP | 旧式透明转发仅受信私网显式启用，默认关闭；不是公网安全隧道 |

## 二、服务端安装和重装

### 安装前

- Linux x86_64 标准独立部署使用 `/opt/uulink` 和 systemd，默认 TCP 9527。
- 首次安装只允许从本人信任的管理网络访问，建议防火墙/安全组仅允许内网、VPN 或指定管理地址，不要直接向全网开放管理和 RDP 端口。
- 已有部署升级、重装前须备份数据、配置、旧二进制和 systemd 单元，停用远程会话并安排维护窗口。不要直接覆盖旧目录。

### 全新 Linux 安装（固定 v0.4.1，签名校验）

新的 [签名安装脚本](scripts/install-server-signed.sh) 从官方 GitHub HTTPS 下载固定发行版；用本地可信公钥校验清单签名、二进制 SHA-256 与大小。先取得与维护者正式发行匹配的公开 PEM（绝不能上传私钥），再执行：

```bash
curl -fsSL https://raw.githubusercontent.com/niocoders/uulink/70073b043c45cca26095f01e9b5e4fbb6936e147/scripts/install-server-signed.sh -o install-server-signed.sh
# 审查脚本，确认 update-public.pem 为可信公开密钥
bash install-server-signed.sh --public-key update-public.pem --check-only
sudo bash install-server-signed.sh --public-key update-public.pem
```

默认只监听 127.0.0.1:9527，使用 SSH 隧道完成初始化；确有可信私网访问需要且已收窄防火墙/安全组时显式加 `--listen 0.0.0.0`（不会自动开放防火墙）。非默认端口加 `--port 实际端口`。脚本拒绝覆盖既有安装、服务、用户和更新器配置；重装须先备份并由管理员审查旧安装的迁出，不直接删除数据。原有 [install-server.sh](install-server.sh) 未验证发行签名且自动修改防火墙，仅保留供历史兼容审查，不建议运行在现有/生产服务器。

完成网页初始化（默认 SQLite）后，再按下一节启用后台签名更新。新安装脚本通过隔离模拟安装及签名篡改测试；真实 Linux systemd VM 验收仍待完成。

### 第一次启用后台系统更新（已有 Linux 服务）

若尚未安装升级器，其状态不会随 GitHub 发布自动改变。先确保服务健康、数据库已经初始化为默认 SQLite、准备**与 GitHub 正式发行匹配的本地可信公钥 PEM**（不是私钥）。下载正式标签中的两个脚本：

```bash
mkdir -p ~/uulink-updater && cd ~/uulink-updater
curl -fSL https://raw.githubusercontent.com/niocoders/uulink/v0.4.1/scripts/install-server-updater.sh -o install-server-updater.sh
curl -fSL https://raw.githubusercontent.com/niocoders/uulink/v0.4.1/scripts/uulink-upgrade-worker.py -o uulink-upgrade-worker.py
# 将可信 update-public.pem 放到当前目录，先审查两个脚本
sudo bash install-server-updater.sh --public-key update-public.pem --migrate-service-user
```

上面默认 dry-run，不修改服务。默认端口不是 9527 时需追加 `--port 实际端口`。确认检查通过、无既有升级器冲突且已准备维护窗口后，才在命令末追加 `--apply`。如果当前服务版本仍是 v0.4.0，已经配置的升级器可以首次执行官方签名升级：

```bash
sudo env UULINK_HEALTH_PORT=9527 /usr/bin/python3 /usr/local/libexec/uulink-upgrade-worker.py --manual-version 0.4.1 --confirm-maintenance
```

端口按实际修改；已运行 v0.4.1 时无需再次升级到相同版本。以后以全局管理员登录「系统更新」检查并点击确认升级，不是发布即强制静默安装。当前备份/回滚执行器支持标准 SQLite 部署，外部数据库、自定义路径、Docker、Windows 服务端需独立维护流程。

详细：[服务端升级及回滚](docs/server-upgrade.md) · [数据库迁移](docs/database-migration.md) · [客户端更新](docs/client-update.md)。

### Docker（可选，独立环境测试）

```bash
git clone --branch v0.4.1 https://github.com/niocoders/uulink.git
cd uulink
docker compose up -d
```

部署前审查 `docker-compose.yml` 中的端口映射；默认映射包含 RDP 端口段，非私网请移除未使用的映射、限制入口。Docker 不使用当前 systemd 升级器。

## 三、连接与客户端使用

1. 访问服务端 `http://服务器地址:9527` 或 HTTPS 域名，在受信网络完成初始配置及管理员创建。
2. 安装本机客户端，在连接设置录入服务器地址，登录账号、登记所属设备。开启被控须本机设备所有者明确授权。
3. 同一账号登录网页/客户端，选择已登记在线设备发起控制。设备主人的本机控制状态和停止能力应始终保留。
4. 支持显式 HTTP（例如 `http://192.168.1.20:9527`），非回环 HTTP 会要求风险确认；裸域名默认 HTTPS，不能静默降级。HTTP 传输认证信息及画面是明文，建议可信内网/VPN，公网使用 HTTPS/WSS。详见 [HTTP 兼容说明](docs/http-compatibility.md)。

## 四、数据库与管理后台

全局管理员可进入独立数据概览、用户管理、设备管理、审计、数据库维护和系统更新页面。普通账号只控制所属设备；管理员不是默认接管所有设备的角色。

数据库迁移前准备专用空目标库、安全备份和维护窗口。通过本地受限 DSN 文件配置 MySQL/PostgreSQL，禁止在公开页面提交数据库密码或直接修改 `db_mode`。迁移以源/目标数据一致性及健康检查为准，旧源库保留。见 [数据库迁移流程](docs/database-migration.md)。

## 五、项目架构及构建

```text
uulink/
├── server/              Rust / Axum / SQLx / 内嵌 Web UI
├── web-ui/              Vue 3 + TypeScript（Web / Tauri 复用）
├── client/              Rust + Tauri 2（桌面端）
├── android-controller/  Android Java 控制端
├── scripts/             签名升级器、测试、安装脚本
├── docs/                部署、运维、安全、性能与验证文档
└── .github/workflows/   多平台构建和签名发布
```

构建：`cd web-ui && npm ci && npm run build`；`cargo test --locked --manifest-path server/Cargo.toml`；Android 使用 Gradle 8.13 / JDK 17（见 [Android README](android-controller/README.md)）。

维护者可进入 [Actions → Build & Release](https://github.com/niocoders/uulink/actions/workflows/build-release.yml) 使用 `server_url` 预置服务器地址。留空 release_tag 只构建；发布新版本需匹配签名配置与版本，禁止重写已有 tag。版本采用 MAJOR.MINOR.PATCH，普通文档和代码提交不需要增加版本号，准备新发行时运行 `node scripts/check-version.mjs`。

## 六、完整文档

| 文档 | 链接 |
|---|---|
| 安装及服务端签名更新 | [服务端升级指南](docs/server-upgrade.md) |
| 客户端签名更新 | [客户端升级](docs/client-update.md) |
| 数据库初始化与维护迁移 | [数据库迁移](docs/database-migration.md) |
| HTTP/HTTPS 自建服务 | [连接兼容](docs/http-compatibility.md)、[连接安全](docs/connection-security.md) |
| 账号与权限 | [全局账号管理](docs/account-administration.md)、[管理员审计](docs/admin-audit.md)、[本机授权](docs/local-consent.md) |
| 性能与画质 | [实时性能](docs/realtime-performance.md)、[流策略](docs/stream-policy.md) |
| Android | [Android 控制端](android-controller/README.md) |
| 研发与验收 | [商用路线](docs/commercial-readiness.md)、[历史候选验收记录](docs/verification-0.4.1.md)、[贡献规则](AGENTS.md) |

候选阶段的历史记录保留用于追溯，不代表最新正式发布状态；以上正式发行与 CI 链接为当前可核对结果。

## License

[MIT](LICENSE)
