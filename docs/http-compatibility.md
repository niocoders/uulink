# 自建服务 HTTP 兼容（v0.4.1）

- Windows/Linux 客户端、服务端内嵌 Web 控制页、Android 控制端均允许用户明确选择 HTTP 或 HTTPS。例：`http://192.168.1.20:9527` / `https://desk.example.com`。桌面无协议的数字 IP 或 localhost 默认 HTTP，裸 DNS 默认 HTTPS；若 DNS 服务没有 TLS，请显式写 `http://`。不会自动降低协议。
- 非回环 HTTP 使用会话级、精确来源（协议、主机、端口）风险确认。拒绝时不发送登录、初始化、控制请求、不停止旧被控、不保存新服务器。未确认也只允许无凭据健康状态探测。客户端本机被控需另行授权。
- HTTP 会暴露认证凭据、控制票据、画面、输入等。推荐可信内网/VPN；公网请配置 HTTPS。若通过浏览器 HTTPS 页面切换到 HTTP 服务，浏览器可能阻止混合内容；直接访问目标 HTTP 网页或使用原生客户端。
- Android 原生连接入口对 HTTP 单独确认；Web 登录仍遵守相同会话策略。拒绝跨来源顶层跳转及 TLS 证书错误。不绕过系统权限。
- 更新安全独立：官方发布下载仍只走 GitHub HTTPS、公钥/签名/哈希，不允许自建 HTTP 地址提供安装包。正式 release 必须有仓库维护者配置的匹配 RSA 签名秘钥及公钥变量，否则仅可构建测试产物。
- CI 覆盖来源解析、风险确认存储、原设置失败保护、Rust 本机来源门禁、Android Java 来源规则、真实 HTTP/WS 服务端测试。实际 Windows/Linux/Android 外部 HTTP 网络连接需在用户授权测试设备与可信 LAN/VPN 中验收。
