use crate::auth::decode_token;
use crate::state::AppState;
use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path, Query, State,
    },
    http::{header, HeaderMap, StatusCode},
    response::IntoResponse,
    Json,
};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use uuid::Uuid;

#[derive(Deserialize)]
pub struct CreateTunnelReq {
    #[serde(default)]
    pub public_host: String,
    #[serde(default = "default_rdp_port")]
    pub target_port: u16,
    #[serde(default)]
    pub password: String,
}

fn default_rdp_port() -> u16 {
    3389
}

/// 为指定在线 Windows 设备开辟临时 MSTSC (RDP) 透明转发端口（支持账号 Token 免密或设备验证码鉴权）
pub async fn create_rdp_tunnel(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(device_id): Path<String>,
    Json(req): Json<CreateTunnelReq>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let Some(host_ref) = state.hosts.get(&device_id) else {
        return Err((
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "目标设备不在线，无法建立 MSTSC 隧道" })),
        ));
    };
    let host_tx = host_ref.tx.clone();
    drop(host_ref);

    // 鉴权：本人账号 / 管理员 Token，或者设备访问密码匹配
    let dev_rec = state
        .require_db()
        .await
        .ok()
        .and_then(|db| db.get_device(&device_id).ok().flatten());

    let mut allowed = false;
    if let Some(auth_hdr) = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
    {
        if let Some(tok) = auth_hdr
            .strip_prefix("Bearer ")
            .or_else(|| auth_hdr.strip_prefix("bearer "))
        {
            let secret = state.config.read().await.jwt_secret.clone();
            if let Ok(claims) = decode_token(tok.trim(), &secret) {
                if claims.role == "admin"
                    || dev_rec.as_ref().and_then(|d| d.owner_id) == Some(claims.sub)
                {
                    allowed = true;
                }
            }
        }
    }
    if !allowed {
        match &dev_rec {
            Some(d) if d.access_password.is_empty() || d.access_password == req.password => {
                allowed = true;
            }
            None => allowed = true,
            _ => {}
        }
    }
    if !allowed {
        return Err((
            StatusCode::FORBIDDEN,
            Json(json!({ "error": "设备验证码错误，或请先登录设备所属账号" })),
        ));
    }

    // 优先在 13389-13489 端口段内绑定（便于云服务器安全组集中放行），否则回退随机端口
    let mut listener_opt = None;
    for port in 13389u16..=13489u16 {
        if let Ok(l) = TcpListener::bind(("0.0.0.0", port)).await {
            listener_opt = Some(l);
            break;
        }
    }
    let listener = match listener_opt {
        Some(l) => l,
        None => TcpListener::bind("0.0.0.0:0").await.map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": format!("分配隧道端口失败: {e}") })),
            )
        })?,
    };
    let assigned_port = listener.local_addr().map(|a| a.port()).unwrap_or(13389);

    let tunnel_id = Uuid::new_v4().to_string();
    let target_port = if req.target_port == 0 {
        3389
    } else {
        req.target_port
    };

    let state_clone = state.clone();
    let tid_clone = tunnel_id.clone();
    let dev_clone = device_id.clone();
    tokio::spawn(async move {
        let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(600);
        loop {
            let accept_res = tokio::time::timeout_at(deadline, listener.accept()).await;
            let Ok(Ok((mut tcp_stream, _peer))) = accept_res else {
                break;
            };
            let conn_id = Uuid::new_v4().to_string();
            let (to_tcp_tx, mut to_tcp_rx) = mpsc::unbounded_channel::<Vec<u8>>();
            let (from_tcp_tx, from_tcp_rx) = mpsc::unbounded_channel::<Vec<u8>>();

            state_clone
                .rdp_streams
                .insert(conn_id.clone(), (to_tcp_tx, Some(from_tcp_rx)));

            let _ = host_tx.send(Message::Text(
                json!({
                    "type": "rdp_open",
                    "tunnel_id": tid_clone,
                    "conn_id": conn_id,
                    "target_port": target_port
                })
                .to_string(),
            ));

            let state_inner = state_clone.clone();
            let cid_inner = conn_id.clone();
            tokio::spawn(async move {
                let (mut rd, mut wr) = tcp_stream.split();
                let write_fut = async {
                    while let Some(chunk) = to_tcp_rx.recv().await {
                        if wr.write_all(&chunk).await.is_err() {
                            break;
                        }
                    }
                };
                let read_fut = async {
                    let mut buf = vec![0u8; 32 * 1024];
                    loop {
                        match rd.read(&mut buf).await {
                            Ok(0) | Err(_) => break,
                            Ok(n) => {
                                if from_tcp_tx.send(buf[..n].to_vec()).is_err() {
                                    break;
                                }
                            }
                        }
                    }
                };
                tokio::select! {
                    _ = write_fut => {},
                    _ = read_fut => {},
                }
                state_inner.rdp_streams.remove(&cid_inner);
            });
        }
        tracing::info!("RDP 隧道已回收: device={dev_clone} port={assigned_port}");
    });

    let cfg = state.config.read().await;
    let display_host = if !req.public_host.trim().is_empty() {
        req.public_host.trim().to_string()
    } else if !cfg.public_url.is_empty() {
        cfg.public_url
            .trim_start_matches("https://")
            .trim_start_matches("http://")
            .split(':')
            .next()
            .unwrap_or("127.0.0.1")
            .split('/')
            .next()
            .unwrap_or("127.0.0.1")
            .to_string()
    } else {
        "127.0.0.1".to_string()
    };

    let address = format!("{display_host}:{assigned_port}");
    Ok(Json(json!({
        "ok": true,
        "tunnel_id": tunnel_id,
        "host": display_host,
        "port": assigned_port,
        "address": address,
        "mstsc_cmd": format!("mstsc /v:{address}"),
        "rdp_download_url": format!("/api/devices/{device_id}/rdp-file?address={address}"),
        "expires_in_secs": 600
    })))
}

