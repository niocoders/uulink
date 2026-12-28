mod input_state;
#[path = "../../shared/stream_policy.rs"]
mod stream_policy;
#[path = "../../shared/realtime_queue.rs"]
mod realtime_queue;
mod capture;
mod files;
mod host_agent;
mod input;
mod p2p;
mod privacy;
mod rdp;
mod updater;

use capture::{list_monitors, LocalMonitor};
use host_agent::{run_host_agent, HostAgentConfig};
use privacy::set_privacy_curtain;
use rand::Rng;
use rdp::{check_local_rdp_enabled, launch_local_mstsc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicBool, AtomicUsize, Ordering},
    Arc, Mutex,
};
use updater::{download_update, launch_verified_install, check_and_apply_silent_update, spawn_background_updater, UpdateStatusDto, UpdaterState};
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    AppHandle, Manager, State,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct LocalIdentity {
    device_id: String,
    access_password: String,
    #[serde(default)]
    server_url: String,
    // Read legacy identity only to remove persisted bearer token; never serialize it again.
    #[serde(default,skip_serializing)]
    token: String,
}

#[derive(Debug, Serialize)]
pub struct HostInfoDto {
    pub device_id: String,
    pub hostname: String,
    pub os: String,
    pub access_password: String,
    pub monitors: Vec<LocalMonitor>,
    pub rdp_enabled: bool,
    pub agent_running: bool,
    pub privacy_active: bool,
    pub agent_connected:bool,
    pub active_viewers:usize,
}

struct ClientState {
    identity: Mutex<LocalIdentity>,
    agent_running: Arc<AtomicBool>,
    agent_task:tokio::sync::Mutex<Option<AgentTask>>,
    agent_connected:Arc<AtomicBool>,
    agent_stopping:Arc<AtomicBool>,
    privacy_active: Arc<AtomicBool>,
    active_viewers: Arc<AtomicUsize>,
    updater: Arc<UpdaterState>,
    controller_activity:tokio::sync::Mutex<ControllerActivity>,
    install_started:AtomicBool,
}
struct ControllerActivity{busy:bool,rdp_used:bool}
fn installation_gate(host_busy:bool,activity:&ControllerActivity,started:bool)->Result<(),String>{
    if started{return Err("安装器已启动，请先重启客户端".into())}
    if host_busy{return Err("请先暂停本机被控服务并确认会话全部退出".into())}
    if activity.busy{return Err("请先结束客户端内的所有远控会话".into())}
    if activity.rdp_used{return Err("本次启动曾使用 RDP；请关闭外部 RDP 会话并重启 UULink 后再安装".into())}
    Ok(())
}

struct AgentTask{stop:Arc<AtomicBool>,task:tokio::task::JoinHandle<()>}

fn identity_file() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("uulink")
        .join("identity.json")
}

fn load_or_create_identity() -> LocalIdentity {
    let path = identity_file();
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(mut id) = serde_json::from_str::<LocalIdentity>(&raw) {
            if id.device_id.len() >= 6 {
                id.token.clear();id.access_password.clear();save_identity(&id);
                return id;
            }
        }
    }
    let mut rng = rand::thread_rng();
    let device_id: String = (0..8)
        .map(|_| char::from(b'0' + rng.gen_range(0..10)))
        .collect();
    let access_password=String::new();
    let id = LocalIdentity {
        device_id,
        access_password,
        server_url: String::new(),
        token: String::new(),
    };
    save_identity(&id);
    id
}

fn save_identity(id: &LocalIdentity) {
    let path = identity_file();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(raw) = serde_json::to_string_pretty(id) {
        let mut options=fs::OpenOptions::new();options.write(true).create(true).truncate(true);
        #[cfg(unix)]{use std::os::unix::fs::OpenOptionsExt;options.mode(0o600);}
        if let Ok(mut file)=options.open(&path){
            #[cfg(unix)]{use std::os::unix::fs::PermissionsExt;let _=file.set_permissions(fs::Permissions::from_mode(0o600));}
            use std::io::Write;let _=file.write_all(raw.as_bytes());
        }
    }
}

fn os_label() -> String {
    match std::env::consts::OS {
        "windows" => "Windows".to_string(),
        "macos" => "macOS".to_string(),
        other => other.to_string(),
    }
}

