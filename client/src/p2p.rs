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
    remote_ready: AtomicBool,
}

#[derive(Clone)]
pub struct P2pManager {
    peers: Arc<Mutex<HashMap<String, Arc<P2pPeer>>>>,
    frame_seq: Arc<AtomicU32>,
    authorized:Arc<Mutex<HashSet<String>>>,
    // Trickle ICE can arrive before the asynchronous offer creates its peer or applies SDP.
    // Bounded per authorized viewer; drained once the remote description is installed.
    pending_ice:Arc<Mutex<HashMap<String,Vec<RTCIceCandidateInit>>>>,
}

impl P2pManager {
    pub fn new() -> Self {
        Self {
            peers: Arc::new(Mutex::new(HashMap::new())),
            frame_seq: Arc::new(AtomicU32::new(1)),
            authorized:Arc::new(Mutex::new(HashSet::new())),
            pending_ice:Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn authorize(&self,viewer:&str){if !viewer.is_empty(){if let Ok(mut active)=self.authorized.lock(){active.insert(viewer.to_owned());}}}
    pub fn is_authorized(&self,viewer:&str)->bool{self.authorized.lock().map(|a|a.contains(viewer)).unwrap_or(false)}
    pub async fn revoke(&self,viewer:&str){
        let removed={
            let Ok(mut active)=self.authorized.lock()else{return};active.remove(viewer);
            if let Ok(mut queued)=self.pending_ice.lock(){queued.remove(viewer);}
            let peer=self.peers.lock().ok().and_then(|mut map|map.remove(viewer));
            if let Some(ref p)=peer{p.frames_open.store(false,Ordering::Relaxed);}peer
        };
        if let Some(peer)=removed{let _=peer.pc.close().await;}
    }

    /// 获取 WebRTC frames DataChannel 已打开（直连或 TURN）的控制端数量
    pub fn open_peer_count(&self) -> usize {
        let Ok(map) = self.peers.lock() else {
            return 0;
        };
        map.values()
            .filter(|p| p.frames_open.load(Ordering::Relaxed))
            .count()
    }

    /// 通过 WebRTC DataChannel 向已连接控制端推送视频帧（8 字节分片头；可为直连或 TURN）。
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
        if !self.is_authorized(&viewer_id){return Err("会话已结束".into());}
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

        let peer = Arc::new(P2pPeer {
            pc: pc.clone(),
            frames_dc: frames_dc.clone(),
            frames_open: frames_open.clone(),
            remote_ready: AtomicBool::new(false),
        });

        let inserted={
            if let Ok(active)=self.authorized.lock(){if active.contains(&viewer_id){if let Ok(mut map)=self.peers.lock(){map.insert(viewer_id.clone(),peer.clone());true}else{false}}else{false}}else{false}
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
                    if let Ok(init) = c.to_json() {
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

        // 连接暂时中断时停止 RTC 视频并恢复 WS；短暂恢复可重新使用已打开的通道。
        // 失败/关闭才清除，主动 p2p_stop 则 revoke 该 viewer 的 WebRTC 授权。
        let peers_state = self.peers.clone();
        let vid_state = viewer_id.clone();
        let open_state = frames_open.clone();
        let state_slot = frames_dc.clone();
        pc.on_peer_connection_state_change(Box::new(move |st: RTCPeerConnectionState| {
            let peers = peers_state.clone();
            let vid = vid_state.clone();
            let open = open_state.clone();
            let slot=state_slot.clone();
            Box::pin(async move {
                match st {
                    RTCPeerConnectionState::Disconnected=>open.store(false,Ordering::Relaxed),
                    RTCPeerConnectionState::Failed|RTCPeerConnectionState::Closed=>{
                        open.store(false,Ordering::Relaxed);
                        if let Ok(mut map)=peers.lock(){
                            if map.get(&vid).is_some_and(|p|Arc::ptr_eq(&p.frames_open,&open)){map.remove(&vid);}
                        }
                    }
                    RTCPeerConnectionState::Connected=>{
                        // The slot is present only after on_open and is cleared on_close.
                        if let Ok(map)=peers.lock(){
                            if map.get(&vid).is_some_and(|p|Arc::ptr_eq(&p.frames_open,&open))
                                &&slot.lock().map(|s|s.is_some()).unwrap_or(false){
                                open.store(true,Ordering::Relaxed);
                            }
                        }
                    }
                    _=>{}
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

        // Atomically mark the current peer ready and drain earlier trickle candidates.
        // The lock order is authorization -> pending queue -> peer map; no await while locked.
        let early_ice={
            let active=self.authorized.lock().map_err(|_|"会话状态不可用")?;
            let mut queued=self.pending_ice.lock().map_err(|_|"候选队列不可用")?;
            let map=self.peers.lock().map_err(|_|"连接状态不可用")?;
            if !active.contains(&viewer_id)||!map.get(&viewer_id).is_some_and(|p|Arc::ptr_eq(p,&peer)){
                return Err("会话已结束".into());
            }
            peer.remote_ready.store(true,Ordering::Release);
            queued.remove(&viewer_id).unwrap_or_default()
        };
        for init in early_ice{let _=pc.add_ice_candidate(init).await;}

        let answer = pc
            .create_answer(None)
            .await
            .map_err(|e| format!("生成 SDP Answer 失败: {e}"))?;
        pc.set_local_description(answer.clone())
            .await
            .map_err(|e| format!("设置 LocalDescription 失败: {e}"))?;

        let _ = signal_tx.send(
            json!({
                "type": "p2p_answer",
                "viewer_id": viewer_id,
                "sdp": answer.sdp
            })
            .to_string(),
        );

        Ok(())
    }

    pub async fn handle_ice_candidate(&self, viewer_id: &str, cand_val: &Value) {
        // Reject oversized candidates and do not retain candidates for revoked or unknown viewers.
        if cand_val.to_string().len()>8192{return;}
        let Ok(init)=serde_json::from_value::<RTCIceCandidateInit>(cand_val.clone())else{return};
        let pc={
            let Ok(active)=self.authorized.lock()else{return};
            if !active.contains(viewer_id){return;}
            let Ok(mut queue)=self.pending_ice.lock()else{return};
            let Ok(map)=self.peers.lock()else{return};
            if let Some(peer)=map.get(viewer_id).filter(|p|p.remote_ready.load(Ordering::Acquire)){
                peer.pc.clone()
            }else{
                let pending=queue.entry(viewer_id.to_owned()).or_default();
                if pending.len()<64{pending.push(init);}
                return;
            }
        };
        let _=pc.add_ice_candidate(init).await;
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
        if let Ok(mut queued)=self.pending_ice.lock(){queued.clear();}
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
            "stun:stun.qq.com:3478".to_string(),
            "stun:stun.miwifi.com:3478".to_string(),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn early_ice_is_bounded_and_scoped_to_authorized_viewer(){
        let p=P2pManager::new();
        let candidate=json!({"candidate":"candidate:1 1 udp 2122260223 192.0.2.1 5000 typ host",
                             "sdpMid":"0","sdpMLineIndex":0});
        p.handle_ice_candidate("unknown",&candidate).await;
        assert!(p.pending_ice.lock().unwrap().is_empty());
        p.authorize("v1");p.authorize("v2");
        for _ in 0..100{p.handle_ice_candidate("v1",&candidate).await;}
        p.handle_ice_candidate("v2",&candidate).await;
        assert_eq!(p.pending_ice.lock().unwrap().get("v1").unwrap().len(),64);
        // p2p_stop uses revoke: it removes only this viewer's RTC state.
        p.revoke("v1").await;
        assert!(!p.is_authorized("v1"));assert!(p.is_authorized("v2"));
        p.handle_ice_candidate("v1",&candidate).await;
        let queued=p.pending_ice.lock().unwrap();
        assert!(!queued.contains_key("v1"));assert_eq!(queued.get("v2").unwrap().len(),1);
    }

    #[tokio::test]
    async fn withdrawn_viewer_cannot_restart_rtc_and_close_all_clears_pending(){
        let p=P2pManager::new();
        p.authorize("v1");
        p.revoke("v1").await;
        let (sig_tx,_sig_rx)=mpsc::unbounded_channel();
        let (ctrl_tx,_ctrl_rx)=mpsc::channel(1);
        assert!(p.handle_offer("v1".into(),"invalid SDP".into(),None,sig_tx,ctrl_tx).await.is_err());
        p.authorize("v2");
        p.handle_ice_candidate("v2",&json!({"candidate":"candidate:1 1 udp 2122260223 192.0.2.1 5000 typ host","sdpMid":"0","sdpMLineIndex":0})).await;
        p.close_all().await;
        assert!(!p.is_authorized("v2"));
        assert!(p.pending_ice.lock().unwrap().is_empty());
        assert!(p.peers.lock().unwrap().is_empty());
    }
}
