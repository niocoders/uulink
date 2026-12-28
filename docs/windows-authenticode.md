# Windows 客户端代码签名（Authenticode 候选）

## 与 v0.4.1 更新签名的区别

- 现有 `latest.json.sig` 验证 GitHub 更新清单及包的 SHA-256；它**不是** Windows Authenticode 发行者证书，不能消除 Windows “未知发布者”提示，也不能当作根证书安装。
- 正常发行应使用 Windows 已信任的公开 CA 签发的代码签名身份（微软 Artifact Signing Public Trust，或 CA 提供的符合要求的硬件/HSM 签名证书）。Windows 客户端不需要自行添加根证书，也不应绕过 SmartScreen、UAC 或 Defender。
- 可用的正式 CA 身份、证书和签名服务需要维护者独立申请、审核/授权、配置并承担可能的费用。本候选不创建云账号、不购买证书、不导入私钥、不修改客户端证书存储，不会把尚未实签的安装包标为 Authenticode 已签名。可信签名与 SmartScreen 的信誉判断也是两件事，首次发布仍可能显示提示。
- 如果真正需要访问私有 CA 签发的 HTTPS 服务端证书，按设备所属组织的管理流程明确授权后配置其私有信任；不能通过 UULink 安装器静默添加任意根证书，也不能禁用 TLS 校验。这不是代码签名功能。

## 安全构建方案

`scripts/build-windows-authenticode.ps1` 在独立干净 Windows x64 构建机器上生成临时 Tauri v2 配置；用官方 `bundle.windows.signCommand` 的 `%1` 文件参数调用 `scripts/windows-authenticode.ps1`，签名嵌入安装器的主程序及 NSIS/MSI。构建结束后再次验证主程序、两种安装包的可信链、预期发行者、时间戳，失败不上传。仅签安装器外层而不检查内含程序，不作为通过。

### 选项 A：Microsoft Artifact Signing（GitHub 托管 Windows runner，候选实验）

新增单独的 [Build verified Authenticode Windows client](../.github/workflows/windows-authenticode-build.yml) 手动工作流。它不参与现有更新清单签名的工作流，也**不发布 GitHub Release、不改 tag**。没有所需配置时会失败，不尝试自签或静默回退。普通无 Authenticode 的测试构建仍走现有工作流。