#[tauri::command]
async fn get_host_info(state: State<'_, ClientState>) -> Result<HostInfoDto, String> {
    let id = state
        .identity
        .lock()
        .map_err(|_| "锁异常".to_string())?
        .clone();
    let host = hostname::get()
        .map(|h| h.to_string_lossy().to_string())
        .unwrap_or_else(|_| "MyPC".to_string());
    let monitors = tokio::task::spawn_blocking(list_monitors)
        .await
        .unwrap_or_default();
    let rdp_enabled = check_local_rdp_enabled().await;
    Ok(HostInfoDto {
        device_id: id.device_id,
        hostname: host,
        os: os_label(),
        access_password: id.access_password,
        monitors,
        rdp_enabled,
        agent_running: state.agent_running.load(Ordering::Relaxed),
        privacy_active: state.privacy_active.load(Ordering::Relaxed),
        agent_connected:state.agent_connected.load(Ordering::Relaxed),
        active_viewers:state.active_viewers.load(Ordering::Relaxed),
    })
}

#[derive(Debug,Serialize)]
struct LocalHostStatus{running:bool,connected:bool,stopping:bool,active_viewers:usize}
#[tauri::command]
fn get_local_host_status(state:State<'_,ClientState>)->LocalHostStatus{
    LocalHostStatus{running:state.agent_running.load(Ordering::Relaxed),connected:state.agent_connected.load(Ordering::Relaxed),
        stopping:state.agent_stopping.load(Ordering::Relaxed),active_viewers:state.active_viewers.load(Ordering::Relaxed)}
}
fn trusted_server_url(raw:&str,allow_insecure_http:bool)->bool{
    let Ok(u)=reqwest::Url::parse(raw)else{return false};
    let local=matches!(u.host_str(),Some("localhost"|"127.0.0.1"|"[::1]"|"::1"));
    u.host_str().is_some()&&u.username().is_empty()&&u.password().is_none()&&u.query().is_none()&&u.fragment().is_none()&&u.path()=="/"&&
        (u.scheme()=="https"||(u.scheme()=="http"&&(local||allow_insecure_http)))&&u.port()!=Some(0)
}
#[tauri::command]
async fn start_host_agent(app:AppHandle,state:State<'_,ClientState>,server_url:String,token:String,access_password:String,confirmed:bool,allow_insecure_http:bool)->Result<(),String>{
    if !confirmed{return Err("必须由本机用户明确开启被控服务".into())}
    if token.trim().is_empty(){return Err("请先登录，再启动被控服务".into())}
    if !trusted_server_url(&server_url,allow_insecure_http){return Err("服务器地址无效或尚未确认 HTTP 明文风险".into())}
    let server_url=reqwest::Url::parse(&server_url).map_err(|_|"服务地址无效".to_string())?.origin().ascii_serialization();
    let mut task_slot=state.agent_task.lock().await;
    if state.install_started.load(Ordering::SeqCst){return Err("安装器已启动；请完成或取消安装后重启客户端".into())}
    if task_slot.as_ref().is_some_and(|a|!a.task.is_finished()){return Err("本机被控服务已开启或正在停止；请先暂停".into())}
    if let Some(old)=task_slot.take(){let _=old.task.await;}
    let id={
        let mut guard=state.identity.lock().map_err(|_|"锁异常".to_string())?;
        let _=access_password;guard.access_password.clear();
        guard.server_url=server_url.clone();guard.token.clear();save_identity(&guard);guard.clone()
    };
    let stop=Arc::new(AtomicBool::new(false));let stop_for_task=stop.clone();
    state.agent_running.store(true,Ordering::Relaxed);state.agent_connected.store(false,Ordering::Relaxed);
    state.agent_stopping.store(false,Ordering::Relaxed);
    let running=state.agent_running.clone();let connected=state.agent_connected.clone();
    let stopping=state.agent_stopping.clone();let privacy=state.privacy_active.clone();let viewers=state.active_viewers.clone();
    let host=hostname::get().map(|h|h.to_string_lossy().to_string()).unwrap_or_else(|_|"MyPC".to_string());
    let cfg=HostAgentConfig{server_url,device_id:id.device_id,hostname:host,os:os_label(),token};
    let task=tokio::spawn(async move{
        run_host_agent(app,cfg,stop_for_task,privacy,viewers,connected.clone()).await;
        connected.store(false,Ordering::Relaxed);stopping.store(false,Ordering::Relaxed);running.store(false,Ordering::Relaxed);
    });
    *task_slot=Some(AgentTask{stop,task});Ok(())
}
async fn stop_local_host(state:&ClientState)->Result<(),String>{
    let mut slot=state.agent_task.lock().await;
    if let Some(mut agent)=slot.take(){
        state.agent_stopping.store(true,Ordering::Relaxed);
        agent.stop.store(true,Ordering::Relaxed);
        if tokio::time::timeout(std::time::Duration::from_secs(12),&mut agent.task).await.is_err(){
            *slot=Some(agent);return Err("正在停止被控连接，请稍候再试".into())
        }
    }
    state.agent_running.store(false,Ordering::Relaxed);state.agent_connected.store(false,Ordering::Relaxed);
    state.agent_stopping.store(false,Ordering::Relaxed);state.active_viewers.store(0,Ordering::Relaxed);
    Ok(())
}
#[tauri::command]
async fn stop_host_agent(state:State<'_,ClientState>)->Result<(),String>{stop_local_host(state.inner()).await}

#[tauri::command]
fn update_access_password(state: State<'_, ClientState>, password: String) -> Result<(), String> {
    let mut guard = state.identity.lock().map_err(|_| "锁异常".to_string())?;
    let _=password;guard.access_password.clear();save_identity(&guard);
    Err("旧版访问验证码功能已停用；仅所属账号可连接".into())
}

#[tauri::command]
fn set_privacy_screen(
    app: AppHandle,
    state: State<'_, ClientState>,
    enabled: bool,
) -> Result<bool, String> {
    let active = set_privacy_curtain(&app, enabled)?;
    state.privacy_active.store(active, Ordering::Relaxed);
    Ok(active)
}

#[tauri::command]
async fn check_rdp_status() -> bool {
    check_local_rdp_enabled().await
}

#[tauri::command]
fn enable_windows_rdp() -> Result<String, String> {
    rdp::enable_windows_rdp()
}

#[tauri::command]
async fn launch_mstsc(state:State<'_,ClientState>,address: String) -> Result<String, String> {
    let mut activity=state.controller_activity.lock().await;
    if state.install_started.load(Ordering::SeqCst){return Err("安装器已启动，请先重启客户端".into())}
    activity.rdp_used=true;launch_local_mstsc(&address)
}

#[tauri::command]
async fn set_controller_busy(state:State<'_,ClientState>,busy:bool)->Result<(),String>{
    let mut activity=state.controller_activity.lock().await;
    if busy&&state.install_started.load(Ordering::SeqCst){return Err("安装器已启动，请先重启客户端".into())}
    activity.busy=busy;Ok(())
}
#[tauri::command]
async fn mark_rdp_used(state:State<'_,ClientState>)->Result<(),String>{
    let mut activity=state.controller_activity.lock().await;
    if state.install_started.load(Ordering::SeqCst){return Err("安装器已启动，请先重启客户端".into())}
    // External MSTSC processes cannot be reliably observed. Conservatively disable in-app
    // installer launch for this app lifetime once an RDP tunnel has been requested.
    activity.rdp_used=true;Ok(())
}

#[tauri::command]
fn get_update_status(state: State<'_, ClientState>) -> UpdateStatusDto {
    state.updater.get_status()
}

#[tauri::command]
async fn check_update_now(
    app: AppHandle,
    state: State<'_, ClientState>,
) -> Result<UpdateStatusDto, String> {
    if state.install_started.load(Ordering::SeqCst){return Err("安装器已启动，请先重启客户端".into())}
    Ok(check_and_apply_silent_update(
        app,
        state.updater.clone(),
        state.active_viewers.clone(),
    )
    .await)
}

#[tauri::command]
async fn download_verified_update(state: State<'_, ClientState>, version: String) -> Result<UpdateStatusDto, String> {
    if state.install_started.load(Ordering::SeqCst){return Err("安装器已启动，请先重启客户端".into())}
    download_update(state.updater.clone(), version).await
}
#[tauri::command]
async fn install_verified_update(state:State<'_,ClientState>)->Result<UpdateStatusDto,String>{
    // Hold both lifecycle locks until the visible installer has been launched or declined.
    let task=state.agent_task.lock().await;
    let activity=state.controller_activity.lock().await;
    let host_busy=task.as_ref().is_some_and(|a|!a.task.is_finished())||state.agent_running.load(Ordering::SeqCst)||state.agent_stopping.load(Ordering::SeqCst)||state.active_viewers.load(Ordering::SeqCst)>0;
    installation_gate(host_busy,&activity,state.install_started.load(Ordering::SeqCst))?;
    // Fail closed even if an invoke is cancelled while a native confirmation dialog is open.
    state.install_started.store(true,Ordering::SeqCst);
    let result=launch_verified_install(state.updater.clone()).await;
    if !matches!(&result,Ok(status) if status.state=="install_started"){state.install_started.store(false,Ordering::SeqCst);}
    result
}
#[tauri::command]
fn window_start_dragging(app: AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.start_dragging();
    }
}

