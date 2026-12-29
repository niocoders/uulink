use bytes::Bytes;
use serde_json::{json, Value};
use std::collections::{HashMap,HashSet};
use std::sync::{
    atomic::{AtomicBool, AtomicU32, Ordering},
    Arc, Mutex,
};
use tokio::sync::mpsc;
use webrtc::api::interceptor_registry::register_default_interceptors;
use webrtc::api::media_engine::MediaEngine;
use webrtc::api::APIBuilder;
use webrtc::data_channel::data_channel_message::DataChannelMessage;
use webrtc::data_channel::data_channel_state::RTCDataChannelState;
use webrtc::data_channel::RTCDataChannel;
use webrtc::ice_transport::ice_candidate::{RTCIceCandidate, RTCIceCandidateInit};
use webrtc::ice_transport::ice_server::RTCIceServer;
use webrtc::interceptor::registry::Registry;
use webrtc::peer_connection::configuration::RTCConfiguration;
use webrtc::peer_connection::peer_connection_state::RTCPeerConnectionState;
use webrtc::peer_connection::sdp::session_description::RTCSessionDescription;
use webrtc::peer_connection::RTCPeerConnection;

const P2P_CHUNK_SIZE: usize = 15_000;

pub struct P2pPeer {
    pub pc: Arc<RTCPeerConnection>,
    pub frames_dc: Arc<Mutex<Option<Arc<RTCDataChannel>>>>,
    pub frames_open: Arc<AtomicBool>,
    pub remote_desc_ready: Arc<AtomicBool>,
}

#[derive(Clone)]
pub struct P2pManager {
    peers: Arc<Mutex<HashMap<String, Arc<P2pPeer>>>>,
    pending_ice: Arc<Mutex<HashMap<String, Vec<RTCIceCandidateInit>>>>,
    frame_seq: Arc<AtomicU32>,
    authorized:Arc<Mutex<HashSet<String>>>,
}

impl P2pManager {
    pub fn new() -> Self {
        Self {
            peers: Arc::new(Mutex::new(HashMap::new())),
            pending_ice: Arc::new(Mutex::new(HashMap::new())),
            frame_seq: Arc::new(AtomicU32::new(1)),
            authorized:Arc::new(Mutex::new(HashSet::new())),
        }
    }

    pub fn authorize(&self,viewer:&str){if let Ok(mut active)=self.authorized.lock(){active.insert(viewer.to_owned());}}
    pub async fn revoke(&self,viewer:&str){
        let removed={
            let Ok(mut active)=self.authorized.lock()else{return};active.remove(viewer);
            if let Ok(mut pending)=self.pending_ice.lock(){pending.remove(viewer);}
            let peer=self.peers.lock().ok().and_then(|mut map|map.remove(viewer));
            if let Some(ref p)=peer{p.frames_open.store(false,Ordering::Relaxed);}peer
        };
        if let Some(peer)=removed{let _=peer.pc.close().await;}
    }

    /// 获取当前已建立 P2P 直连（frames DataChannel 已打开）的控制端数量
    pub fn open_peer_count(&self) -> usize {
        let Ok(map) = self.peers.lock() else {
            return 0;
        };
        map.values()
            .filter(|p| p.frames_open.load(Ordering::Relaxed))
            .count()
    }