维护者需先按 [Microsoft Artifact Signing 文档](https://learn.microsoft.com/en-us/azure/artifact-signing/how-to-signing-integrations) 完成公开信任身份审核、Artifact Signing account、Public Trust certificate profile、专用 Entra workload identity，并把其权限限在该 profile 的 **Artifact Signing Certificate Profile Signer**。使用 [GitHub OIDC](https://learn.microsoft.com/en-us/azure/developer/github/connect-from-azure-openid-connect)，无需将私钥/PFX 或 Azure client secret 放进 GitHub。

先在该仓库创建并保护 GitHub Environment `windows-code-signing`：限制可部署分支为受保护的 `main`、要求独立发行审核者确认。Entra federated credential 只接受此仓库的该环境身份：`repo:niocoders/uulink:environment:windows-code-signing`。不要授权 fork、PR、任意分支或普通 CI 身份；不要依赖仅工作流中的 if 条件代替环境/分支保护。确认审核保护可用，审核代码及锁文件后才在此**环境**设置以下变量：

| Variable | 值 |
| --- | --- |
| `UULINK_WINDOWS_SIGNING_ENABLED` | 经审核配置完成后才设为 `true` |
| `UULINK_AZURE_CLIENT_ID` | 专用 Entra identity client ID |
| `UULINK_AZURE_TENANT_ID` | Tenant ID |
| `UULINK_AZURE_SUBSCRIPTION_ID` | Subscription ID |
| `UULINK_ARTIFACT_ENDPOINT` | 实际区域的 `https://<region>.codesigning.azure.net` |
| `UULINK_ARTIFACT_ACCOUNT` | 已审核 account name |
| `UULINK_ARTIFACT_PROFILE` | Public Trust profile name（不是测试 profile） |
| `UULINK_WINDOWS_PUBLISHER_SUBJECT` | 经独立可信渠道核对的完整证书 Subject（与 Windows 返回格式完全一致，不能为了让不明证书通过而改） |

另保留现有仓库级 `UULINK_UPDATE_PUBLIC_KEY_DER_BASE64` 变量，供应用自身的更新清单验证。两条签名链独立。

该候选工作流使用固定版本微软 SignTool / Artifact Signing Client NuGet 包、检查 NuGet 签名、通过 OIDC 登录，使用 Azure CLI 的临时凭证及受限区域 endpoint；签名使用 SHA-256 和微软 RFC3161 时间戳。只允许维护者手动从 `main` 输入确认词 `SIGN REVIEWED MAIN` 后构建；经真实验证的产物名为 `windows-authenticode-verified-candidate`。此配置需要真实 profile 和身份才能最终验收，当前没有配置或调用真实签名服务。

### 选项 B：CA/HSM 证书（维护者的专用隔离 Windows 构建机）

根据签发机构说明配置其硬件/云 HSM 签名驱动，在专用 Windows 构建机使用当前签名账户、仅供应商受保护的密钥。不要将个人日常办公机器或公开仓库可被 PR 调用的 self-hosted runner 作为签名机，不要导入测试根证书以强行通过验证。

已安装正规 Windows SDK SignTool、Node、Rust 项目版本，且当前用户 `My` 证书存储有经批准的 HSM/provider 代码签名身份后：

```powershell
$env:UULINK_WINDOWS_SIGN_PROVIDER = 'hsm'
$env:UULINK_WINDOWS_SIGNTOOL = 'C:\Path\To\Windows SDK\x64\signtool.exe'
$env:UULINK_WINDOWS_CERT_THUMBPRINT = '<approved certificate thumbprint>'
$env:UULINK_WINDOWS_PUBLISHER_SUBJECT = '<approved full certificate Subject>'
$env:UULINK_WINDOWS_TIMESTAMP_URL = '<your CA HTTPS RFC3161 TSA endpoint>'
$env:UULINK_UPDATE_PUBLIC_KEY_DER_BASE64 = '<existing manifest verification public key>'
# 从完整、已审核的干净代码检出目录运行
.\scripts\build-windows-authenticode.ps1
```

脚本按精确 thumbprint 选择证书，不导入、生成或读取私钥文件。需要 CA 的有效证书、拥有签名权限的提供商以及可用的时间戳服务器。也支持预先配置 Microsoft Artifact Signing 的本地 SignTool/dlib/metadata（`UULINK_WINDOWS_SIGN_PROVIDER=artifact-signing`、绝对路径 `UULINK_WINDOWS_ARTIFACT_DLIB`、`UULINK_WINDOWS_ARTIFACT_METADATA`；需先使用批准身份完成认证）。

## 发行前验收

1. 从已审核代码、干净 Windows runner 运行完整签名构建，检查日志中主程序和两个安装器均 Authenticode verified，且签名时间戳及预期身份一致。
2. 在未额外安装私有 CA 的干净 Windows 10/11 测试机，安装 NSIS/MSI 并查看安装器及安装后的主程序签名；验证 UAC/SmartScreen 实际提示、更新下载和安装路径。不得为测试修改 SmartScreen 或证书信任。
3. Windows 本机可用 `Get-AuthenticodeSignature -LiteralPath '<安装器完整路径>' | Format-List Status,SignerCertificate,TimeStamperCertificate` 核对签名，`Status` 应为 Valid，并核对实际发布者。可用 SDK 的 `signtool verify /pa /all /tw <file>` 检查认证链。
4. 在后续正式发布流程中集成同样的 Authenticode 成功门禁：先完成代码签名及验证，再生成/签现有更新清单，使清单哈希针对最终已签文件。不得在签完更新清单后改安装包。将该候选加入正式 release 之前，普通构建仍不得宣传为 Authenticode 已签。

测试工作流 [Windows Authenticode configuration checks](../.github/workflows/windows-authenticode-check.yml) 不使用签名身份或安装证书，只检查 PowerShell 语法、Tauri 配置和签名失败路径；不等同于真实签名、发布或干净 Windows 装机测试。

## 官方参考

- [Tauri v2 Windows Code Signing](https://v2.tauri.app/distribute/sign/windows/)
- [Tauri Windows 配置（signCommand）](https://v2.tauri.app/reference/config/)
- [Microsoft SignTool](https://learn.microsoft.com/en-us/windows/win32/seccrypto/using-signtool-to-sign-a-file)
- [Windows SmartScreen reputation](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation)
- [Windows Code signing options](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options)
