use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicBool, AtomicUsize, Ordering},
    Arc, Mutex,
};
use std::time::Duration;
use tauri::AppHandle;

const OFFICIAL_MANIFEST_URLS: &[&str] = &[
    "https://gh-proxy.com/https://github.com/niocoders/uulink/releases/latest/download/latest.json",
    "https://ghfast.top/https://github.com/niocoders/uulink/releases/latest/download/latest.json",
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
            message: "已开启后台无感自动更新（无需确认）".to_string(),
            auto_update: true,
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

async fn fetch_manifest(client: &reqwest::Client, server_url: &str) -> Result<UpdateManifest, String> {
    let mut urls: Vec<String> = Vec::new();
    if !server_url.is_empty() {
        urls.push(format!("{server_url}/api/client/latest"));
    }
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

async fn download_and_verify(
    client: &reqwest::Client,
    asset: &PlatformAsset,
    version: &str,
) -> Result<PathBuf, String> {
    let mut urls: Vec<String> = Vec::new();
    for m in &asset.mirror_urls {
        if !m.trim().is_empty() {
            urls.push(m.trim().to_string());
        }
    }
    if !asset.url.trim().is_empty() {
        urls.push(asset.url.trim().to_string());
    }

    let safe_ver: String = version
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-')
        .collect();
    let dst = std::env::temp_dir().join(format!("uulink-silent-update-{safe_ver}.exe"));

    let mut last_err = "下载更新包失败".to_string();
    for url in urls {
        let resp = match client.get(&url).timeout(Duration::from_secs(90)).send().await {
            Ok(r) if r.status().is_success() => r,
            Ok(r) => {
                last_err = format!("下载返回 HTTP {}", r.status());
                continue;
            }
            Err(e) => {
                last_err = format!("网络错误: {e}");
                continue;
            }
        };
        let bytes = match resp.bytes().await {
            Ok(b) => b,
            Err(e) => {
                last_err = format!("读取安装包失败: {e}");
                continue;
            }
        };
        // 必须是合法的 Windows PE 可执行文件 ("MZ")
        if bytes.len() < 256 * 1024 || &bytes[..2] != b"MZ" {
            last_err = "下载文件校验失败（非有效 Windows 安装包）".to_string();
            continue;
        }
        // SHA-256 完整性校验
        if !asset.sha256.trim().is_empty() {
            let mut hasher = Sha256::new();
            hasher.update(&bytes);
            let actual = hex::encode(hasher.finalize());
            if !actual.eq_ignore_ascii_case(asset.sha256.trim()) {
                last_err = "安装包 SHA-256 校验不一致，已自动丢弃".to_string();
                continue;
            }
        }
        std::fs::write(&dst, &bytes).map_err(|e| format!("写入临时安装包失败: {e}"))?;
        return Ok(dst);
    }
    Err(last_err)
}

#[cfg(target_os = "windows")]
fn apply_silent_windows_update(app: &AppHandle, installer_path: &PathBuf) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let current_exe = std::env::current_exe().map_err(|e| format!("获取当前程序路径失败: {e}"))?;
    let bat_path = std::env::temp_dir().join("uulink-apply-update.cmd");
    let inst_str = installer_path.to_string_lossy();
    let exe_str = current_exe.to_string_lossy();

    let script = format!(
        "@echo off\r\n\
         timeout /t 2 /nobreak >nul\r\n\
         start \"\" /wait \"{inst_str}\" /S\r\n\
         timeout /t 1 /nobreak >nul\r\n\
         start \"\" \"{exe_str}\"\r\n\
         del /f /q \"{inst_str}\" >nul 2>&1\r\n\
         del /f /q \"%~f0\" >nul 2>&1\r\n"
    );
    std::fs::write(&bat_path, script).map_err(|e| format!("创建静默升级脚本失败: {e}"))?;

    std::process::Command::new("cmd")
        .args(["/C", &bat_path.to_string_lossy()])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("启动静默升级失败: {e}"))?;

    // 立即退出旧进程释放文件句柄，2 秒后 NSIS /S 静默覆盖并自动重新拉起新版
    app.exit(0);
    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn apply_silent_windows_update(_app: &AppHandle, _installer_path: &PathBuf) -> Result<(), String> {
    Err("当前平台暂仅支持 Windows 无感静默覆盖更新".to_string())
}

/// 检查并在后台免确认静默更新（若当前有远控会话在线，则自动避让等待空闲）
pub async fn check_and_apply_silent_update(
    app: AppHandle,
    updater: Arc<UpdaterState>,
    active_viewers: Arc<AtomicUsize>,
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

    let Some(win_asset) = manifest.windows_x64 else {
        updater.update_status(
            "idle",
            format!("发现新版本 v{remote_ver}，但暂无对应平台安装包"),
            Some(remote_ver),
        );
        updater.busy.store(false, Ordering::SeqCst);
        return updater.get_status();
    };

    updater.update_status(
        "downloading",
        format!("发现新版本 v{remote_ver}，正在后台无感下载..."),
        Some(remote_ver.clone()),
    );

    let installer_path = match download_and_verify(&client, &win_asset, &remote_ver).await {
        Ok(p) => p,
        Err(e) => {
            updater.update_status("error", format!("下载更新失败: {e}"), Some(remote_ver));
            updater.busy.store(false, Ordering::SeqCst);
            return updater.get_status();
        }
    };

    // 远控会话智能避让：如果此时正有人在远控这台电脑，等待远控结束再覆盖重启
    if active_viewers.load(Ordering::Relaxed) > 0 {
        updater.update_status(
            "waiting_idle",
            format!("v{remote_ver} 已就绪，当前有远控会话，结束控制后自动无感安装"),
            Some(remote_ver.clone()),
        );
        while active_viewers.load(Ordering::Relaxed) > 0 {
            tokio::time::sleep(Duration::from_secs(5)).await;
        }
    }

    updater.update_status(
        "installing",
        format!("正在无感静默安装 v{remote_ver} 并自动重启..."),
        Some(remote_ver.clone()),
    );

    if let Err(e) = apply_silent_windows_update(&app, &installer_path) {
        updater.update_status("error", e, Some(remote_ver));
    }

    updater.busy.store(false, Ordering::SeqCst);
    updater.get_status()
}

/// 客户端启动后常驻后台的免确认自动更新协程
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
