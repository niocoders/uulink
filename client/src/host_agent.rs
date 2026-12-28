use crate::capture::{capture_jpeg, list_monitors};
use crate::realtime_queue::{Delivery,QueueSender};
use crate::stream_policy::StreamPolicy;
use crate::files::{list_dir, read_file_b64, write_file_b64};
use crate::input::{InputWorker,InputCommand,canonical_key,valid_key,valid_button};
use crate::input_state::InputState;
use crate::p2p::P2pManager;
use crate::privacy::set_privacy_curtain;
use crate::rdp::bridge_rdp_stream;
use arboard::Clipboard;
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicBool, AtomicU32, AtomicU8, AtomicUsize, Ordering},
    Arc, Mutex,
};
use std::time::Duration;
use tauri::{AppHandle,Manager};
use tokio::sync::mpsc;
use tokio_tungstenite::{connect_async, tungstenite::{Message,client::IntoClientRequest,http::header::AUTHORIZATION}};

#[derive(Clone)]
struct HostOutput(QueueSender<Message,Vec<u8>>);
impl HostOutput{
    fn send(&self,msg:Message)->Result<(),()>{
        let bytes=match &msg{Message::Text(s)=>s.len(),Message::Binary(b)|Message::Ping(b)|Message::Pong(b)=>b.len(),_=>128};
        self.0.send(msg,bytes)
    }
    fn frame(&self,frame:Vec<u8>)->Result<(),()>{self.0.frame(frame)}
}
pub struct HostAgentConfig {
    pub server_url: String,
    pub device_id: String,
    pub hostname: String,
    pub os: String,
    pub token: String,
}

fn http_to_ws(base: &str) -> String {
    let trimmed = base.trim().trim_end_matches('/');
    if let Some(rest) = trimmed.strip_prefix("https://") {
        format!("wss://{rest}")
    } else if let Some(rest) = trimmed.strip_prefix("http://") {
        format!("ws://{rest}")
    } else {
        format!("ws://{trimmed}")
    }
}

fn tray_status(app:&AppHandle,label:&str){if let Some(tray)=app.tray_by_id("uulink-main"){let _=tray.set_tooltip(Some(label));}}

