# UULink — 超轻量 Rust + Tauri v2 类 UU 远程控制软件（含 Web 网页直控 + Windows MSTSC 穿透）

[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)
[![Build & Release](https://github.com/niocoders/uulink/actions/workflows/build-release.yml/badge.svg)](https://github.com/niocoders/uulink/actions/workflows/build-release.yml)

纯自研、**MIT 开源商用友好**的超轻量级远程控制全栈系统：
- **服务端（Rust 单体，`axum + 内置 SQLite + 内嵌前端`）**：单文件约 **10 MB**，常驻内存仅 **~25 MB**，无需预先安装 MySQL / Redis / Nginx；启动后打开浏览器即可在页面上**一键自动安装**或**自定义数据库与网络配置**！
- **客户端（Rust + Tauri v2 + Vue 3）**：安装包仅 **~8–12 MB**（比 Electron 小 10 倍），常驻内存 **~40 MB**，原生实现多屏采集、高优先级键鼠控制、隐私屏、文件传输、剪贴板与系统托盘！
- **双模连接**：页面上每台在线设备同时支持 **🌐 网页在线控制（免装软件）** 与 **🪟 Windows 原生 MSTSC (RDP 3389) 加密穿透（一键下载 `.rdp` 或桌面端直拉 `mstsc.exe`）**！

---

## 核心功能矩阵（对标网易 UU 远程 + 微软原生 RDP）

| 功能 | 支持情况 | 说明 |
| :--- | :---: | :--- |
| **服务端网页初始化向导** | ✅ | 首次启动打开 `http://IP:9527`，支持 **⚡ 一键自动安装（SQLite 零依赖）** 或 **⚙️ 自定义配置（外部 MySQL/Postgres 连通性检测、STUN/TURN、注册策略）** |
| **网页在线直控所有设备** | ✅ | 无需安装客户端，浏览器登录即可实时操控远程桌面（Canvas 高速帧渲染 + 鼠标/键盘/滚轮/组合键） |
| **Windows MSTSC (RDP) 穿透** | ✅ | 服务端动态开辟加密隧道，网页一键下载 `.rdp` 文件双击直连，Windows 桌面端一键直拉 `mstsc.exe`，客户端自带一键开启本机 3389 远程桌面 |
| **UU 远程风格悬浮 HUD** | ✅ | 顶部毛玻璃控制条实时显示延迟(ms)/FPS/分辨率，支持办公真彩 4:4:4 / 4K 超清 / 144Hz 极速 / 弱网省流切换 |
| **多屏枚举与一键切屏** | ✅ | Rust 原生枚举所有物理/虚拟显示器，控制端一键切换 |
| **隐私屏（黑屏防窥）** | ✅ | 远程一键开启被控端全屏防窥遮罩，断开连接自动恢复 |
| **跨端文件传输 + 剪贴板** | ✅ | 远程目录浏览、文件上传下载、双向剪贴板同步 |
| **账号体系 + 设备管理后台** | ✅ | 多端设备自动绑定、自定义设备备注、无人值守密码、管理员全站设备一键接管与配置热更新 |

---

## 一、服务端 3 秒一键安装（Linux 全发行版通用，1核 512M 即可流畅运行）

> **国内云服务器（阿里云 / 腾讯云 / 华为云，强烈推荐直接复制下面这条，全程走镜像加速）：**
```bash
curl -fsSL https://gh-proxy.com/https://raw.githubusercontent.com/niocoders/uulink/main/install-server.sh | sudo MIRROR_PREFIX=https://gh-proxy.com/ bash
```

> **海外服务器：**
```bash
curl -fsSL https://raw.githubusercontent.com/niocoders/uulink/main/install-server.sh | sudo bash
```

> ⚠️ **云服务器必看**：安装完成后，请务必在阿里云/腾讯云控制台 **「安全组 → 入方向」** 放行 **TCP `9527`** 端口（以及 MSTSC 穿透所需的 **TCP `13389-13489`** 端口），然后在浏览器打开 **`http://你的公网IP:9527`** 即可！

### Docker 单容器部署（可选）
```bash
git clone https://github.com/niocoders/uulink.git
cd uulink
docker compose up -d
```

---

## 二、客户端下载与云端自定义打包

* 直接前往 [Releases](https://github.com/niocoders/uulink/releases) 下载：
  * **Windows x64**：`UULink_x.x.x_x64-setup.exe` / `.msi`（仅 ~10 MB）
  * **Linux x64**：`uulink_x.x.x_amd64.deb`
  * **服务端单文件**：`uulink-server-linux-x86_64` / `uulink-server-windows-x86_64.exe`
* **预置你自己的服务器地址打包**：进入仓库 **Actions → Build & Release UULink → Run workflow**，填入 `server_url`（如 `https://desk.example.com`）和 `release_tag`，云端自动编译发布！

---

## 三、项目架构

```text
uulink/
├── server/          # Rust 单体服务端 (axum + rusqlite bundled + rust-embed + MSTSC TCP 隧道)
├── web-ui/          # 极简 Vue 3 + TS 商用前端（安装向导 + UU 主控台 + 全屏 HUD + 管理台，同时供 Web 与 Tauri 复用）
├── client/          # Rust + Tauri v2 原生客户端（xcap 多屏采集 + enigo 键鼠 + RDP 桥接 + 隐私屏 + 文件 + 剪贴板 + 系统托盘）
├── install-server.sh
├── Dockerfile & docker-compose.yml
└── .github/workflows/build-release.yml
```

## License

MIT License
