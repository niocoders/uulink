# UULink v0.4.1 商用化候选验收

基准 main `e85cc440ac5e502ca61853893261b3d39ca95569`（v0.4.0），所有改动仅在 `dot/commercial-hardening-0.4.1` 和 [草稿 PR #1](https://github.com/niocoders/uulink/pull/1)。不逐提交增加版本，不发布正式版本，不连接生产服务器。

## 已验证的候选功能

| 范围 | 实现与验证 | 尚未验证 / 限制 |
|---|---|---|
| 服务端及桌面构建 | Linux 静态 MUSL、Windows 服务端、Windows Tauri NSIS/MSI、Linux DEB；Vue/TS/Vite、版本同步、Rust 单元测试 | 实际设备上的安装、长期运行和性能 |
| 全局管理 | 独立全局管理、账号创建/禁用/启用/重置、JWT 撤销及重启持久化、审计权限和分页、会话时间与 ID | 多租户、完整 RBAC/MFA、RDP 审计、防篡改集中审计 |
| 真实数据库 | SQLx SQLite/PostgreSQL/MySQL 实际独立数据库测试、双向迁移、账号哈希、主键、Unicode、NULL 和审计数据一致性；目标非空拒绝、源库保留 | 真实生产容量压测、外部数据库一致性备份接入、外部 DB 自动程序升级 |
| 安全与控制 | 登录和所属账号登记、单次短期 WS 票据、拒绝重放/跨账号/伪造信令，启动被控需本机明确允许，退出释放键鼠状态，P2P 状态隔离 | 真实物理输入、RDP 实测、跨账号独立授权 |
| 性能 | 有界可靠发送队列和单最新视频帧，分片/晚帧限制，服务端 FPS/JPEG/码率目标策略及超限裁剪，真实 WS 测试 | 仍以 JPEG 为主，未测 GPU/H.264/H.265、端到端延迟、FPS 和带宽 |
| 服务端更新 | 标准 Linux systemd /opt/uulink + SQLite，签名固定版本、备份逐文件校验、更新与失败回滚；首次安装脚本 7 项本地模拟测试，通过的升级执行器 9 项本地测试 | 真实 systemd VM 升级和断电恢复、发布签名密钥及正式发行 |
| 客户端更新 | 官方签名清单、固定公钥、下载哈希校验；Windows 安装前暂停被控及关闭控制、再次验证、原生确认后可见启动安装器；Linux DEB 手动安装 | 真实官方签名发行安装、系统代码签名、自动回滚、无感静默安装 |
| Android | HTTPS 原生控制入口、来源校验、触控板与直接触控、显式拖动/右键、文本与剪贴板、离开前台结束控制，APK 构建和 lint，手势与来源测试 | 真机测试、原生媒体解码、手机被控、Android 正式签名、文件选择与下载 |

最后已通过的完整功能提交 `eb4ae28cf80e3d95601b9c99a7c5e18ed0839ee9`：
- [完整 Windows/Linux 服务端及客户端 CI 52179624807](https://github.com/niocoders/uulink/actions/runs/52179624807)（发布步骤跳过）。
- [三个数据库、HTTP、WebSocket 集成测试 52179624794](https://github.com/niocoders/uulink/actions/runs/52179624794)。
- [Android APK/lint、Java HTTPS origin、Node 触控手势 52179624787](https://github.com/niocoders/uulink/actions/runs/52179624787)。
- 首次升级器 bootstrap 脚本更新后的 7 项隔离模拟及执行器 9 项在临时测试目录已通过；提交级 CI 以 [PR Checks](https://github.com/niocoders/uulink/pull/1/checks) 为准。

## 发布前实际验收（以下不是已完成）

1. **隔离 Linux VM**：准备与生产同系统、标准目录、测试账号和含数据的 SQLite；通过可信渠道配置专用 RSA 公钥，私钥仅仓库维护者保存。dry-run、维护窗口、备份空间；确认无活跃远控后安装执行器。先测试签名错误/包篡改/低版本拒绝，再测试真实签名新版本成功和故意启动失败恢复。核对账号、设备、审计、密码登录与原数据，检查 systemd 单元和日志。确认外部数据库不会误触发程序更新。
2. **数据库与后台**：三个隔离数据库逐个迁移、重启/回迁、非空目标拒绝、错误 TLS/凭据不泄露、维护窗口无会话；实际账号与审计记录一致。生产 DB 独立备份与恢复演练完成后方可切换。
3. **Windows/Linux 客户端**：双机真实授权，100 次连接/断开、被控本机状态与停止、键鼠拖动/组合键/断线释放，多屏坐标、共享目录与文件大小边界、剪贴板确认。弱网、WebRTC 直连/TURN/中继回退。Windows 可见安装流程、取消、篡改、活跃会话拒绝与不可升级签名。Linux 通过包管理器。
4. **Android 真机**：Android 8–最新版本至少 2 台系统，横竖屏、软键盘、触控板点击/拖拽、直接触控、前后台、锁屏、系统返回、剪贴板许可和 WebRTC 兼容性；实际确认后台断开。当前手机被控不可用。
5. **商用验收数据**：设备、GPU、系统、网络、采集编码、P50/P95 操作到画面延迟、FPS、码率、CPU/内存，24h 长连/重连与错误率。目标为良好网络 1080p/60、延迟 <100ms；不是当前实测承诺。未满足前不宣传同级性能。
6. 只在上述关键门槛通过、维护者配置真实签名及确认发布后，合并受审查 PR、制作真实签名发行、测试环境升级，最后进入生产维护窗口。当前候选不做正式发布。

## 复现
- `node scripts/check-version.mjs v0.4.1`
- `cd web-ui && npm ci && npm run build`
- `cargo test --locked --manifest-path server/Cargo.toml`（真实外部引擎以隔离 CI 为准）
- `bash -n scripts/install-server-updater.sh`
- `python3 scripts/test_install_server_updater.py`
- `python3 scripts/test_uulink_upgrade_worker.py`
- `node --test scripts/test_touch_controller.mjs`
- Android 在 Android Studio 或 Gradle 8.13 中构建并执行 lint，参见 android-controller/README.md。