pub async fn ws_rdp_bridge(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
    Path(conn_id): Path<String>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_rdp_bridge(socket, state, conn_id))
}

async fn handle_rdp_bridge(socket: WebSocket, state: AppState, conn_id: String) {
    let entry = state.rdp_streams.get_mut(&conn_id).and_then(|mut v| {
        let to_tcp = v.0.clone();
        let from_tcp = v.1.take()?;
        Some((to_tcp, from_tcp))
    });

    let Some((to_tcp_tx, mut from_tcp_rx)) = entry else {
        return;
    };

    let (mut ws_tx, mut ws_rx) = socket.split();

    let send_task = tokio::spawn(async move {
        while let Some(bytes) = from_tcp_rx.recv().await {
            if ws_tx.send(Message::Binary(bytes)).await.is_err() {
                break;
            }
        }
    });

    while let Some(Ok(msg)) = ws_rx.next().await {
        match msg {
            Message::Binary(data) => {
                if to_tcp_tx.send(data).is_err() {
                    break;
                }
            }
            Message::Close(_) => break,
            _ => {}
        }
    }

    send_task.abort();
    state.rdp_streams.remove(&conn_id);
}

#[derive(Deserialize)]
pub struct RdpFileQuery {
    pub address: String,
    #[serde(default)]
    pub username: String,
}

pub async fn download_rdp_file(
    Path(device_id): Path<String>,
    Query(q): Query<RdpFileQuery>,
) -> impl IntoResponse {
    let mut rdp = format!(
        "full address:s:{}\r\n\
         prompt for credentials:i:1\r\n\
         administrative session:i:1\r\n\
         screen mode id:i:2\r\n\
         use multimon:i:0\r\n\
         session bpp:i:32\r\n\
         compression:i:1\r\n\
         keyboardhook:i:2\r\n\
         audiocapturemode:i:0\r\n\
         videoplaybackmode:i:1\r\n\
         connection type:i:6\r\n\
         networkautodetect:i:1\r\n\
         bandwidthautodetect:i:1\r\n\
         displayconnectionbar:i:1\r\n\
         enableworkspacereconnect:i:1\r\n\
         redirectclipboard:i:1\r\n\
         redirectprinters:i:0\r\n\
         autoreconnection enabled:i:1\r\n\
         authentication level:i:2\r\n\
         negotiate security layer:i:1\r\n",
        q.address.trim()
    );
    if !q.username.trim().is_empty() {
        rdp.push_str(&format!("username:s:{}\r\n", q.username.trim()));
    }

    let filename = format!("uulink-{device_id}.rdp");
    (
        [
            (
                header::CONTENT_TYPE,
                "application/x-rdp; charset=utf-8".to_string(),
            ),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{filename}\""),
            ),
        ],
        rdp,
    )
}
