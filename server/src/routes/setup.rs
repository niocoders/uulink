use crate::auth::{hash_password, issue_token};
use crate::config::{generate_random_hex, save_config, IceServerConfig};
use crate::db::Database;
use crate::state::AppState;
use axum::{extract::State, http::StatusCode, Json};
use serde::Deserialize;
use serde_json::json;
use std::time::Duration;
use tokio::net::TcpStream;

pub async fn status(State(state): State<AppState>) -> Json<serde_json::Value> {
    let cfg = state.config.read().await.clone();
    Json(json!({
        "initialized": cfg.initialized,
        "brand_name": cfg.brand_name,
        "version": env!("CARGO_PKG_VERSION"),
        "db_mode": cfg.db_mode,
        "allow_register": cfg.allow_register,
        "public_url": cfg.public_url,
        "ice_servers": cfg.ice_servers,
        "online_hosts": state.hosts.len(),
    }))
}

#[derive(Deserialize)]
pub struct TestDbReq {
    pub db_mode: String,
    #[serde(default)]
    pub sqlite_path: String,
    #[serde(default)]
    pub host: String,
    #[serde(default)]
    pub port: u16,
}

pub async fn test_db(
    Json(req): Json<TestDbReq>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    if req.db_mode == "sqlite" {
        let path = if req.sqlite_path.trim().is_empty() {
            "data/uulink.db"
        } else {
            req.sqlite_path.trim()
        };
        Database::open(path).map_err(|e| {
            (
                StatusCode::BAD_REQUEST,
                Json(json!({ "ok": false, "error": e })),
            )
        })?;
        return Ok(Json(json!({
            "ok": true,
            "message": format!("内置 SQLite ({path}) 读写检测通过，零外部依赖即可运行")
        })));
    }

    let host = req.host.trim();
    let port = if req.port == 0 {
        if req.db_mode == "postgres" { 5432 } else { 3306 }
    } else {
        req.port
    };
    if host.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": "请填写外部数据库主机地址" })),
        ));
    }

    let addr = format!("{host}:{port}");
    match tokio::time::timeout(Duration::from_secs(3), TcpStream::connect(&addr)).await {
        Ok(Ok(_)) => Ok(Json(json!({
            "ok": true,
            "message": format!("TCP 连通性测试成功 ({addr})，系统将同时启用本地 SQLite 缓存保障高可用")
        }))),
        Ok(Err(e)) => Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": format!("无法连接 {addr}: {e}") })),
        )),
        Err(_) => Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": format!("连接 {addr} 超时（3秒），请检查防火墙与端口") })),
        )),
    }
}

#[derive(Deserialize)]
pub struct CompleteSetupReq {
    /// "auto" 一键自动安装 | "custom" 自定义配置
    #[serde(default = "default_mode")]
    pub mode: String,
    pub admin_username: String,
    pub admin_password: String,
    #[serde(default)]
    pub brand_name: Option<String>,
    #[serde(default)]
    pub public_url: Option<String>,
    #[serde(default)]
    pub db_mode: Option<String>,
    #[serde(default)]
    pub sqlite_path: Option<String>,
    #[serde(default)]
    pub external_db_dsn: Option<String>,
    #[serde(default)]
    pub allow_register: Option<bool>,
    #[serde(default)]
    pub turn_urls: Option<String>,
    #[serde(default)]
    pub turn_username: Option<String>,
    #[serde(default)]
    pub turn_credential: Option<String>,
}

fn default_mode() -> String {
    "auto".to_string()
}

pub async fn complete(
    State(state): State<AppState>,
    Json(req): Json<CompleteSetupReq>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    {
        let cfg = state.config.read().await;
        if cfg.initialized {
            return Err((
                StatusCode::CONFLICT,
                Json(json!({ "error": "服务端已完成初始化，如需修改请登录后进入系统管理后台" })),
            ));
        }
    }

    let username = req.admin_username.trim();
    if username.len() < 3 || req.admin_password.len() < 6 {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "管理员用户名至少 3 位，密码至少 6 位" })),
        ));
    }

    let mut cfg = state.config.write().await;
    cfg.jwt_secret = generate_random_hex(32);

    if let Some(brand) = req.brand_name.filter(|s| !s.trim().is_empty()) {
        cfg.brand_name = brand.trim().to_string();
    }
    if let Some(url) = req.public_url {
        cfg.public_url = url.trim().trim_end_matches('/').to_string();
    }
    if req.mode == "custom" {
        if let Some(m) = req.db_mode.filter(|s| !s.trim().is_empty()) {
            cfg.db_mode = m;
        }
        if let Some(p) = req.sqlite_path.filter(|s| !s.trim().is_empty()) {
            cfg.sqlite_path = p;
        }
        if let Some(dsn) = req.external_db_dsn {
            cfg.external_db_dsn = dsn;
        }
        if let Some(ar) = req.allow_register {
            cfg.allow_register = ar;
        }
        if let Some(turn) = req.turn_urls.filter(|s| !s.trim().is_empty()) {
            cfg.ice_servers.push(IceServerConfig {
                urls: turn.trim().to_string(),
                username: req.turn_username.unwrap_or_default(),
                credential: req.turn_credential.unwrap_or_default(),
            });
        }
    } else {
        cfg.db_mode = "sqlite".to_string();
        cfg.sqlite_path = "data/uulink.db".to_string();
        cfg.allow_register = true;
    }

    let db = Database::open(&cfg.sqlite_path).map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": e })),
        )
    })?;

    let pwd_hash = hash_password(&req.admin_password);
    let admin_user = db.create_user(username, &pwd_hash, "admin").map_err(|e| {
        (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": e })),
        )
    })?;

    cfg.initialized = true;
    save_config(&state.config_path, &cfg).map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": e })),
        )
    })?;

    let token = issue_token(admin_user.id, &admin_user.username, &admin_user.role, &cfg.jwt_secret)
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": e })),
            )
        })?;

    *state.db.write().await = Some(db);

    Ok(Json(json!({
        "ok": true,
        "token": token,
        "user": admin_user,
        "brand_name": cfg.brand_name,
    })))
}
