# UULink Android 控制端候选

Android Java 原生连接入口 + 受限 HTTP(S) WebView，复用服务端 Web 控制台。用户主动输入本人信任的 UULink 服务地址、登录所属设备账号。仅控制端，无被控、录屏、后台远控或辅助功能权限；无 JavaScript 原生桥；HTTPS 推荐；HTTP 必须在原生连接入口每次明确确认明文风险，之后 Web 页面登录仍需会话级确认。拒绝其他协议、混合内容、证书错误和跨来源（含协议或端口）顶层跳转。Android 清晰流量权限仅为兼容用户选定的 HTTP 服务，不能提供加密保护。

- 最低 Android 8（API 26），目标 API 36，JDK 17，Gradle 8.13、AGP 8.13.2。
- 使用 Android Studio 或 `gradle :app:assembleDebug :app:lintDebug`。CI 输出可直接安装的调试签名 APK 测试产物，不能视为正式签名发布。原生入口与网页控制台风格保持一致，User-Agent 版本由构建版本生成。
- 移动控制页默认触控板模式：滑动移动光标，轻点才点击；右键及拖动需明确选择，也可切换直接触控。文本与远程剪贴板读取/复制分别确认。应用离开前台（onStop）时销毁当前 WebView，要求重新连接登录；不做后台自动重连。刷新前显示确认。原生 Android 文件选择/下载、MSTSC、全屏暂不提供，界面明确禁用对应操作。
- CI 覆盖 HTTP(S) 精确来源校验、触控数学和手势分类、APK 构建和 lint。真机仍待验证：横竖屏、实际光标移动及拖拽、WebRTC、系统键盘、剪贴板、断开会话、系统返回、后台行为。完整原生媒体解码后续独立实现。

Android 独立被控端只有在得到设备所有者明示同意、系统 MediaProjection 授权和可见的前台状态下才考虑。不可绕过系统授权。

## 下载测试 APK

在仓库 Actions 中打开对应源码提交的 **Android controller candidate** 成功运行，下载名为 `uulink-android-controller-debug` 的 artifact。解压后得到：

- `UULink-Android-Controller-<版本>-<提交短 SHA>-debug.apk`（安装文件）
- `metadata.json`（包名、版本、实际构建提交 SHA、签名证书 SHA256、APK SHA256 和权限）
- `SHA256SUMS`（下载完整性核对）

CI 使用 Android SDK 的 aapt 和 apksigner 验证包名、版本、权限范围、签名及调试状态，检查失败不交付 APK。该 APK 使用调试签名，只供测试；不同构建的调试证书可能不同，在相同包名上无法覆盖安装时需要先评估、备份测试数据后手动卸载旧测试包。不能把调试包作为稳定自动更新，无需为安装 APK 导入系统受信根证书。Android 可能要求用户针对下载来源授予“安装未知应用”权限，请由设备所有者手动确认。

调试 APK 只包含连接外部 UULink 服务端的控制端壳，不包含完整 Rust 服务或网页前端；网页更新需要部署对应的新版服务器，因此仅更新 APK 不一定能看到远程控制页面的全部 UI 改动。

## 维护者签名的 Android 正式候选 APK

Android 包签名与服务端更新清单 RSA 签名及 Windows Authenticode 是三种不同用途。现有维护者 keystore 私钥务必有离线备份，不能放进 Git、聊天或 APK。不得复用其他产品的私钥；已正式发行的包需使用同一签名身份及递增 versionCode 才能覆盖升级。

1. 在 GitHub 仓库 Settings → Environments 创建 `android-release-signing`，限制部署分支为 main，配置受信任维护者审批（阻止自审，如可用）。
2. 在该环境配置 secret：
   - `UULINK_ANDROID_RELEASE_KEYSTORE_BASE64`：维护者持有的 JKS/PKCS12 文件的 base64（敏感）。
   - `UULINK_ANDROID_RELEASE_KEYSTORE_PASSWORD`。
   - `UULINK_ANDROID_RELEASE_KEY_ALIAS`。
   - `UULINK_ANDROID_RELEASE_KEY_PASSWORD`。
3. 环境变量 `UULINK_ANDROID_RELEASE_CERT_SHA256`：同一签名证书公开 SHA-256 指纹（64 位十六进制，不含空格/冒号）。从维护者可信副本核对，并非 APK 内自报的指纹。
4. 仅在 reviewed main 的 Actions 中手动运行 **Android signed release candidate**。这一独立 workflow 构建 unsigned APK，再 zipalign → apksigner，用环境密码参数签名，验证签名证书与配置公开指纹一致，检查包名、版本、权限及非 debug 状态。缺少配置或证书不匹配直接失败，不发布。
5. 下载并验收名为 `uulink-android-controller-signed-candidate` 的 artifact，再由维护者决定正式发行；不得把候选工作流误认为自动上传 GitHub Release。工作流尚无真实维护者 key 的实际签名验收。

官方参考：[Android 命令行构建](https://developer.android.com/build/building-cmdline)、[apksigner](https://developer.android.com/tools/apksigner)、[zipalign](https://developer.android.com/tools/zipalign)。
