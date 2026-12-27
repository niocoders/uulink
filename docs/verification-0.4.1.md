# v0.4.1 候选补丁验证

基准 main: e85cc440ac5e502ca61853893261b3d39ca95569。仅候选补丁，未合并或发布。

## 已通过
- 统一版本检查：0.4.1；错误的版本标签被拒绝。
- Vue TypeScript 类型检查与 Vite 生产构建。
- Rust 服务端 使用 1.101.0：4 项单元测试通过。
- 临时本地 SQLite 服务端：20 项真实 HTTP/WebSocket 测试（初始化、拒绝不支持的数据库、默认注册关闭、登录与管理角色、匿名注册拒绝、设备归属不可被其他用户覆盖、非所有者修改/删除/访问拒绝、管理员无自动控制权、默认 RDP 关闭、所属账号授权成功、会话信令）。测试使用随机虚拟账号与数据，未连接生产系统。
- 文件模块独立 Rust 测试：拒绝非单一文件名；完整 Tauri 客户端仍未构建。
- Git 补丁应用检查通过。

## 未验证
完整 Windows/Linux Tauri 构建和安装、真实设备远程画面/键鼠、更换显示器、P2P 直连与 TURN、RDP 可信内网、负载/弱网/长时间测试、签名更新。当前数据库实际仍是 SQLite；跨引擎迁移和切换尚未实现，不能用于生产迁移。

## 复现
`node scripts/check-version.mjs v0.4.1`
`cd web-ui && npm ci && npm run build`
`cd server && cargo test --locked`
将完整 Windows/Linux CI 产物及真机验收作为发布门槛。