    /// 通过 P2P UDP DataChannel 向所有已打洞直连的控制端推送视频帧（8 字节分片头，0 服务器带宽！）
    pub async fn broadcast_frame(&self, jpeg: &[u8]) -> usize {
        if jpeg.is_empty()||jpeg.len()>16*1024*1024{return 0;}
        let channels: Vec<(Arc<P2pPeer>,Arc<RTCDataChannel>)> = {
            let Ok(map) = self.peers.lock() else {
                return 0;
            };
            map.values()
                .filter(|p| p.frames_open.load(Ordering::Relaxed))
                .filter_map(|p| p.frames_dc.lock().ok().and_then(|g| g.clone()).map(|dc|(p.clone(),dc)))
                .collect()
        };

        if channels.is_empty() {
            return 0;
        }

        let frame_id = self.frame_seq.fetch_add(1, Ordering::Relaxed);
        let chunks=(jpeg.len()+P2P_CHUNK_SIZE-1)/P2P_CHUNK_SIZE;
        if chunks==0||chunks>1100{return 0;}
        let total_chunks=chunks as u16;
        let mut sent_peers = 0usize;

        for (peer,dc) in channels {
            if !peer.frames_open.load(Ordering::Relaxed){continue;}
            // 若发送队列积压过多则跳过本帧，保证低延迟实时跟手
            if dc.buffered_amount().await > 512 * 1024 {
                sent_peers += 1;
                continue;
            }
            let mut ok = true;
            for (idx, chunk) in jpeg.chunks(P2P_CHUNK_SIZE).enumerate() {
                if !peer.frames_open.load(Ordering::Relaxed){ok=false;break;}
                let mut pkt = Vec::with_capacity(8 + chunk.len());
                pkt.extend_from_slice(&frame_id.to_be_bytes());
                pkt.extend_from_slice(&(idx as u16).to_be_bytes());
                pkt.extend_from_slice(&total_chunks.to_be_bytes());
                pkt.extend_from_slice(chunk);
                if dc.send(&Bytes::from(pkt)).await.is_err() {
                    ok = false;
                    break;
                }
            }
            if ok {
                sent_peers += 1;
            }
        }
        sent_peers
    }

