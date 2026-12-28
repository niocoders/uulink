use crate::config::ServerConfig;
use crate::db::Database;
use axum::extract::ws::Message;
use chrono::{DateTime, Utc};
use dashmap::DashMap;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::{mpsc, RwLock};

#[derive(Clone)]
pub struct WsSender(crate::realtime_queue::QueueSender<Message,Arc<Vec<u8>>>);
impl WsSender{
    pub fn send(&self,message:Message)->Result<(),()>{
        let bytes=match &message{Message::Text(s)=>s.len(),Message::Binary(b)|Message::Ping(b)|Message::Pong(b)=>b.len(),_=>128};
        self.0.send(message,bytes)
    }
    pub fn frame(&self,frame:Arc<Vec<u8>>)->Result<(),()> { self.0.frame(frame) }
}
pub fn ws_queue()->(WsSender,crate::realtime_queue::QueueReceiver<Message,Arc<Vec<u8>>>){
    let(tx,rx)=crate::realtime_queue::queue();(WsSender(tx),rx)
}
pub type RdpBridgePair = (
    mpsc::UnboundedSender<Vec<u8>>,
    Option<mpsc::UnboundedReceiver<Vec<u8>>>,
);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonitorInfo {
    pub id: u32,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub is_primary: bool,
}

#[derive(Clone)]
pub struct OnlineHost {
    pub conn_id: String,
    pub device_id: String,
    pub name: String,
    pub os: String,
    pub monitors: Vec<MonitorInfo>,
    pub tx: WsSender,
    pub connected_at: DateTime<Utc>,
    /// 当前正在操控该主机的控制端列表 (viewer_id -> tx)
    pub viewers: Arc<DashMap<String, WsSender>>,
    pub grant_session:Option<crate::host_grant::GrantSession>,
}
impl OnlineHost {
    pub fn permits_control(&self)->bool{self.grant_session.as_ref().is_none_or(|session|session.active())}
}

#[derive(Clone)]
pub struct AppState {
    pub config_path: PathBuf,
    pub config: Arc<RwLock<ServerConfig>>,
    pub db: Arc<RwLock<Option<Database>>>,
    pub hosts: Arc<DashMap<String, OnlineHost>>,
    pub rdp_streams: Arc<DashMap<String, RdpBridgePair>>,
    pub started_at: DateTime<Utc>,
    pub update_gate: Arc<tokio::sync::Mutex<()>>,
    pub tickets:Arc<crate::tickets::TicketStore>,
}

impl AppState {
    pub fn new(config_path: PathBuf, config: ServerConfig, db: Option<Database>) -> Self {
        Self {
            config_path,
            config: Arc::new(RwLock::new(config)),
            db: Arc::new(RwLock::new(db)),
            hosts: Arc::new(DashMap::new()),
            rdp_streams: Arc::new(DashMap::new()),
            started_at: Utc::now(),
            update_gate: Arc::new(tokio::sync::Mutex::new(())),
            tickets:Arc::new(crate::tickets::TicketStore::default()),
        }
    }

    pub async fn require_db(&self) -> Result<Database, String> {
        self.db
            .read()
            .await
            .clone()
            .ok_or_else(|| "服务端尚未完成初始化，请先在网页完成安装向导".to_string())
    }
}
