use serde::{Deserialize, Serialize};
use std::sync::{
    atomic::{AtomicBool, AtomicUsize, Ordering},
    Arc, Mutex,
};
use std::time::Duration;
use tauri::AppHandle;

const OFFICIAL_MANIFEST_URLS: &[&str] = &[
    "https://github.com/niocoders/uulink/releases/latest/download/latest.json",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlatformAsset {
    pub filename: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub sha256: String,
    pub url: String,
    #[serde(default)]
    pub mirror_urls: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateManifest {
    pub version: String,
    #[serde(default)]
    pub tag: String,
    #[serde(default)]
    pub published_at: String,
    pub windows_x64: Option<PlatformAsset>,
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdateStatusDto {
    pub current_version: String,
    pub latest_version: Option<String>,
    pub state: String,
    pub message: String,
    pub auto_update: bool,
}

impl Default for UpdateStatusDto {
    fn default() -> Self {
        Self {
            current_version: env!("CARGO_PKG_VERSION").to_string(),
            latest_version: None,
            state: "idle".to_string(),
            message: "已开启版本检查；签名更新功能完善前请手动安装官方版本".to_string(),
            auto_update: false,
        }
    }
}

pub struct UpdaterState {
    pub status: Mutex<UpdateStatusDto>,
    pub busy: AtomicBool,
    pub server_url: Mutex<String>,
}

impl UpdaterState {
    pub fn new() -> Self {
        Self {
            status: Mutex::new(UpdateStatusDto::default()),
            busy: AtomicBool::new(false),
            server_url: Mutex::new(String::new()),
        }
    }

    pub fn set_server_url(&self, url: &str) {
        if let Ok(mut g) = self.server_url.lock() {
            *g = url.trim().trim_end_matches('/').to_string();
        }
    }

    pub fn get_status(&self) -> UpdateStatusDto {
        self.status
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    fn update_status(&self, state: &str, msg: impl Into<String>, latest: Option<String>) {
        if let Ok(mut g) = self.status.lock() {
            g.state = state.to_string();
            g.message = msg.into();
            if latest.is_some() {
                g.latest_version = latest;
            }
        }
    }
}

fn parse_semver(raw: &str) -> (u64, u64, u64) {
    let clean = raw.trim().trim_start_matches(['v', 'V']);
    let mut parts = clean.split('.').map(|s| {
        s.chars()
            .take_while(|c| c.is_ascii_digit())
            .collect::<String>()
            .parse::<u64>()
            .unwrap_or(0)
    });
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

pub fn is_newer_version(remote: &str, current: &str) -> bool {
    parse_semver(remote) > parse_semver(current)
}

async fn fetch_manifest(client: &reqwest::Client, _server_url: &str) -> Result<UpdateManifest, String> {
    let mut urls: Vec<String> = Vec::new();
    for u in OFFICIAL_MANIFEST_URLS {
        urls.push((*u).to_string());
    }

    let mut last_err = "无法获取更新清单".to_string();
    for url in urls {
        let Ok(resp) = client
            .get(&url)
            .timeout(Duration::from_secs(8))
            .send()
            .await
        else {
            continue;
        };
        if !resp.status().is_success() {
            last_err = format!("HTTP {}", resp.status());
            continue;
        }
        if let Ok(manifest) = resp.json::<UpdateManifest>().await {
            if !manifest.version.trim().is_empty() && manifest.windows_x64.is_some() {
                return Ok(manifest);
            }
        }
    }
    Err(last_err)
}

pub async fn check_and_apply_silent_update(
    _app: AppHandle,
    updater: Arc<UpdaterState>,
    _active_viewers: Arc<AtomicUsize>,
) -> UpdateStatusDto {
    if updater.busy.swap(true, Ordering::SeqCst) {
        return updater.get_status();
    }

    let current = env!("CARGO_PKG_VERSION");
    updater.update_status("checking", "正在后台检查新版本...", None);

    let client = match reqwest::Client::builder()
        .user_agent(format!("UULink/{current}"))
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            updater.update_status("error", format!("初始化网络客户端失败: {e}"), None);
            updater.busy.store(false, Ordering::SeqCst);
            return updater.get_status();
        }
    };

    let server_url = updater
        .server_url
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default();

    let manifest = match fetch_manifest(&client, &server_url).await {
        Ok(m) => m,
        Err(e) => {
            updater.update_status("idle", format!("暂未检测到更新（{e}）"), None);
            updater.busy.store(false, Ordering::SeqCst);
            return updater.get_status();
        }
    };

    let remote_ver = manifest.version.trim().trim_start_matches(['v', 'V']).to_string();
    if !is_newer_version(&remote_ver, current) {
        updater.update_status(
            "up_to_date",
            format!("当前已是最新版本 v{current}"),
            Some(remote_ver),
        );
        updater.busy.store(false, Ordering::SeqCst);
        return updater.get_status();
    }

    updater.update_status("update_available",
        format!("发现 v{remote_ver}；请从官方发布页核验并手动安装，当前版本不执行未签名自动更新"),
        Some(remote_ver));
    updater.busy.store(false, Ordering::SeqCst);
    updater.get_status()
}

/// 后台检查版本；未启用可信签名安装前不会自动执行程序。
pub fn spawn_background_updater(
    app: AppHandle,
    updater: Arc<UpdaterState>,
    active_viewers: Arc<AtomicUsize>,
) {
    tauri::async_runtime::spawn(async move {
        // 启动 8 秒后首次静默检查，避免影响冷启动速度
        tokio::time::sleep(Duration::from_secs(8)).await;
        loop {
            let _ = check_and_apply_silent_update(
                app.clone(),
                updater.clone(),
                active_viewers.clone(),
            )
            .await;
            // 每 30 分钟静默轮询一次新版本
            tokio::time::sleep(Duration::from_secs(30 * 60)).await;
        }
    });
}
