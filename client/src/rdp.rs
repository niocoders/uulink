use futures_util::{SinkExt, StreamExt};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_tungstenite::{connect_async, tungstenite::Message};

/// 检测本机 Windows RDP (3389) 是否已开启监听
pub async fn check_local_rdp_enabled() -> bool {
    tokio::time::timeout(
        Duration::from_millis(600),
        TcpStream::connect("127.0.0.1:3389"),
    )
    .await
    .map(|r| r.is_ok())
    .unwrap_or(false)
}

/// 一键开启本机 Windows 远程桌面 (3389) 并放行防火墙规则（需管理员权限）
pub fn enable_windows_rdp() -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        use std::process::Command;
        let reg = Command::new("reg")
            .args([
                "add",
                r"HKLM\SYSTEM\CurrentControlSet\Control\Terminal Server",
                "/v",
                "fDenyTSConnections",
                "/t",
                "REG_DWORD",
                "/d",
                "0",
                "/f",
            ])
            .output()
            .map_err(|e| format!("执行注册表命令失败: {e}"))?;
        if !reg.status.success() {
            return Err("权限不足，请右键以「管理员身份」运行 UULink 后重试".to_string());
        }
        let _ = Command::new("netsh")
            .args([
                "advfirewall",
                "firewall",
                "set",
                "rule",
                "group=remote desktop",
                "new",
                "enable=Yes",
            ])
            .output();
        let _ = Command::new("sc").args(["start", "TermService"]).output();
        Ok("已开启 Windows 远程桌面 (3389) 并放行防火墙".to_string())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err("仅 Windows 主机支持开启原生 RDP 3389".to_string())
    }
}

/// 在 Windows 控制端直接拉起微软原生 mstsc.exe 连接目标隧道地址
pub fn launch_local_mstsc(address: &str) -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        use std::process::Command;
        Command::new("mstsc")
            .arg(format!("/v:{}", address.trim()))
            .spawn()
            .map_err(|e| format!("启动 mstsc.exe 失败: {e}"))?;
        Ok(format!("已拉起原生 MSTSC 连接到 {}", address.trim()))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = address;
        Err("当前系统非 Windows，请下载 .rdp 文件并用 Microsoft Remote Desktop / FreeRDP 打开".to_string())
    }
}

/// 被控端透明桥接：将本机 127.0.0.1:<target_port> (3389) 实时桥接到服务端 WebSocket 隧道
pub async fn bridge_rdp_stream(ws_bridge_url: String, target_port: u16) {
    let Ok(mut local_tcp) = TcpStream::connect(("127.0.0.1", target_port)).await else {
        return;
    };
    let Ok((ws_stream, _)) = connect_async(&ws_bridge_url).await else {
        return;
    };

    let (mut ws_tx, mut ws_rx) = ws_stream.split();
    let (mut tcp_rd, mut tcp_wr) = local_tcp.split();

    let tcp_to_ws = async {
        let mut buf = vec![0u8; 32 * 1024];
        loop {
            match tcp_rd.read(&mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if ws_tx.send(Message::Binary(buf[..n].to_vec())).await.is_err() {
                        break;
                    }
                }
            }
        }
    };

    let ws_to_tcp = async {
        while let Some(Ok(msg)) = ws_rx.next().await {
            match msg {
                Message::Binary(data) => {
                    if tcp_wr.write_all(&data).await.is_err() {
                        break;
                    }
                }
                Message::Close(_) => break,
                _ => {}
            }
        }
    };

    tokio::select! {
        _ = tcp_to_ws => {},
        _ = ws_to_tcp => {},
    }
}
