use rand::Rng;
use crate::stream_policy::StreamPolicy;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IceServerConfig {
    pub urls: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub credential: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    pub initialized: bool,
    pub brand_name: String,
    pub bind_addr: String,
    pub public_url: String,
    /// "sqlite" (内置零依赖默认) | "mysql" | "postgres"
    pub db_mode: String,
    pub sqlite_path: String,
    /// 外部数据库 DSN（自定义模式保存）
    #[serde(default)]
    pub external_db_dsn: String,
    #[serde(default)]
    pub db_profile: String,
    pub jwt_secret: String,
    pub allow_register: bool,
    pub default_fps: u32,
    pub default_quality: u8,
    pub max_bitrate_mbps: u32,
    #[serde(default="default_max_fps")]
    pub max_fps: u32,
    #[serde(default="default_max_quality")]
    pub max_quality: u8,
    pub ice_servers: Vec<IceServerConfig>,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            initialized: false,
            brand_name: "UULink 远程".to_string(),
            bind_addr: "0.0.0.0:9527".to_string(),
            public_url: String::new(),
            db_mode: "sqlite".to_string(),
            sqlite_path: "data/uulink.db".to_string(),
            external_db_dsn: String::new(),
            db_profile: String::new(),
            jwt_secret: generate_random_hex(32),
            allow_register: false,
            default_fps: 60,
            default_quality: 82,
            max_bitrate_mbps: 50,
            max_fps: default_max_fps(),
            max_quality: default_max_quality(),
            ice_servers: vec![
                IceServerConfig {
                    urls: "stun:stun.qq.com:3478".to_string(),
                    username: String::new(),
                    credential: String::new(),
                },
                IceServerConfig {
                    urls: "stun:stun.miwifi.com:3478".to_string(),
                    username: String::new(),
                    credential: String::new(),
                },
                IceServerConfig {
                    urls: "stun:stun.l.google.com:19302".to_string(),
                    username: String::new(),
                    credential: String::new(),
                },
            ],
        }
    }
}

fn default_max_fps()->u32{120}
fn default_max_quality()->u8{96}
impl ServerConfig{
    pub fn stream_policy(&self)->StreamPolicy{StreamPolicy{default_fps:self.default_fps,default_quality:self.default_quality,max_fps:self.max_fps,max_quality:self.max_quality,max_bitrate_mbps:self.max_bitrate_mbps}.normalized()}
}

pub fn generate_random_hex(bytes_len: usize) -> String {
    let mut rng = rand::thread_rng();
    let mut buf = vec![0u8; bytes_len];
    rng.fill(&mut buf[..]);
    hex::encode(buf)
}

pub fn config_path() -> PathBuf {
    std::env::var("UULINK_CONFIG")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("data/config.toml"))
}

pub fn load_or_default(path: &Path) -> ServerConfig {
    if path.exists() {
        if let Ok(raw) = fs::read_to_string(path) {
            if let Ok(cfg) = toml::from_str::<ServerConfig>(&raw) {
                return cfg;
            }
        }
    }
    let mut cfg = ServerConfig::default();
    if let Ok(bind) = std::env::var("UULINK_BIND") {
        if !bind.trim().is_empty() {
            cfg.bind_addr = bind;
        }
    }
    cfg
}

pub fn save_config(path: &Path, cfg: &ServerConfig) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| format!("创建配置目录失败: {e}"))?;
        }
    }
    let serialized = toml::to_string_pretty(cfg).map_err(|e| format!("序列化配置失败: {e}"))?;
    let parent=path.parent().filter(|p|!p.as_os_str().is_empty()).unwrap_or_else(||Path::new("."));
    let temp=parent.join(format!(".uulink-config-{}.tmp",generate_random_hex(12)));
    let mut opts=fs::OpenOptions::new();opts.write(true).create_new(true);
    #[cfg(unix)]{use std::os::unix::fs::OpenOptionsExt;opts.mode(0o600);}
    let result=(|| -> std::io::Result<()> {
        let mut file=opts.open(&temp)?;file.write_all(serialized.as_bytes())?;file.sync_all()?;drop(file);
        fs::rename(&temp,path)?;
        #[cfg(unix)]{fs::File::open(parent)?.sync_all()?;}
        Ok(())
    })();
    if result.is_err(){let _=fs::remove_file(&temp);return Err("原子保存配置失败".into())}
    Ok(())
}