#[tauri::command]
fn window_minimize(app: AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.minimize();
    }
}

#[tauri::command]
fn window_toggle_maximize(app: AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        if w.is_maximized().unwrap_or(false) {
            let _ = w.unmaximize();
        } else {
            let _ = w.maximize();
        }
    }
}

#[tauri::command]
fn window_close(app: AppHandle) {
    // 点击关闭默认隐藏到系统托盘，保持后台被控在线
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.hide();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let identity = load_or_create_identity();
    let active_viewers = Arc::new(AtomicUsize::new(0));
    let updater = Arc::new(UpdaterState::new());
    let bg_viewers = active_viewers.clone();
    let bg_updater = updater.clone();
    let agent_running = Arc::new(AtomicBool::new(false));
    let privacy_active = Arc::new(AtomicBool::new(false));

    let state = ClientState {
        identity: Mutex::new(identity),
        agent_running,
        agent_task:tokio::sync::Mutex::new(None),
        agent_connected:Arc::new(AtomicBool::new(false)),
        agent_stopping:Arc::new(AtomicBool::new(false)),
        privacy_active,
        active_viewers,
        updater,
        controller_activity:tokio::sync::Mutex::new(ControllerActivity{busy:true,rdp_used:false}),
        install_started:AtomicBool::new(false),
    };

    tauri::Builder::default()
        .manage(state)
        .setup(move |app| {
            // Local opt-in is required after every application launch; no persisted bearer token.
            spawn_background_updater(app.handle().clone(), bg_updater, bg_viewers);
            let show_item = MenuItem::with_id(app, "show", "显示主界面", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "完全退出 UULink", true, None::<&str>)?;
            let stop_item=MenuItem::with_id(app,"stop-host","暂停本机被控 / 结束连接",true,None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item,&stop_item,&quit_item])?;

            let mut builder = TrayIconBuilder::with_id("uulink-main")
                .menu(&menu)
                .tooltip("UULink · 本机被控已暂停")
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.show();
                            let _ = w.set_focus();
                        }
                    }
                    "stop-host" => {
                        let app=app.clone();tauri::async_runtime::spawn(async move{
                            let state=app.state::<ClientState>();let _=stop_local_host(state.inner()).await;
                        });
                    }
                    "quit" => {
                        let app=app.clone();tauri::async_runtime::spawn(async move{
                            {let state=app.state::<ClientState>();let _=stop_local_host(state.inner()).await;}
                            app.exit(0);
                        });
                    }
                    _ => {}
                });

            if let Some(icon) = app.default_window_icon() {
                builder = builder.icon(icon.clone());
            }
            let _ = builder.build(app);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_host_info,
            get_local_host_status,
            start_host_agent,
            stop_host_agent,
            update_access_password,
            set_privacy_screen,
            check_rdp_status,
            enable_windows_rdp,
            launch_mstsc,
            get_update_status,
            check_update_now,
            download_verified_update,
            install_verified_update,
            set_controller_busy,
            mark_rdp_used,
            window_start_dragging,
            window_minimize,
            window_toggle_maximize,
            window_close
        ])
        .run(tauri::generate_context!())
        .expect("error while running UULink client");
}

