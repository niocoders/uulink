# Linux 服务端后台一键升级（候选）

## 支持边界
标准 standalone Linux x86_64 /opt/uulink + systemd + 默认 SQLite 数据布局。Docker、Windows 服务端、自定义数据库路径或外部数据库不会假装支持一键更新。当前开发分支需要完整平台 CI 与测试环境验收后才能正式发布。现有 v0.4.0 没有本后台 API，单纯安装升级器不能把它变成新版本。

## 首次部署可信签名
1. 在你自己的安全电脑离线生成专用 RSA 签名密钥，私钥不得发聊天、不得提交 Git。示例：`openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:3072 -out update-private.pem`；`openssl pkey -in update-private.pem -pubout -out update-public.pem`。设置私钥只允许本人访问。
2. 在 GitHub 仓库 Settings → Secrets and variables → Actions 中新增 secret `UULINK_UPDATE_SIGNING_KEY`，由你本人把私钥录入安全表单。另设置 repository variable `UULINK_UPDATE_PUBLIC_KEY_DER_BASE64`，值是同一 RSA 公钥的 PKCS#1 DER 单行 base64（参见 docs/client-update.md）。公开公钥通过可信渠道保存。CI 对正式发布的 latest.json（版本、固定文件名、SHA-256、大小）签名；没有密钥/签名的发布绝不自动执行。
3. 通过受信任的方式将对应版本中 `scripts/install-server-updater.sh`、`scripts/uulink-upgrade-worker.py` 与公钥放在服务器本地。先查看脚本及维护窗口，结束远控会话，确保标准数据目录；不使用 curl | bash。
4. 先 dry-run：`sudo bash install-server-updater.sh --public-key update-public.pem --migrate-service-user`。如果现有服务已使用非 root 专用用户，可以不传 migrate 参数。确认输出后才追加 `--apply` 运行。非默认端口加 `--port`。脚本不会改变防火墙；首次配置需要短暂停机。开始前核验原服务版本、初始化与 SQLite 状态；停止后重新检查链接/特殊文件、逐文件验证归档与二进制备份。任一后续失败会停服务、移除本次新增的升级配置、保留尝试后的数据目录、恢复原备份及健康检查；如果恢复失败，保留现场，不继续自动操作。极端断电或 SIGKILL 仍需人工恢复。已经存在的特定升级器配置会拒绝覆盖，不能直接重复执行。
5. 首次升级到包含本功能的新服务端须从经验证的正式发布安装；不要直接把未验证的候选二进制部署到生产。在首次安装执行器后，可由服务器管理员在确认无活跃会话且目标已正式签名发布时执行：`sudo env UULINK_HEALTH_PORT=9527 /usr/bin/python3 /usr/local/libexec/uulink-upgrade-worker.py --manual-version <正式版本号> --confirm-maintenance`（若安装时使用 `--port`，必须把此处 9527 换成同一个已经验证的端口；手动调用不会继承 systemd worker 的环境变量）。仅允许高于当前的官方签名版本，不执行远程脚本。之后新管理后台 “系统更新” 会显示执行器是否已配置、当前/最新版本、活动会话及真实状态。

## 管理后台
管理员点击检查，服务端只写入固定请求文件；独立 root-owned systemd 升级器查官方 GitHub Releases。检查时先验证签名清单，而非仅查看签名文件是否存在。管理员再次确认签名可用的新版本后，升级器校验公钥和签名清单、验证二进制摘要/大小、停服务并备份原二进制和 SQLite 配置/DB/WAL、逐文件比对备份完整性、原子更换二进制、检查启动和版本/初始化及实际 SQLite 引擎状态。失败恢复原二进制和数据并再次检查健康；失败尝试和备份均保留。后台不能提交脚本、URL 或 shell 命令。当前开始升级前必须没有活跃远控会话；升级期间拒绝新会话。

运维：`systemctl status uulink-updater.path`、`journalctl -u uulink-updater.service`。备份在 /var/backups/uulink（仅 root）。如果显示 rollback_failed，停止进一步更新并由管理员在本地确认备份、配置和健康状况。

## 验收与限制
新版本必须先在隔离 Linux VM 验证签名正确、签名失败、升级成功、服务启动失败回滚、数据完整性和有活跃会话的拒绝。任何生产升级前确认维护窗口、备份空间、真实目标数据库及服务版本。客户端仍需使用预置可信公钥的签名安装流程；在签名链和用户授权配置完成前仅检查版本，不自动安装。
