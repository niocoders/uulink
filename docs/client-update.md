# 客户端签名更新候选（0.4.1）

- 后台只检测 GitHub 官方最新稳定版，忽略自建服务端提供的更新地址。编译时固定可信发布公钥；清单必须通过 RSA-PKCS#1 SHA-256 签名校验，且版本与 tag 一致。
- Windows NSIS 安装包与 Linux DEB 支持用户明确确认后下载。重新核验签名并限制资源地址、文件名、大小及 SHA-256；下载失败会删除临时文件。安装包只存入独立下载目录，不运行、不提权、不关闭远程会话。
- 部署维护者需在 GitHub Actions 私密配置中设置 RSA 2048 位或以上的签名私钥 secret `UULINK_UPDATE_SIGNING_KEY`，另在 repository variable `UULINK_UPDATE_PUBLIC_KEY_DER_BASE64` 设置同一密钥的 PKCS#1 RSA 公钥 DER base64（单行）。仅公钥可以公开；私钥不得写入仓库或聊天。发布流程验证公钥与私钥一致，不一致拒绝签名发布。无公钥构建可正常运行，但安全更新功能不可用。
- 从本机私有密钥派生公开值的示例：`openssl rsa -in release-signing-private.pem -RSAPublicKey_out -outform DER | base64 -w0`。不要使用测试公钥发布生产版本。轮换公钥需要先发行可信新客户端并安排过渡方案。
- 本阶段不是静默安装：完整自动安装及失败恢复需 Windows 安装器签名、Linux 软件包签名、实际系统测试和会话空闲策略；不得在未经用户确认时执行下载文件。真实签名发行需仓库所有者配置密钥，当前候选不发布版本。
