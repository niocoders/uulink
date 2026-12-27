# UULink Android 控制端候选

Android Java 原生连接入口 + 受限 HTTPS WebView，复用服务端 Web 控制台。用户主动输入本人信任的 UULink 服务地址、登录所属设备账号。仅控制端，无被控、录屏、后台远控或辅助功能权限；无 JavaScript 原生桥；拒绝非 HTTPS、混合内容、证书错误和跨来源顶层跳转。

- 最低 Android 8（API 26），目标 API 36，JDK 17，Gradle 8.13、AGP 8.13.2。
- 使用 Android Studio 或 `gradle :app:assembleDebug :app:lintDebug`。CI 输出调试签名 APK 测试产物，不能视为正式签名发布。
- 真机待验证：横竖屏、触屏坐标、长按拖拽、WebRTC 兼容性、剪贴板、断开会话、系统返回、后台行为。文件选择/下载及完整原生媒体解码后续独立实现。

Android 独立被控端只有在得到设备所有者明示同意、系统 MediaProjection 授权和可见的前台状态下才考虑。不可绕过系统授权。
