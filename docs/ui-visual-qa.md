# UULink 工作空间 UI 视觉验收（0.4.2 候选）

此分支仅改进 Web/Vue 与 Tauri 共同使用的工作空间，不改变服务端接口、被控授权、更新签名、数据库及远控协议，也不提高版本号或发布安装包。

- 统一现代蓝灰色视觉系统、按钮/输入框/状态标记、桌面侧边导航与移动端底部导航。
- 全局管理后台：总览卡、实际在线率、系统信息、横向可滚动的二级导航，以及可搜索的设备与用户表格。数据读取失败时不会用默认值冒充真实状态。
- 普通工作空间：本机被控与发起连接分离、最近连接操作、设备在线/离线筛选、设备读取/操作错误反馈、设置/登录/初始化界面。保留现有本机被控显式授权与暂停入口。
- 移动端：可滚动的设置二级导航、优先显示远控连接入口、隐藏 Android 不支持的 MSTSC 功能、改善触控按钮布局。

## 验收命令

```bash
cd web-ui
npm ci
npm run build
```

浏览器烟雾测试使用真实应用的构建产物和合成 API 数据，**不得在正式服务器上运行**；可选 Playwright 依赖不进入生产构建或锁文件。

```bash
# 在隔离的工作副本内
npm install --no-save --package-lock=false playwright
npx playwright install chromium
npm run preview -- --host 127.0.0.1 --port 4179 --strictPort
# 另一终端（同一目录）
UULINK_UI_SCREENSHOT_DIR=/tmp/uulink-ui-previews node tests/ui-smoke.cjs
```

已有兼容 Chromium 时设置 `UULINK_UI_TEST_CHROMIUM` 指向其可执行文件即可。仅允许回环地址（默认 `http://127.0.0.1:4179`）；测试拦截 API 并生成合成响应，截图明确标注合成演示数据。截图目录可省略。

本次候选在合成数据下验证：
- 1440×900 管理后台登录、角色入口、真实派生在线率、设备搜索、用户列表、系统更新签名门禁按钮状态。
- 960×640 桌面与 840×560 最小桌面工作空间、普通账号不显示管理后台、设备筛选与离线按钮状态。
- 390×844 模拟 Android 控制端、设置、管理员、初始化及读取失败状态；已检查主页面无横向溢出。
- 页面运行无未处理 JavaScript 异常，`vue-tsc` 与 Vite 生产构建通过。

上述测试为真实 Chromium 渲染与交互检查，API、Tauri bridge 和 Android user agent 使用测试替身。尚未验证真实 Windows/Linux Tauri 系统窗口、Android WebView 真机、真实服务器和远程画面性能。未连接生产设备、未执行带副作用的远控或全局管理请求。