pub async fn run_host_agent(
    app: AppHandle,
    cfg: HostAgentConfig,
    stop_flag: Arc<AtomicBool>,
    privacy_state: Arc<AtomicBool>,
    active_viewers: Arc<AtomicUsize>,
    connected:Arc<AtomicBool>,
) {
    let ws_base = http_to_ws(&cfg.server_url);

    while !stop_flag.load(Ordering::Relaxed) {
        connected.store(false,Ordering::Relaxed);
        tray_status(&app,"UULink · 本机已允许被控，正在连接");
        let ws_url=format!("{}/ws/host/{}?name={}&os={}",ws_base,urlencoding::encode(&cfg.device_id),urlencoding::encode(&cfg.hostname),urlencoding::encode(&cfg.os));
        // Native clients can authenticate without putting bearer credentials in query strings.
        let Ok(mut request)=ws_url.into_client_request() else{break;};
        let Ok(value)=format!("Bearer {}",cfg.token).parse() else{break;};
        request.headers_mut().insert(AUTHORIZATION,value);
        let Ok(Ok((ws_stream,_)))=tokio::time::timeout(Duration::from_secs(8),connect_async(request)).await else{
            tokio::time::sleep(Duration::from_secs(2)).await;continue
        };
        if stop_flag.load(Ordering::Relaxed){break;}
        let (mut ws_tx, mut ws_rx) = ws_stream.split();
        let (reliable, mut out_rx) = crate::realtime_queue::queue();
        let out_tx=HostOutput(reliable);

        // 上报显示器列表
        let monitors = list_monitors();
        let _ = out_tx.send(Message::Text(
            json!({ "type": "monitors", "monitors": monitors }).to_string(),
        ));
        let _=out_tx.send(Message::Text(json!({"type":"ping","ts":0}).to_string()));

        let viewer_count = active_viewers.clone();
        viewer_count.store(0, Ordering::Relaxed);
        let target_monitor = Arc::new(AtomicUsize::new(0));
        let target_fps = Arc::new(AtomicU32::new(60));
        let target_quality = Arc::new(AtomicU8::new(82));
        let target_scale_pct = Arc::new(AtomicU8::new(100));
        let target_bitrate=Arc::new(AtomicU32::new(u32::MAX));
        let stream_policy=Arc::new(Mutex::new(StreamPolicy::default()));

        // WebRTC 视频和自由光标路径（可直连或经 TURN，可靠输入保持 WS）
        let p2p = P2pManager::new();
        let (p2p_sig_tx, mut p2p_sig_rx) = mpsc::unbounded_channel::<String>();
        let (p2p_ctrl_tx, mut p2p_ctrl_rx) = mpsc::channel::<(String,String)>(32);

        let out_tx_sig = out_tx.clone();
        let sig_fwd_task = tokio::spawn(async move {
            while let Some(txt) = p2p_sig_rx.recv().await {
                if out_tx_sig.send(Message::Text(txt)).is_err() {
                    break;
                }
            }
        });

        // 发送协程
        let stop_send = stop_flag.clone();
        let mut send_task = tokio::spawn(async move {
            while !stop_send.load(Ordering::Relaxed) {
                match tokio::time::timeout(Duration::from_millis(500), out_rx.recv()).await {
                    Ok(Some(delivery)) => {
                        let result=match delivery{
                            Delivery::Reliable(queued)=>tokio::time::timeout(Duration::from_secs(8),ws_tx.send(queued.message)).await,
                            Delivery::Frame(frame)=>tokio::time::timeout(Duration::from_secs(8),ws_tx.send(Message::Binary(frame))).await,
                        };
                        if !matches!(result,Ok(Ok(()))){break;}
                    }
                    Ok(None) => break,
                    Err(_) => {}
                }
            }
        });

        // 实时低延迟屏幕抓帧推流协程（仅在有控制端接入时抓帧，空闲 0% CPU！）
        let vc_stream = viewer_count.clone();
        let mon_stream = target_monitor.clone();
        let fps_stream = target_fps.clone();
        let qual_stream = target_quality.clone();
        let scale_stream = target_scale_pct.clone();
        let bitrate_stream=target_bitrate.clone();
        let stop_stream = stop_flag.clone();
        let tx_stream = out_tx.clone();
        let p2p_stream = p2p.clone();
        let policy_stream=stream_policy.clone();

        let stream_task = tokio::spawn(async move {
            let mut last_target=(0u32,0u8,0u8,0u32);
            let mut adaptive_quality=82u8;let mut adaptive_scale=100u8;let mut recovery=0u32;
            while !stop_stream.load(Ordering::Relaxed) {
                let total_viewers = vc_stream.load(Ordering::Relaxed);
                if total_viewers == 0 {
                    tokio::time::sleep(Duration::from_millis(200)).await;
                    continue;
                }
                let mon = mon_stream.load(Ordering::Relaxed);
                let policy=policy_stream.lock().map(|p|*p).unwrap_or_default().with_target_bitrate(bitrate_stream.load(Ordering::Relaxed) as u64);
                let (fps,requested_quality,requested_scale)=policy.request(fps_stream.load(Ordering::Relaxed) as u64,qual_stream.load(Ordering::Relaxed) as u64,scale_stream.load(Ordering::Relaxed) as f64/100.0);
                let target=(fps,requested_quality,requested_scale,policy.max_bitrate_mbps);
                if target!=last_target{last_target=target;adaptive_quality=requested_quality;adaptive_scale=requested_scale;recovery=0;}
                let qual=adaptive_quality;let scale=adaptive_scale as f32/100.0;

                let frame_start = tokio::time::Instant::now();
                let frame_res = tokio::task::spawn_blocking(move || capture_jpeg(mon, qual, scale))
                    .await
                    .ok()
                    .and_then(|r| r.ok());

                let mut interval_ms=policy.interval_ms(fps,0);
                if let Some(jpeg)=frame_res {
                    let bytes=jpeg.len() as u64;
                    let target_bytes=policy.target_frame_bytes(fps);
                    // Adapt quality/scale to the encoded payload budget. Raise settings slowly after recovery.
                    if bytes>target_bytes.saturating_mul(5)/4 {
                        recovery=0;
                        if adaptive_quality>35{adaptive_quality=adaptive_quality.saturating_sub(5).max(35);}
                        else{adaptive_scale=adaptive_scale.saturating_sub(8).max(30);}
                    }else if bytes<target_bytes.saturating_mul(2)/3{
                        recovery=recovery.saturating_add(1);
                        if recovery>=fps.max(10){
                            if adaptive_scale<requested_scale{adaptive_scale=adaptive_scale.saturating_add(5).min(requested_scale);}
                            else{adaptive_quality=adaptive_quality.saturating_add(3).min(requested_quality);}
                            recovery=0;
                        }
                    }else{recovery=0;}
                    // A huge frame should not freeze the remote screen for many seconds. Retry at lower settings.
                    if bytes<=16*1024*1024 && (bytes<=policy.bytes_per_second().saturating_mul(2)||(adaptive_quality==35&&adaptive_scale==30)) {
                        interval_ms=policy.interval_ms(fps,jpeg.len());
                        let p2p_sent=p2p_stream.broadcast_frame(&jpeg).await;
                        if total_viewers>p2p_sent && tx_stream.frame(jpeg).is_err(){break;}
                    }
                }
                let frame_interval=Duration::from_millis(interval_ms);
                tokio::time::sleep(frame_interval.saturating_sub(frame_start.elapsed())).await;
            }
        });

        // 心跳保活协程
        let stop_hb = stop_flag.clone();
        let tx_hb = out_tx.clone();
        let hb_task = tokio::spawn(async move {
            while !stop_hb.load(Ordering::Relaxed) {
                tokio::time::sleep(Duration::from_secs(15)).await;
                if tx_hb
                    .send(Message::Text(json!({ "type": "ping", "ts": 0 }).to_string()))
                    .is_err()
                {
                    break;
                }
            }
        });

        let mut inputs=InputState::default();
        let input_worker=InputWorker::start();
        // 接收并执行来自控制端的全部高优先级指令（同时监听 WebSocket 信令与 P2P UDP ctrl 通道）
        while !stop_flag.load(Ordering::Relaxed) {
            let incoming_txt: Option<(String, String)> = tokio::select! {
                _ = &mut send_task => break,
                p2p_msg = p2p_ctrl_rx.recv() => {
                    p2p_msg
                }
                ws_res = tokio::time::timeout(Duration::from_millis(500), ws_rx.next()) => {
                    match ws_res {
                        Ok(Some(Ok(Message::Text(txt)))) => Some((String::new(), txt)),
                        Ok(Some(Ok(Message::Close(_)))) | Ok(None) | Ok(Some(Err(_))) => break,
                        _ => None,
                    }
                }
            };

            if let Some((forced_vid, txt)) = incoming_txt {
                if let Ok(val) = serde_json::from_str::<Value>(&txt) {
                    let mtype = val.get("type").and_then(|v| v.as_str()).unwrap_or("");
                    let viewer_id = if !forced_vid.is_empty() {
                        forced_vid.clone()
                    } else {
                        val.get("viewer_id")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string()
                    };

                    // Only free pointer motion may use the lossy direct queue. Ordered key/button events use WS.
                    if !forced_vid.is_empty()&&(mtype!="mouse_move"||!p2p.is_authorized(&forced_vid)){continue;}
                    if !viewer_id.is_empty()&&!matches!(mtype,"viewer_joined"|"viewer_left")&&!inputs.active(&viewer_id){continue;}
                    match mtype {
                        "error" if forced_vid.is_empty() && viewer_id.is_empty() => {
                            stop_flag.store(true, Ordering::Relaxed);
                            break;
                        }
                        "p2p_offer" => {
                            if let Some(sdp) = val.get("sdp").and_then(|v| v.as_str()) {
                                let p2p_c = p2p.clone();
                                let vid_c = viewer_id.clone();
                                let sdp_c = sdp.to_string();
                                let ice_c = val.get("ice_servers").cloned();
                                let sig_c = p2p_sig_tx.clone();
                                let ctrl_c = p2p_ctrl_tx.clone();
                                tokio::spawn(async move {
                                    let _ = p2p_c
                                        .handle_offer(vid_c, sdp_c, ice_c.as_ref(), sig_c, ctrl_c)
                                        .await;
                                });
                            }
                        }
                        // Voluntary fallback affects only the server-bound viewer's WebRTC.
                        // Revoke the P2P authorization (including pending ICE/offer races) while
                        // keeping the existing authorized WS/input session alive.
                        "p2p_stop" if forced_vid.is_empty()&&!viewer_id.is_empty() => {
                            p2p.revoke(&viewer_id).await;
                        }
                        "p2p_ice" => {
                            if let Some(cand) = val.get("candidate").cloned() {
                                let p2p_c = p2p.clone();
                                let vid_c = viewer_id.clone();
                                tokio::spawn(async move {
                                    p2p_c.handle_ice_candidate(&vid_c, &cand).await;
                                });
                            }
                        }
                        "pong" if forced_vid.is_empty()&&viewer_id.is_empty() => {
                            if !connected.swap(true,Ordering::Relaxed){tray_status(&app,"UULink · 已连接，等待所属账号远控");}
                        }
                        "viewer_joined" | "viewer_left" => {
                            if mtype=="viewer_joined"{inputs.join(&viewer_id);p2p.authorize(&viewer_id);}
                            else{
                                let release=inputs.leave(&viewer_id);
                                viewer_count.store(inputs.count(),Ordering::Relaxed);
                                let _=tokio::join!(input_worker.send(InputCommand::Release(release)),p2p.revoke(&viewer_id));
                            }
                            let cnt=inputs.count();
                            let previous=viewer_count.load(Ordering::Relaxed);
                            if previous==0&&cnt>0{
                                // Start conservatively until the new controller's explicit preset arrives.
                                // Prevent the 60 FPS/full-resolution first burst on a constrained WAN.
                                let policy=stream_policy.lock().map(|p|*p).unwrap_or_default().normalized();
                                target_fps.store(policy.default_fps.min(24),Ordering::Relaxed);
                                target_quality.store(policy.default_quality.min(65),Ordering::Relaxed);
                                target_scale_pct.store(70,Ordering::Relaxed);
                                target_bitrate.store(policy.max_bitrate_mbps.min(5),Ordering::Relaxed);
                                if let Some(window)=app.get_webview_window("main"){let _=window.show();let _=window.set_focus();}}
                            viewer_count.store(cnt,Ordering::Relaxed);
                            connected.store(true,Ordering::Relaxed);
                            tray_status(&app,&if cnt>0{format!("UULink · 正在被控（{cnt} 个会话），可暂停")}else{"UULink · 已连接，等待远控".into()});
                            if cnt == 0 && privacy_state.load(Ordering::Relaxed) {
                                let _ = set_privacy_curtain(&app, false);
                                privacy_state.store(false, Ordering::Relaxed);
                            }
                        }
                            "stream_policy" if forced_vid.is_empty() && viewer_id.is_empty() => {
                                if !connected.swap(true,Ordering::Relaxed){tray_status(&app,"UULink · 已连接，等待所属账号远控");}
                                if let Some(raw)=val.get("policy"){
                                    if let Ok(policy)=serde_json::from_value::<StreamPolicy>(raw.clone()){
                                        let policy=policy.normalized();
                                        if let Ok(mut p)=stream_policy.lock(){*p=policy;}
                                        if viewer_count.load(Ordering::Relaxed)==0{
                                            target_fps.store(policy.default_fps,Ordering::Relaxed);
                                            target_quality.store(policy.default_quality,Ordering::Relaxed);
                                        }
                                    }
                                }
                            }
                            "stream_config" if forced_vid.is_empty() => {
                                if val.get("adaptive").and_then(|v|v.as_bool())==Some(true)&&viewer_count.load(Ordering::Relaxed)!=1{continue;}
                                if let Some(m)=val.get("monitor").and_then(|v|v.as_u64()){target_monitor.store(m.min(64) as usize,Ordering::Relaxed);}
                                let policy=stream_policy.lock().map(|p|*p).unwrap_or_default().normalized();
                                let(fps,q,s)=policy.request(val.get("fps").and_then(|v|v.as_u64()).unwrap_or(policy.default_fps as u64),val.get("quality").and_then(|v|v.as_u64()).unwrap_or(policy.default_quality as u64),val.get("scale").and_then(|v|v.as_f64()).unwrap_or(1.0));
                                target_fps.store(fps,Ordering::Relaxed);target_quality.store(q,Ordering::Relaxed);target_scale_pct.store(s,Ordering::Relaxed);
                                let bitrate=policy.with_target_bitrate(val.get("bitrate_mbps").and_then(|v|v.as_u64()).unwrap_or(policy.max_bitrate_mbps as u64));
                                target_bitrate.store(bitrate.max_bitrate_mbps,Ordering::Relaxed);
                            }
                            "mouse_move" => {
                                let x = val.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0);
                                let y = val.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0);
                                let m = val.get("monitor").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                                let command=InputCommand::Move{nx:x,ny:y,monitor:m};
                                if !forced_vid.is_empty(){input_worker.free_move(command);}else{let _=input_worker.send(command).await;}
                            }
                            "mouse_down" | "mouse_up" => {
                                let x = val.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0);
                                let y = val.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0);
                                let m = val.get("monitor").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                                let btn = val
                                    .get("button")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("left")
                                    .to_string();
                                let down=mtype=="mouse_down";
                                if valid_button(&btn)&&inputs.button(&viewer_id,&btn,down){
                                    let _=input_worker.send(InputCommand::Button{nx:x,ny:y,monitor:m,button:btn,down}).await;
                                }
                            }
                            "mouse_wheel" => {
                                let dx = val.get("dx").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                                let dy = val.get("dy").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                                let _=input_worker.send(InputCommand::Wheel{dx,dy}).await;
                            }
                            "key_down" | "key_up" => {
                                let key = val
                                    .get("key")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("");
                                let key=canonical_key(key);let down=mtype=="key_down";
                                if valid_key(&key)&&inputs.key(&viewer_id,&key,down){let _=input_worker.send(InputCommand::Key{key,down}).await;}
                            }
                            "key_combo" => {
                                let keys: Vec<String> = val
                                    .get("keys")
                                    .and_then(|v| v.as_array())
                                    .map(|arr| {
                                        arr.iter()
                                            .filter_map(|x| x.as_str().map(String::from))
                                            .collect()
                                    })
                                    .unwrap_or_default();
                                let mut unique=std::collections::HashSet::new();
                                let keys:Vec<_>=keys.into_iter().take(8).map(|k|canonical_key(&k)).filter(|k|valid_key(k)&&!inputs.key_held(k)&&unique.insert(k.clone())).collect();
                                let _=input_worker.send(InputCommand::Combo(keys)).await;
                            }
                            "privacy_screen" => {
                                // A WebView overlay is not a true privacy display and must not obscure the local user.
                                let _=out_tx.send(Message::Text(json!({"type":"privacy_status","viewer_id":viewer_id,"enabled":false,"supported":false}).to_string()));
                            }
                            "clipboard_set" => {
                                if let Some(text) = val.get("text").and_then(|v| v.as_str()) {
                                    let s = text.to_string();
                                    tokio::task::spawn_blocking(move || {
                                        if let Ok(mut cb) = Clipboard::new() {
                                            let _ = cb.set_text(s);
                                        }
                                    });
                                }
                            }
                            "clipboard_get" => {
                                let tx_cb = out_tx.clone();
                                let vid = viewer_id.clone();
                                tokio::task::spawn_blocking(move || {
                                    if let Ok(mut cb) = Clipboard::new() {
                                        if let Ok(text) = cb.get_text() {
                                            let _ = tx_cb.send(Message::Text(
                                                json!({
                                                    "type": "clipboard_data",
                                                    "viewer_id": vid,
                                                    "text": text
                                                })
                                                .to_string(),
                                            ));
                                        }
                                    }
                                });
                            }
                            "file_list" => {
                                let path = val
                                    .get("path")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or(".")
                                    .to_string();
                                let tx_f = out_tx.clone();
                                let vid = viewer_id.clone();
                                tokio::task::spawn_blocking(move || {
                                    let (resolved, items) = list_dir(&path);
                                    let _ = tx_f.send(Message::Text(
                                        json!({
                                            "type": "file_list_res",
                                            "viewer_id": vid,
                                            "path": resolved,
                                            "items": items
                                        })
                                        .to_string(),
                                    ));
                                });
                            }
                            "file_upload" => {
                                let dir = val
                                    .get("dir")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or(".")
                                    .to_string();
                                let name = val
                                    .get("name")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .to_string();
                                let b64 = val
                                    .get("content_base64")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .to_string();
                                let tx_f = out_tx.clone();
                                let vid = viewer_id.clone();
                                tokio::task::spawn_blocking(move || {
                                    let res = write_file_b64(&dir, &name, &b64);
                                    let msg = match res {
                                        Ok(saved) => json!({
                                            "type": "file_upload_res",
                                            "viewer_id": vid,
                                            "ok": true,
                                            "path": saved
                                        }),
                                        Err(err) => json!({
                                            "type": "file_upload_res",
                                            "viewer_id": vid,
                                            "ok": false,
                                            "error": err
                                        }),
                                    };
                                    let _ = tx_f.send(Message::Text(msg.to_string()));
                                });
                            }
                            "file_download" => {
                                let path = val
                                    .get("path")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .to_string();
                                let tx_f = out_tx.clone();
                                let vid = viewer_id.clone();
                                tokio::task::spawn_blocking(move || {
                                    let msg = match read_file_b64(&path) {
                                        Ok((name, b64)) => json!({
                                            "type": "file_download_res",
                                            "viewer_id": vid,
                                            "ok": true,
                                            "name": name,
                                            "content_base64": b64
                                        }),
                                        Err(err) => json!({
                                            "type": "file_download_res",
                                            "viewer_id": vid,
                                            "ok": false,
                                            "error": err
                                        }),
                                    };
                                    let _ = tx_f.send(Message::Text(msg.to_string()));
                                });
                            }
                            "rdp_open" => {
                                // Windows MSTSC (RDP 3389) 透明桥接！
                                if let Some(conn_id) = val.get("conn_id").and_then(|v| v.as_str()) {
                                    let port = val
                                        .get("target_port")
                                        .and_then(|v| v.as_u64())
                                        .unwrap_or(3389) as u16;
                                    let bridge_url = format!("{ws_base}/ws/rdp/{conn_id}");
                                    tokio::spawn(bridge_rdp_stream(bridge_url, port));
                                }
                            }
                            _ => {}
                        }
                }
            }
        }

        active_viewers.store(0,Ordering::Relaxed);
        stream_task.abort();sig_fwd_task.abort();send_task.abort();hb_task.abort();
        let release=inputs.drain();
        let _=tokio::join!(input_worker.send(InputCommand::Release(release)),p2p.close_all());
        input_worker.shutdown().await;
        if privacy_state.swap(false, Ordering::Relaxed) { let _ = set_privacy_curtain(&app, false); }
        active_viewers.store(0, Ordering::Relaxed);
        connected.store(false,Ordering::Relaxed);

        if !stop_flag.load(Ordering::Relaxed) {
            tokio::time::sleep(Duration::from_secs(3)).await;
        }
    }
    connected.store(false,Ordering::Relaxed);active_viewers.store(0,Ordering::Relaxed);
    tray_status(&app,"UULink · 本机被控已暂停");
}