    /// 处理控制端发来的 WebRTC SDP Offer，执行 STUN/ICE UDP 打洞并回传 Answer
    pub async fn handle_offer(
        &self,
        viewer_id: String,
        sdp: String,
        ice_servers_val: Option<&Value>,
        signal_tx: mpsc::UnboundedSender<String>,
        ctrl_in_tx: mpsc::Sender<(String, String)>,
    ) -> Result<(), String> {
        if !self.authorized.lock().map(|a|a.contains(&viewer_id)).unwrap_or(false){return Err("会话已结束".into());}
        // 先关闭该 viewer 旧的 PeerConnection
        self.remove_peer(&viewer_id).await;

        let mut media_engine = MediaEngine::default();
        let mut registry = Registry::new();
        registry = register_default_interceptors(registry, &mut media_engine)
            .map_err(|e| format!("注册 WebRTC 拦截器失败: {e}"))?;

        let api = APIBuilder::new()
            .with_media_engine(media_engine)
            .with_interceptor_registry(registry)
            .build();

        let mut ice_servers = parse_ice_servers(ice_servers_val);
        // 确保始终包含国内实测可用的 STUN 节点（避免旧 config.toml 中已失效的 STUN 导致打洞超时）
        let has_bili = ice_servers
            .iter()
            .any(|s| s.urls.iter().any(|u| u.contains("bilibili.com")));
        if !has_bili {
            ice_servers.insert(
                0,
                RTCIceServer {
                    urls: vec!["stun:stun.chat.bilibili.com:3478".to_string()],
                    ..Default::default()
                },
            );
        }
        if ice_servers.is_empty() {
            ice_servers = default_ice_servers();
        }

        let pc = Arc::new(
            api.new_peer_connection(RTCConfiguration {
                ice_servers,
                ..Default::default()
            })
            .await
            .map_err(|e| format!("创建 PeerConnection 失败: {e}"))?,
        );

        let frames_dc: Arc<Mutex<Option<Arc<RTCDataChannel>>>> = Arc::new(Mutex::new(None));
        let frames_open = Arc::new(AtomicBool::new(false));
        let remote_desc_ready = Arc::new(AtomicBool::new(false));

        let peer = Arc::new(P2pPeer {
            pc: pc.clone(),
            frames_dc: frames_dc.clone(),
            frames_open: frames_open.clone(),
            remote_desc_ready: remote_desc_ready.clone(),
        });

        let inserted={
            if let Ok(active)=self.authorized.lock(){if active.contains(&viewer_id){if let Ok(mut map)=self.peers.lock(){map.insert(viewer_id.clone(),peer);true}else{false}}else{false}}else{false}
        };
        if !inserted{let _=pc.close().await;return Err("会话已结束".into());}

        // 监听本地 ICE 候选并通过信令发给控制端
        let sig_ice = signal_tx.clone();
        let vid_ice = viewer_id.clone();
        pc.on_ice_candidate(Box::new(move |cand: Option<RTCIceCandidate>| {
            let sig = sig_ice.clone();
            let vid = vid_ice.clone();
            Box::pin(async move {
                if let Some(c) = cand {
                    if let Ok(mut init) = c.to_json() {
                        // webrtc-rs 0.11 的 to_json() 常返回 sdpMid=None 且 sdpMLineIndex=None，
                        // Chromium/WebView2 会直接拒收，必须补齐 sdpMLineIndex=Some(0)！
                        if init.sdp_mid.is_none() && init.sdp_mline_index.is_none() {
                            init.sdp_mline_index = Some(0);
                        }
                        let _ = sig.send(
                            json!({
                                "type": "p2p_ice",
                                "viewer_id": vid,
                                "candidate": init
                            })
                            .to_string(),
                        );
                    }
                }
            })
        }));

        // 监听连接断开自动清理，无缝回落服务端中继
        let peers_state = self.peers.clone();
        let vid_state = viewer_id.clone();
        let open_state = frames_open.clone();
        pc.on_peer_connection_state_change(Box::new(move |st: RTCPeerConnectionState| {
            let peers = peers_state.clone();
            let vid = vid_state.clone();
            let open = open_state.clone();
            Box::pin(async move {
                if matches!(
                    st,
                    RTCPeerConnectionState::Failed
                        | RTCPeerConnectionState::Disconnected
                        | RTCPeerConnectionState::Closed
                ) {
                    open.store(false, Ordering::Relaxed);
                    if let Ok(mut map) = peers.lock() {
                        if map.get(&vid).is_some_and(|p|Arc::ptr_eq(&p.frames_open,&open)){map.remove(&vid);}
                    }
                }
            })
        }));

        // 接收控制端创建的 frames / ctrl DataChannel
        let dc_slot = frames_dc.clone();
        let dc_open = frames_open.clone();
        let ctrl_tx = ctrl_in_tx.clone();
        let vid_dc = viewer_id.clone();
        pc.on_data_channel(Box::new(move |dc: Arc<RTCDataChannel>| {
            let label = dc.label().to_string();
            let slot = dc_slot.clone();
            let open_flag = dc_open.clone();
            let c_tx = ctrl_tx.clone();
            let vid = vid_dc.clone();
            Box::pin(async move {
                if label == "frames" {
                    // webrtc-rs 收到远端创建的 DataChannel 时可能已处于 Open 状态，需立即激活！
                    if dc.ready_state() == RTCDataChannelState::Open {
                        if let Ok(mut g) = slot.lock() {
                            *g = Some(dc.clone());
                        }
                        open_flag.store(true, Ordering::Relaxed);
                    }
                    let dc_for_open = dc.clone();
                    let slot_open = slot.clone();
                    let flag_open = open_flag.clone();
                    dc.on_open(Box::new(move || {
                        let d = dc_for_open.clone();
                        let s = slot_open.clone();
                        let f = flag_open.clone();
                        Box::pin(async move {
                            if let Ok(mut g) = s.lock() {
                                *g = Some(d);
                            }
                            f.store(true, Ordering::Relaxed);
                        })
                    }));

                    let flag_close = open_flag.clone();
                    let slot_close = slot.clone();
                    dc.on_close(Box::new(move || {
                        let f = flag_close.clone();
                        let s = slot_close.clone();
                        Box::pin(async move {
                            f.store(false, Ordering::Relaxed);
                            if let Ok(mut g) = s.lock() {
                                *g = None;
                            }
                        })
                    }));
                } else if label == "ctrl" {
                    // 通过 P2P UDP 直接接收键鼠控制指令，超低延迟！
                    dc.on_message(Box::new(move |msg: DataChannelMessage| {
                        let tx = c_tx.clone();
                        let v = vid.clone();
                        Box::pin(async move {
                            if msg.data.len()<=2048{
                                if let Ok(txt)=String::from_utf8(msg.data.to_vec()){
                                    if serde_json::from_str::<Value>(&txt).ok().as_ref().and_then(|value|value.get("type")).and_then(|kind|kind.as_str())==Some("mouse_move"){
                                        // Free pointer moves may be skipped rather than accumulating stale input.
                                        let _=tx.try_send((v,txt));
                                    }
                                }
                            }
                        })
                    }));
                }
            })
        }));

        let offer = RTCSessionDescription::offer(sdp)
            .map_err(|e| format!("解析 SDP Offer 失败: {e}"))?;
        pc.set_remote_description(offer)
            .await
            .map_err(|e| format!("设置 RemoteDescription 失败: {e}"))?;

        // 标记远端 SDP 就绪，并立刻冲刷早到的 ICE 候选，彻底消除打洞竞态！
        remote_desc_ready.store(true, Ordering::Release);
        let queued_ice: Vec<RTCIceCandidateInit> = self
            .pending_ice
            .lock()
            .ok()
            .and_then(|mut map| map.remove(&viewer_id))
            .unwrap_or_default();
        for init in queued_ice {
            let _ = pc.add_ice_candidate(init).await;
        }

        let answer = pc
            .create_answer(None)
            .await
            .map_err(|e| format!("生成 SDP Answer 失败: {e}"))?;

        let mut gather_complete = pc.gathering_complete_promise().await;
        pc.set_local_description(answer.clone())
            .await
            .map_err(|e| format!("设置 LocalDescription 失败: {e}"))?;

        // 等待最多 1.8 秒让本地 Host + STUN srflx 候选全部收集完成并直接内嵌进 SDP Answer，
        // 彻底避免 trickle ICE 在浏览器与 webrtc-rs 之间的兼容性或丢包问题！
        let _ = tokio::time::timeout(
            std::time::Duration::from_millis(1800),
            gather_complete.recv(),
        )
        .await;

        let final_sdp = pc
            .local_description()
            .await
            .map(|d| d.sdp)
            .unwrap_or(answer.sdp);

        let _ = signal_tx.send(
            json!({
                "type": "p2p_answer",
                "viewer_id": viewer_id,
                "sdp": final_sdp
            })
            .to_string(),
        );

        Ok(())
    }

