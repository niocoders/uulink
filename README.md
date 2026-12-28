# UULink — Rust + Tauri 远程桌面

MIT 许可；面向合法、经设备所有人授权的自部署远程办公与技术支持。Rust/Axum 服务端、Vue 3 网页、Rust/Tauri 原生客户端。

> **v0.4.1 候选补丁**：此分支包含安全与稳定性调整，尚需 CI 和真实设备回归。已有 v0.4.0 安装包见 [Releases](https://github.com/niocoders/uulink/releases)。禁止把源码中未验证的功能宣传为商用就绪。

## 能力与限制

| 模块 | 当前范围 |
|---|---|
| 账号与控制 | 登录账号登记设备；仅设备所属账号控制；跨账号需额外经同意的未来授权流程。全局管理员查看管理全站信息，管理不等于自动接管。 |
| Web 远控 | 浏览器 Canvas、JPEG 流、键鼠、显示器选择；WebSocket 中继与 WebRTC DataChannel，实际直连或 TURN 取决于网络。 |
| 画质 | JPEG 原始分辨率、软件编码、预设帧率最高目标 120 FPS；4K/144Hz、硬件编解码尚未实测。 |
| RDP | 旧式透明转发仅在可信私有网络中显式开启，默认禁用；不推荐直接公网暴露。 |
| 文件 | 本机用户下载目录（或 Home）下 UULink Transfers，共享范围受限、25 MiB 上限、禁止覆盖；分块续传待实现。 |
| 更新 | 只检查 GitHub 官方版本；未启用可信签名链前不自动执行安装包。 |
| 数据库 | 候选增加 SQLx SQLite / PostgreSQL / MySQL 多引擎与停机迁移、目标验证、旧库保留；真实外部引擎 CI 与维护切流尚待验收。 |
| 管理台 | 管理员默认进入全局后台；概览、用户查询、设备状态、基础配置。角色生命周期和审计待实现。 |
| 客户端 | Windows 桌面安装包、服务端 Linux/Windows；Linux 客户端需要当前 CI 验证，macOS 不在本阶段承诺范围。 |

## 构建及运维

查看 [工程路线](docs/commercial-readiness.md) 与 [仓库规则](AGENTS.md)。每次提交不自动发布新版本，版本号按 MAJOR.MINOR.PATCH 统一，准备发布时运行 `node scripts/check-version.mjs`。

仅在本人或明确有权管理的服务器和设备上安装。生产环境请以 HTTPS/WSS 反向代理及可信网络隔离为前提，禁止直接暴露未加固的管理端口。首次安装请在受信网络中完成，默认关闭开放注册。RDP 要求管理员在可信内网显式配置私有监听地址；没有配置时保持关闭。

数据库初次初始化使用 SQLite；多引擎切换须按 [维护迁移流程](docs/database-migration.md)，禁止直接改 db_mode 字段。外部数据库的正式自动程序升级仍待原生备份验证。

已有安装脚本和容器配置可供自行审查：[`install-server.sh`](install-server.sh)、[`docker-compose.yml`](docker-compose.yml)。正式发布需 Windows 及 Linux 适用构建和测试全部通过。

## License

[MIT](LICENSE)