#[cfg(test)]
mod consent_tests{
    use super::*;
    #[test]fn installer_only_when_all_local_control_idle(){
        let idle=ControllerActivity{busy:false,rdp_used:false};
        assert!(installation_gate(false,&idle,false).is_ok());
        assert!(installation_gate(true,&idle,false).is_err());
        assert!(installation_gate(false,&idle,true).is_err());
        assert!(installation_gate(false,&ControllerActivity{busy:true,rdp_used:false},false).is_err());
        assert!(installation_gate(false,&ControllerActivity{busy:false,rdp_used:true},false).is_err());
    }
    #[test]fn service_origin_requires_explicit_http_consent(){
        for value in ["https://desk.example.com","https://desk.example.com:9527/","http://127.0.0.1:9527","http://localhost:9527"]{assert!(trusted_server_url(value,false),"{value}");}
        for value in ["http://desk.example.com","http://192.168.1.2:9527"]{assert!(!trusted_server_url(value,false),"{value}");assert!(trusted_server_url(value,true),"{value}");}
        for value in ["https://name:password@desk.example.com","https://desk.example.com/api","https://desk.example.com/?token=example","file:///tmp/example","http://desk.example.com:0"]{assert!(!trusted_server_url(value,true),"{value}");}
    }
    #[test]fn local_identity_does_not_serialize_bearer(){
        let identity=LocalIdentity{device_id:"12345678".into(),access_password:String::new(),server_url:"https://desk.example.com".into(),token:"synthetic-test-token".into()};
        let serialized=serde_json::to_string(&identity).unwrap();
        assert!(!serialized.contains("synthetic-test-token"));assert!(!serialized.contains("\"token\""));
    }
}
