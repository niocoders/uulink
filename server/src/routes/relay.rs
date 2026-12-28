use crate::auth::{can_control_device, authenticate_token, claims_current, AuthUser};
use crate::db::DeviceRecord;
use crate::state::{AppState, MonitorInfo, OnlineHost, ws_queue};
use crate::realtime_queue::Delivery;
use std::time::Duration;
use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path, Query, State,
    },
    response::IntoResponse,
    Json,
    http::{HeaderMap,header,StatusCode},
};
use chrono::Utc;
use dashmap::DashMap;
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;
use uuid::Uuid;

#[derive(Deserialize)]
pub struct HostQuery {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub os: String,
    #[serde(default)]
    pub password: String,
    #[serde(default)]
    pub token: String,
}

#[derive(Deserialize)]
pub struct ControlQuery {
    #[serde(default)]
    pub ticket:String,
    #[serde(default)]
    pub token: String,
    #[serde(default)]
    pub password: String,
}

pub async fn ws_host(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
    Path(device_id): Path<String>,
    Query(mut q): Query<HostQuery>,
    headers:HeaderMap,
) -> impl IntoResponse {
    if let Some(token)=headers.get(header::AUTHORIZATION).and_then(|h|h.to_str().ok()).and_then(|h|h.strip_prefix("Bearer ")){q.token=token.to_owned();}
    ws.on_upgrade(move |socket| handle_host_socket(socket, state, device_id, q))
}

