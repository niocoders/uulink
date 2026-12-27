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
use updater::{download_update, check_and_apply_silent_update, spawn_background_updater, UpdateStatusDto, UpdaterState};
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
    #[serde(default)]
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
}

struct ClientState {
    identity: Mutex<LocalIdentity>,
    agent_running: Arc<AtomicBool>,
    agent_stop: Mutex<Option<Arc<AtomicBool>>>,
    privacy_active: Arc<AtomicBool>,
    active_viewers: Arc<AtomicUsize>,
    updater: Arc<UpdaterState>,
}

fn identity_file() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("uulink")
        .join("identity.json")
}

fn load_or_create_identity() -> LocalIdentity {
    let path = identity_file();
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(id) = serde_json::from_str::<LocalIdentity>(&raw) {
            if id.device_id.len() >= 6 {
                return id;
            }
        }
    }
    let mut rng = rand::thread_rng();
    let device_id: String = (0..8)
        .map(|_| char::from(b'0' + rng.gen_range(0..10)))
        .collect();
    let access_password: String = (0..6)
        .map(|_| {
            const CHARS: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";
            CHARS[rng.gen_range(0..CHARS.len())] as char
        })
        .collect();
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
        let _ = fs::write(path, raw);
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
    })
}

#[tauri::command]
async fn start_host_agent(
    app: AppHandle,
    state: State<'_, ClientState>,
    server_url: String,
    token: String,
    access_password: String,
) -> Result<(), String> {
    if token.trim().is_empty() { return Err("请先登录，再启动被控服务".into()); }
    // 如果被控服务已在运行且连接参数完全一致，则无需重复断开重连
    let already_same = {
        let guard = state.identity.lock().map_err(|_| "锁异常".to_string())?;
        state.agent_running.load(Ordering::Relaxed)
            && guard.server_url == server_url
            && guard.token == token
            && (access_password.is_empty() || guard.access_password == access_password)
    };
    if already_same {
        return Ok(());
    }

    // 先停旧实例
    if let Ok(mut guard) = state.agent_stop.lock() {
        if let Some(old_stop) = guard.take() {
            old_stop.store(true, Ordering::Relaxed);
        }
    }

    let id = {
        let mut guard = state.identity.lock().map_err(|_| "锁异常".to_string())?;
        if !access_password.is_empty() {
            guard.access_password = access_password.clone();
        }
        guard.server_url = server_url.clone();
        guard.token = token.clone();
        save_identity(&guard);
        guard.clone()
    };

    let stop_flag = Arc::new(AtomicBool::new(false));
    if let Ok(mut guard) = state.agent_stop.lock() {
        *guard = Some(stop_flag.clone());
    }
    state.agent_running.store(true, Ordering::Relaxed);

    let running_flag = state.agent_running.clone();
    let privacy_flag = state.privacy_active.clone();
    let viewers_flag = state.active_viewers.clone();
    state.updater.set_server_url(&server_url);
    let host = hostname::get()
        .map(|h| h.to_string_lossy().to_string())
        .unwrap_or_else(|_| "MyPC".to_string());

    let cfg = HostAgentConfig {
        server_url,
        device_id: id.device_id,
        hostname: host,
        os: os_label(),
        token,
        access_password: id.access_password,
    };

    tauri::async_runtime::spawn(async move {
        run_host_agent(app, cfg, stop_flag, privacy_flag, viewers_flag).await;
        running_flag.store(false, Ordering::Relaxed);
    });

    Ok(())
}

#[tauri::command]
fn stop_host_agent(state: State<'_, ClientState>) -> Result<(), String> {
    if let Ok(mut guard) = state.agent_stop.lock() {
        if let Some(flag) = guard.take() {
            flag.store(true, Ordering::Relaxed);
        }
    }
    state.agent_running.store(false, Ordering::Relaxed);
    if let Ok(mut identity) = state.identity.lock() {
        identity.token.clear();
        save_identity(&identity);
    }
    Ok(())
}

#[tauri::command]
fn update_access_password(state: State<'_, ClientState>, password: String) -> Result<(), String> {
    let mut guard = state.identity.lock().map_err(|_| "锁异常".to_string())?;
    guard.access_password = password;
    save_identity(&guard);
    Ok(())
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
fn launch_mstsc(address: String) -> Result<String, String> {
    launch_local_mstsc(&address)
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
    Ok(check_and_apply_silent_update(
        app,
        state.updater.clone(),
        state.active_viewers.clone(),
    )
    .await)
}

#[tauri::command]
async fn download_verified_update(state: State<'_, ClientState>, version: String) -> Result<UpdateStatusDto, String> {
    download_update(state.updater.clone(), version).await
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
    let startup_identity = identity.clone();
    let active_viewers = Arc::new(AtomicUsize::new(0));
    let updater = Arc::new(UpdaterState::new());
    let bg_viewers = active_viewers.clone();
    let bg_updater = updater.clone();
    let agent_running = Arc::new(AtomicBool::new(false));
    let agent_stop: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);
    let privacy_active = Arc::new(AtomicBool::new(false));

    let boot_running = agent_running.clone();
    let boot_privacy = privacy_active.clone();
    let boot_viewers = active_viewers.clone();
    let boot_updater = updater.clone();

    let state = ClientState {
        identity: Mutex::new(identity),
        agent_running,
        agent_stop,
        privacy_active,
        active_viewers,
        updater,
    };

    tauri::Builder::default()
        .manage(state)
        .setup(move |app| {
            // 软件打开后默认立即启动后台被控服务（若已保存服务器地址）
            if !startup_identity.server_url.trim().is_empty() && !startup_identity.token.trim().is_empty() {
                boot_updater.set_server_url(&startup_identity.server_url);
                let stop_flag = Arc::new(AtomicBool::new(false));
                if let Ok(mut g) = app.state::<ClientState>().agent_stop.lock() {
                    *g = Some(stop_flag.clone());
                }
                boot_running.store(true, Ordering::Relaxed);
                let host = hostname::get()
                    .map(|h| h.to_string_lossy().to_string())
                    .unwrap_or_else(|_| "MyPC".to_string());
                let cfg = HostAgentConfig {
                    server_url: startup_identity.server_url.clone(),
                    device_id: startup_identity.device_id.clone(),
                    hostname: host,
                    os: os_label(),
                    token: startup_identity.token.clone(),
                    access_password: startup_identity.access_password.clone(),
                };
                let app_for_agent = app.handle().clone();
                let running_for_agent = boot_running.clone();
                tauri::async_runtime::spawn(async move {
                    run_host_agent(app_for_agent, cfg, stop_flag, boot_privacy, boot_viewers).await;
                    running_for_agent.store(false, Ordering::Relaxed);
                });
            }
            spawn_background_updater(app.handle().clone(), bg_updater, bg_viewers);
            let show_item = MenuItem::with_id(app, "show", "显示主界面", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "完全退出 UULink", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item, &quit_item])?;

            let mut builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("UULink 远程控制（后台守护中）")
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.show();
                            let _ = w.set_focus();
                        }
                    }
                    "quit" => {
                        app.exit(0);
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
            window_start_dragging,
            window_minimize,
            window_toggle_maximize,
            window_close
        ])
        .run(tauri::generate_context!())
        .expect("error while running UULink client");
}
