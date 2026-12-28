# 远控连接类型与自动回退（0.4.2 候选）

## 默认连接策略

- 先建立短期一次性远控票据和认证 WebSocket 会话，在 `session_ready` 后立即协商 WebRTC，ICE 策略为 `all`（直接候选优先，允许配置的 TURN）。不要求用户手动切换网络模式。服务端中继可先提供画面，WebRTC 开始实际输出画面后优先显示它。
- WebRTC 协商 / 首帧最长 10 秒；实际画面停滞 4 秒或连接明确失败时，发送授权会话的 `p2p_stop`，关闭 RTC 通道，由服务端的 WebSocket 中继继续传递画面。重连会话后重新协商 P2P。短暂中断在帧停滞时限内允许恢复，避免无限黑屏。
- WebSocket 仍提供信令、可靠键鼠/拖动/滚轮和文件等操作；只有自由光标移动允许使用活跃的 RTC DataChannel。回退仅移除当前 viewer 的 RTC 授权，不会获得其他 viewer 的控制权。
- 新版本浏览器与旧版本主机在 WebRTC 关闭时仍可依赖标准通道关闭回退，但立即通知主机的 `p2p_stop` 需要服务端与被控主机同时更新。

## HUD 状态定义

| 状态 | 实际含义 |
|---|---|
| P2P 协商中 | 正在 ICE/SDP 协商，尚无可确认 WebRTC 视频 |
| WebSocket 中继 · P2P 协商中 | 当前画面来自服务端 WS，后台仍尝试 WebRTC |
| P2P 直连 | 当前实际绘制 WebRTC 帧，统计所选候选对的双方为 host/srflx/prflx，没经过 TURN |
| TURN 中继 | 当前实际绘制 WebRTC 帧，所选候选对至少一端为 relay |
| WebRTC · 链路未确认 | 收到并绘制 RTC 帧，但浏览器未提供可确认的所选 ICE 路径。不会误称直连 |
| WebSocket 中继 | 当前实际绘制由服务端 WS 中继的帧 |
| 等待 WebSocket 中继 | RTC 失败/停滞后已停止 RTC，尚未渲染 WS 画面 |

路径按 `RTCPeerConnection.getStats()` 中 `transport.selectedCandidatePairId` 查找实际候选对；仅在旧浏览器没有此字段时用唯一明确 selected/nominated 且 succeeded 的候选对，歧义/缺失/过期均显示未确认。不会显示 ICE IP 地址、账号或 TURN 凭据。HUD 的 ICE RTT 使用实际所选 pair 的 currentRoundTripTime；WebSocket RTT 为控制端到服务端的 ping/pong，不是远端设备端到端操作延迟。FPS 是实际成功绘制帧数除以采样时间，不是设置目标。

## 验收

- `node --test scripts/test_transport_status.mjs`（选中 ICE 对分类、歧义/缺失、RTT、状态、超时）
- `cargo test --locked --manifest-path client/Cargo.toml p2p::tests`（早到候选缓冲、上限和撤销隔离）
- `scripts/test_stream_policy.py` 隔离 WS 测试验证 fallback 消息不能伪造其他 viewer id，原有 WS 会话继续可用。
- Windows/Linux 桌面、服务端及 Android 控制端复用相同 Web UI 实现。独立真机测试仍需覆盖同 LAN、跨运营商 NAT、TURN（UDP/TCP/TLS）、强制阻断 ICE、WebKit/Android WebView、断网和恢复。候选未宣称真实公网直连率或端到端延迟。
