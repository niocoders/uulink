# UULink Android 控制端候选

Android Java 原生连接入口 + 受限 HTTP(S) WebView，复用服务端 Web 控制台。用户主动输入本人信任的 UULink 服务地址、登录所属设备账号。仅控制端，无被控、录屏、后台远控或辅助功能权限；无 JavaScript 原生桥；HTTPS 推荐；HTTP 必须在原生连接入口每次明确确认明文风险，之后 Web 页面登录仍需会话级确认。拒绝其他协议、混合内容、证书错误和跨来源（含协议或端口）顶层跳转。Android 清晰流量权限仅为兼容用户选定的 HTTP 服务，不能提供加密保护。

- 最低 Android 8（API 26），目标 API 36，JDK 17，Gradle 8.13、AGP 8.13.2。
- 使用 Android Studio 或 `gradle :app:assembleDebug :app:lintDebug`。CI 输出调试签名 APK 测试产物，不能视为正式签名发布。
- 移动控制页默认触控板模式：滑动移动光标，轻点才点击；右键及拖动需明确选择，也可切换直接触控。文本与远程剪贴板读取/复制分别确认。应用离开前台（onStop）时销毁当前 WebView，要求重新连接登录；不做后台自动重连。刷新前显示确认。原生 Android 文件选择/下载、MSTSC、全屏暂不提供，界面明确禁用对应操作。
- CI 覆盖 HTTP(S) 精确来源校验、触控数学和手势分类、APK 构建和 lint。真机仍待验证：横竖屏、实际光标移动及拖拽、WebRTC、系统键盘、剪贴板、断开会话、系统返回、后台行为。完整原生媒体解码后续独立实现。

Android 独立被控端只有在得到设备所有者明示同意、系统 MediaProjection 授权和可见的前台状态下才考虑。不可绕过系统授权。