async fn handle_host_socket(
    socket: WebSocket,
    state: AppState,
    device_id: String,
    q: HostQuery,
) {
    let conn_id = Uuid::new_v4().to_string();
    let (mut ws_tx, mut ws_rx) = socket.split();
    let (tx, mut rx) = ws_queue();
    let viewers = Arc::new(DashMap::new());

    let host_name = if q.name.trim().is_empty() {
        format!("PC-{}", &device_id.chars().take(6).collect::<String>())
    } else {
        q.name.trim().to_string()
    };
    let host_os = if q.os.trim().is_empty() {
        "Windows".to_string()
    } else {
        q.os.trim().to_string()
    };

    let gate=state.update_gate.lock().await;
    if super::update::pending(){return;}
    let Ok(claims) = authenticate_token(&state,q.token.trim()).await else {
        let _ = ws_tx.send(Message::Text(json!({"type":"error","message":"请登录后登记设备"}).to_string())).await;
        return;
    };
    if state.hosts.contains_key(&device_id){
        let _=ws_tx.send(Message::Text(json!({"type":"error","message":"设备已有在线连接，请等待旧连接关闭后重试"}).to_string())).await;
        return;
    }
    let Ok(db) = state.require_db().await else {
        return;
    };
    let owner_id = Some(claims.sub);
    let enrollment = db.upsert_device(&DeviceRecord {
        device_id: device_id.clone(),
        owner_id,
        name: host_name.clone(),
        remark: String::new(),
        os: host_os.clone(),
        access_password: q.password.clone(),
        monitors_json: "[]".to_string(),
        last_ip: String::new(),
        last_seen: Utc::now().to_rfc3339(),
    }).await;
    if enrollment.is_err() {
        let _ = ws_tx.send(Message::Text(json!({"type":"error","message":"设备登记失败或归属不匹配"}).to_string())).await;
        return;
    }

    state.hosts.insert(
        device_id.clone(),
        OnlineHost {
            conn_id: conn_id.clone(),
            device_id: device_id.clone(),
            name: host_name.clone(),
            os: host_os.clone(),
            monitors: Vec::new(),
            tx: tx.clone(),
            connected_at: Utc::now(),
            viewers: viewers.clone(),
        },
    );

    {
        let cfg=state.config.read().await;
        let _=tx.send(Message::Text(json!({"type":"stream_policy","policy":cfg.stream_policy()}).to_string()));
    }
    drop(gate);
    let mut send_task = tokio::spawn(async move {
        while let Some(delivery) = rx.recv().await {
            let result=match delivery{
                Delivery::Reliable(queued)=>tokio::time::timeout(Duration::from_secs(8),ws_tx.send(queued.message)).await,
                Delivery::Frame(frame)=>tokio::time::timeout(Duration::from_secs(8),ws_tx.send(Message::Binary((*frame).clone()))).await,
            };
            if !matches!(result,Ok(Ok(()))){break;}
        }
    });

    while let Some(Ok(msg)) = tokio::select! { message=ws_rx.next()=>message, _=&mut send_task=>None } {
        match msg {
            Message::Binary(bin) => {
                // One shared latest frame, not an unbounded per-viewer video queue.
                if bin.len()>16*1024*1024 { continue; }
                let frame=Arc::new(bin);
                for v in viewers.iter() { let _=v.value().frame(frame.clone()); }
            }
            Message::Text(txt) => {
                if let Ok(val) = serde_json::from_str::<Value>(&txt) {
                    let msg_type = val.get("type").and_then(|v| v.as_str()).unwrap_or("");
                    if msg_type == "monitors" {
                        if let Some(m_val) = val.get("monitors") {
                            if let Ok(list) = serde_json::from_value::<Vec<MonitorInfo>>(m_val.clone()) {
                                if let Some(mut entry) = state.hosts.get_mut(&device_id) {
                                    entry.monitors = list.clone();
                                }
                                if let Ok(db) = state.require_db().await {
                                    let _ = db.upsert_device(&DeviceRecord {
                                        device_id: device_id.clone(),
                                        owner_id,
                                        name: host_name.clone(),
                                        remark: String::new(),
                                        os: host_os.clone(),
                                        access_password: String::new(),
                                        monitors_json: serde_json::to_string(&list)
                                            .unwrap_or_else(|_| "[]".to_string()),
                                        last_ip: String::new(),
                                        last_seen: Utc::now().to_rfc3339(),
                                    }).await;
                                }
                            }
                        }
                    } else if msg_type == "ping" {
                        let ts = val.get("ts").cloned().unwrap_or(json!(0));
                        let _ = tx.send(Message::Text(
                            json!({ "type": "pong", "ts": ts }).to_string(),
                        ));
                        continue;
                    }
                    if matches!(msg_type,"stream_policy"|"session_ready"|"viewer_joined"|"viewer_left"|"rdp_open"){continue;}
                    // 定向或广播转发给控制端（文件列表、剪贴板、WebRTC 信令、隐私屏状态、统计数据）
                    if let Some(target_viewer) = val.get("viewer_id").and_then(|v| v.as_str()) {
                        if let Some(v_tx) = viewers.get(target_viewer) {
                            let _ = v_tx.send(Message::Text(txt));
                        }
                    } else {
                        for v in viewers.iter() {
                            let _ = v.value().send(Message::Text(txt.clone()));
                        }
                    }
                }
            }
            Message::Close(_) => break,
            _ => {}
        }
    }

    // 仅当在线表中仍是当前这条连接时才移除，防止旧连接断开误删新重连的主机！
    let removed = state
        .hosts
        .remove_if(&device_id, |_, h| h.conn_id == conn_id)
        .is_some();
    if removed {
        let offline_msg = json!({ "type": "host_offline", "device_id": device_id }).to_string();
        for v in viewers.iter() {
            let _ = v.value().send(Message::Text(offline_msg.clone()));
        }
    }
    send_task.abort();
}

pub async fn issue_control_ticket(State(state):State<AppState>,AuthUser(claims):AuthUser,Path(device_id):Path<String>)->Result<impl IntoResponse,(StatusCode,Json<Value>)>{
    let error=|code,msg:&str|(code,Json(json!({"error":msg})));
    let _gate=state.update_gate.lock().await;
    if super::update::pending(){return Err(error(StatusCode::CONFLICT,"服务端正在维护"))}
    let db=state.require_db().await.map_err(|e|error(StatusCode::SERVICE_UNAVAILABLE,&e))?;
    let device=db.get_device(&device_id).await.map_err(|e|error(StatusCode::SERVICE_UNAVAILABLE,&e))?;
    if !can_control_device(&claims,device.as_ref())||!claims_current(&state,&claims).await{return Err(error(StatusCode::FORBIDDEN,"仅设备所属账号可申请远控连接"))}
    if !state.hosts.contains_key(&device_id){return Err(error(StatusCode::NOT_FOUND,"设备不在线"))}
    let ticket=state.tickets.issue(&device_id,claims).map_err(|e|error(StatusCode::SERVICE_UNAVAILABLE,&e))?;
    Ok(([(header::CACHE_CONTROL,"no-store")],Json(json!({"ticket":ticket,"expires_in_secs":crate::tickets::TTL_SECONDS}))))
}