    pub async fn handle_ice_candidate(&self, viewer_id: &str, cand_val: &Value) {
        let Ok(init) = serde_json::from_value::<RTCIceCandidateInit>(cand_val.clone()) else {
            return;
        };
        if init.candidate.trim().is_empty() {
            return;
        }
        let ready_pc = self.peers.lock().ok().and_then(|map| {
            map.get(viewer_id).and_then(|p| {
                if p.remote_desc_ready.load(Ordering::Acquire) {
                    Some(p.pc.clone())
                } else {
                    None
                }
            })
        });
        if let Some(pc) = ready_pc {
            let _ = pc.add_ice_candidate(init).await;
        } else if let Ok(mut pending) = self.pending_ice.lock() {
            let entry = pending.entry(viewer_id.to_string()).or_default();
            if entry.len() < 64 {
                entry.push(init);
            }
        }
    }

    pub async fn remove_peer(&self, viewer_id: &str) {
        let removed = self
            .peers
            .lock()
            .ok()
            .and_then(|mut map| map.remove(viewer_id));
        if let Some(peer) = removed {
            peer.frames_open.store(false, Ordering::Relaxed);
            let _ = peer.pc.close().await;
        }
    }

    pub async fn close_all(&self) {
        if let Ok(mut active)=self.authorized.lock(){active.clear();}
        if let Ok(mut pending)=self.pending_ice.lock(){pending.clear();}
        let all: Vec<Arc<P2pPeer>> = self
            .peers
            .lock()
            .ok()
            .map(|mut map| map.drain().map(|(_, v)| v).collect())
            .unwrap_or_default();
        for peer in all {
            peer.frames_open.store(false, Ordering::Relaxed);
            let _ = peer.pc.close().await;
        }
    }
}

fn default_ice_servers() -> Vec<RTCIceServer> {
    vec![RTCIceServer {
        urls: vec![
            "stun:stun.chat.bilibili.com:3478".to_string(),
            "stun:stun.l.google.com:19302".to_string(),
        ],
        ..Default::default()
    }]
}

fn parse_ice_servers(val: Option<&Value>) -> Vec<RTCIceServer> {
    let Some(arr) = val.and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in arr {
        let urls: Vec<String> = if let Some(u) = item.get("urls").and_then(|v| v.as_str()) {
            if u.trim().is_empty() {
                Vec::new()
            } else {
                vec![u.trim().to_string()]
            }
        } else if let Some(list) = item.get("urls").and_then(|v| v.as_array()) {
            list.iter()
                .filter_map(|x| x.as_str().map(|s| s.trim().to_string()))
                .filter(|s| !s.is_empty())
                .collect()
        } else {
            Vec::new()
        };
        if urls.is_empty() {
            continue;
        }
        let username = item
            .get("username")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let credential = item
            .get("credential")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        out.push(RTCIceServer {
            urls,
            username,
            credential,
            ..Default::default()
        });
    }
    out
}
