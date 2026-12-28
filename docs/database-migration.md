# 数据库多引擎与维护迁移候选

## 实际能力
候选以 SQLx 连接池支持 SQLite、PostgreSQL 和 MySQL，而非只保存一个数据库模式字段。保留现有 users/devices 表、账号 ID、密码哈希、角色、备注、归属、时间和元数据。切换由独立维护任务执行：先连接并准备空目标、展示源库记录数；在维护窗口关闭服务、获取独占锁、源库 SQLite 一致性备份（外部源库必须已完成独立备份）、目标事务复制并逐项比较、提交后重新读回、再次确认源库未改变、原子更新配置、重启并核验新引擎健康状态。失败时旧源库保留，工作器恢复旧配置；不自动清空目标库。

## 私有目标配置
- 首次初始化仍使用 SQLite，不向公开安装向导提交外部数据库密码。
- PostgreSQL/MySQL 需运维人员预先建立**专用空数据库**和权限受限账号；远程连接必须配置可验证服务器身份的 TLS（PostgreSQL sslmode=verify-full，MySQL ssl-mode=VERIFY_IDENTITY）。
- 在服务端 data/db-profiles 下由本机专用服务用户创建 <name>.dsn 私有文件，权限 0600。内容为对应引擎的连接 URI，不提交 Git，不分享凭据，不回传网页。测试只可使用隔离本机测试库。
- SQLite 目标选新配置名称，自动使用 data/migration-targets/<name>.db；已有数据的目标拒绝覆盖。

## CLI（服务器本地维护）
停止 UULink 后，由其专用服务用户执行固定二进制（工作目录 /opt/uulink，UULINK_CONFIG 指向实际配置）。
`uulink-server db-plan postgres business` 仅验证并建立空目标架构，不写源数据。
`uulink-server db-migrate postgres business --confirm-maintenance` 迁移并核验后原子切换配置；外部源库需先独立一致性备份再加 `--backup-confirmed`。
`uulink-server db-migrate sqlite sqlite-return --confirm-maintenance --backup-confirmed` 回迁至一个新的 SQLite 目标，而不是覆盖原库（仅确认外部备份时执行）。
这些是维护命令，不是在线热切换。备份配置包含敏感认证材料，只能在本地私有目录保留。不得在实际业务库尝试未经验证的切换。

## Admin 管理后台
数据库页检测**真实运行引擎**、本机可用配置名、维护执行器状态。管理员选择目标，先准备空库并确认；有活跃远控会话时拒绝提交，维护期间阻止新连接。维护执行器停止服务、以非 root 服务用户调用固定迁移命令、不执行任意脚本或 SQL、重启健康验证失败时恢复旧配置。

## 限制及发布门槛
初始候选全量数据快照在内存中比较；大规模实时增量迁移/零停机不在当前范围。迁移窗口内必须保证源/目标为 UULink 专用库、禁止其他写入；目标存在数据严禁覆盖。外部源库的独立备份由管理员确认，源库保留并非备份的替代品。外部源库签名**程序升级**仍需独立的数据库原生备份/恢复流程，当前签名程序升级器仅支持 SQLite 安全备份，不对外部数据库自动升级。
需在隔离环境跑通真实 PostgreSQL/MySQL 与 SQLite 的迁移和回迁、主键序列、Unicode、NULL、故障与回滚，之后才允许实际部署。不把只编译成功视为真实多引擎已验证。

0.4.1 候选中的 `audit_events` 也随用户与设备进行逐条比较、备份、迁移及目标序列校正；目标存在审计记录时拒绝覆盖。