pub async fn ws_control(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
    Path(device_id): Path<String>,
    Query(q): Query<ControlQuery>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_control_socket(socket, state, device_id, q))
}

async fn handle_control_socket(
    socket: WebSocket,
    state: AppState,
    device_id: String,
    q: ControlQuery,
) {
    let (mut ws_tx, mut ws_rx) = socket.split();

    let gate=state.update_gate.lock().await;
    if super::update::pending() {
        let _=ws_tx.send(Message::Text(json!({"type":"error","message":"服务端正准备升级，请稍后再连接"}).to_string())).await;
        return;
    }
    let Some(host_ref) = state.hosts.get(&device_id) else {
        let _ = ws_tx
            .send(Message::Text(
                json!({ "type": "error", "message": "目标设备不在线" }).to_string(),
            ))
            .await;
        return;
    };
    let host_tx = host_ref.tx.clone();
    let host_viewers = host_ref.viewers.clone();
    let host_monitors = host_ref.monitors.clone();
    let host_name = host_ref.name.clone();
    let host_os = host_ref.os.clone();
    drop(host_ref);

    // Fail closed when the database or account is unavailable.
    let dev_rec = match state.require_db().await {Ok(db)=>db.get_device(&device_id).await.ok().flatten(),Err(_)=>None};
    let claims=if !q.ticket.is_empty(){state.tickets.consume(&q.ticket,&device_id)}else if std::env::var("UULINK_ALLOW_LEGACY_WS_TOKEN").as_deref()==Ok("1"){authenticate_token(&state,q.token.trim()).await.ok()}else{None};
    let allowed=if let Some(ref claims)=claims{claims_current(&state,claims).await && can_control_device(claims,dev_rec.as_ref())}else{false};
    if !allowed {
        let _ = ws_tx
            .send(Message::Text(
                json!({ "type": "error", "message": "请登录设备所属账号；跨账号控制需要单独授权" }).to_string(),
            ))
            .await;
        return;
    }

    let viewer_id = Uuid::new_v4().to_string();
    let actor=claims.expect("allowed implies authenticated claims").sub;
    let db=match state.require_db().await{Ok(db)=>db,Err(_)=>return};
    if db.append_event(actor,"control_connected",&device_id,&viewer_id).await.is_err(){
        let _=ws_tx.send(Message::Text(json!({"type":"error","message":"审计记录服务不可用，请稍后连接"}).to_string())).await;
        return;
    }
    let (tx, mut rx) = ws_queue();
    host_viewers.insert(viewer_id.clone(), tx.clone());

    let cfg=state.config.read().await;
    let ice_servers=cfg.ice_servers.clone();
    let stream_policy=cfg.stream_policy();
    let _ = tx.send(Message::Text(
        json!({
            "type": "session_ready",
            "viewer_id": viewer_id,
            "device_id": device_id,
            "host_name": host_name,
            "host_os": host_os,
            "monitors": host_monitors,
            "ice_servers": ice_servers,
            "stream_policy":stream_policy,
            "adaptive_video":true,
            "viewer_count":host_viewers.len()
        })
        .to_string(),
    ));

    drop(cfg);
    // 通知被控端启动实时推流
    let _ = host_tx.send(Message::Text(
        json!({
            "type": "viewer_joined",
            "viewer_id": viewer_id,
            "viewer_count": host_viewers.len()
        })
        .to_string(),
    ));

    // Serialize joins/leaves and automatic configuration under the same gate.
    // Existing viewers must pause adaptive requests when capture is shared.
    let count_notice=json!({"type":"viewer_count","viewer_count":host_viewers.len()}).to_string();
    for viewer in host_viewers.iter(){if viewer.key()!=&viewer_id{let _=viewer.value().send(Message::Text(count_notice.clone()));}}
    drop(gate);

    let mut send_task = tokio::spawn(async move {
        while let Some(delivery) = rx.recv().await {
            let result=match delivery{
                Delivery::Reliable(queued)=>tokio::time::timeout(Duration::from_secs(8),ws_tx.send(queued.message)).await,
                Delivery::Frame(frame)=>tokio::time::timeout(Duration::from_secs(8),ws_tx.send(Message::Binary((*frame).clone()))).await,
            };
            if !matches!(result,Ok(Ok(()))){break;}
        }
    });

    while let Some(Ok(msg)) = tokio::select! { message=ws_rx.next()=>message, _=&mut send_task=>None } {
        match msg {
            Message::Text(txt) => {
                if let Ok(mut val) = serde_json::from_str::<Value>(&txt) {
                    if val.get("type").and_then(|v| v.as_str()) == Some("ping") {
                        let ts = val.get("ts").cloned().unwrap_or(json!(0));
                        let _ = tx.send(Message::Text(
                            json!({ "type": "pong", "ts": ts }).to_string(),
                        ));
                        continue;
                    }
                    let kind=val.get("type").and_then(|v|v.as_str()).unwrap_or("");
                    // Only controller-originated messages may enter the host control channel.
                    // Never forward forged server lifecycle, policy or tunnel messages.
                    if !matches!(kind,"p2p_offer"|"p2p_ice"|"p2p_stop"|"stream_config"|"mouse_move"|"mouse_down"|"mouse_up"|"mouse_wheel"|"key_down"|"key_up"|"key_combo"|"privacy_screen"|"clipboard_get"|"clipboard_set"|"file_list"|"file_upload"|"file_download"){continue;}
                    if kind=="stream_config"{
                        let _gate=state.update_gate.lock().await;
                        let automatic=val.get("adaptive").and_then(|v|v.as_bool())==Some(true);
                        if automatic&&host_viewers.len()!=1{continue;}
                        let cfg=state.config.read().await;
                        let p=cfg.stream_policy();
                        let(fps,quality,scale)=p.request(val.get("fps").and_then(|v|v.as_u64()).unwrap_or(p.default_fps as u64),val.get("quality").and_then(|v|v.as_u64()).unwrap_or(p.default_quality as u64),val.get("scale").and_then(|v|v.as_f64()).unwrap_or(1.0));
                        val["fps"]=json!(if automatic{fps.min(p.default_fps)}else{fps});val["quality"]=json!(if automatic{quality.min(p.default_quality)}else{quality});val["scale"]=json!((scale as f64)/100.0);
                        let bitrate=p.with_target_bitrate(val.get("bitrate_mbps").and_then(|v|v.as_u64()).unwrap_or(p.max_bitrate_mbps as u64));
                        val["bitrate_mbps"]=json!(bitrate.max_bitrate_mbps);
                        drop(cfg);
                        // Send under the gate so a racing viewer join cannot bypass the shared-stream guard.
                        if let Some(obj)=val.as_object_mut(){obj.insert("viewer_id".to_string(),json!(viewer_id));}
                        let _=host_tx.send(Message::Text(val.to_string()));continue;
                    }
                    if let Some(obj) = val.as_object_mut() {
                        obj.insert("viewer_id".to_string(), json!(viewer_id));
                    }
                    let _ = host_tx.send(Message::Text(val.to_string()));
                }
            }
            Message::Binary(bin) => {
                // 文件上传分片等二进制流直接转发至主机
                let _ = host_tx.send(Message::Binary(bin));
            }
            Message::Close(_) => break,
            _ => {}
        }
    }

    let _gate=state.update_gate.lock().await;
    host_viewers.remove(&viewer_id);
    let count_notice=json!({"type":"viewer_count","viewer_count":host_viewers.len()}).to_string();
    for viewer in host_viewers.iter(){let _=viewer.value().send(Message::Text(count_notice.clone()));}
    let _ = host_tx.send(Message::Text(
        json!({
            "type": "viewer_left",
            "viewer_id": viewer_id,
            "viewer_count": host_viewers.len()
        })
        .to_string(),
    ));
    send_task.abort();
    if db.append_event(actor,"control_disconnected",&device_id,&viewer_id).await.is_err(){
        tracing::warn!("远控连接结束审计记录保存失败");
    }
}
