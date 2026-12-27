# v0.4.1 候选验证状态

基准 main e85cc440ac5e502ca61853893261b3d39ca95569；所有改动仅在 dot/commercial-hardening-0.4.1 分支、[草稿 PR #1](https://github.com/niocoders/uulink/pull/1)。没有发布正式版本或连接生产服务器。

## 已通过（截至本次增量）
- 版本一致性、Vue/TypeScript/Vite 生产构建、Linux x86_64 静态 MUSL 服务端、Windows 服务端、Windows NSIS/MSI 与 Linux DEB Tauri 客户端构建及单元测试，[CI 52147107727](https://github.com/niocoders/uulink/actions/runs/52147107727)。
- Android HTTPS 控制端 APK 构建及 lint，[CI 52147107686](https://github.com/niocoders/uulink/actions/runs/52147107686)。它不是 Android 被控端。
- 真实独立 PostgreSQL/MySQL/SQLite 迁移、回迁、账号 ID/哈希/Unicode/NULL/数据一致性、实际账号停用及 JWT 撤销、重新启用/重置密码、重启后权限保留；实时 HTTP/WS 推流策略下发、超限裁剪、伪造策略拒绝、在线更新，[CI 52152662946](https://github.com/niocoders/uulink/actions/runs/52152662946)。
- 独立本地 SQLite CLI 停机迁移，保留源库与一致性备份，重新登录/设备数据恢复成功。管理后台更新控制面隔离 HTTP/WS 测试覆盖匿名/非管理员拒绝、活跃会话门槛、非法/低版本请求、可信状态与重复请求。
- 客户端 RSA 公钥验证、拒绝篡改签名与非官方资源、签名验证后明确确认下载，Windows/Linux 单元测试通过；未安装真实签名发布。
- 实时发送队列有序、最新视频帧覆盖、数量/字节限额、溢出关闭连接，平台构建及单元测试通过。
- 升级执行器 9 项本地 Python 测试：真实临时 RSA 签名、签名清单与包校验、篡改、符号链接请求拒绝、逐文件归档比对、模拟成功与失败回滚、模拟 DB 切换及配置回滚。只使用合成数据和模拟 systemctl；未在真实生产或 systemd VM 完成整套升级。最新修改还需全量 CI。

## 发布门槛
- 候选 Windows/Linux 安装包、Android 控制端需实际设备安装、画面/键鼠、文件、剪贴板、弱网、WebRTC 直通/TURN、长时间运行验证。无法保证达到商用同类软件实测帧率和稳定性。
- 配置真实发布签名 secret/public variable、公钥信任链，在隔离 Linux VM 完成真正 systemd 一键升级/备份/回滚验收。当前标准 SQLite 自动程序升级候选；外部数据库切换已测试，但外部 DB 程序自动升级仍须专用备份恢复方案，不允许假装支持。
- Android 是控制端 APK 候选，未实现手机被控、原生媒体捕获及系统授权流程；禁止无提示被控。
- 未合并、未发布、未部署；不得直接把草稿构建部署到生产。

## 复现
`node scripts/check-version.mjs v0.4.1`
`cd web-ui && npm ci && npm run build`
`cd server && cargo test --locked`（真实多引擎使用独立 CI 测试库）
`python3 scripts/test_uulink_upgrade_worker.py`
完整 CI 见 [PR 检查](https://github.com/niocoders/uulink/pull/1/checks)。