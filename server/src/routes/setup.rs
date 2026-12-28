use crate::auth::{hash_password, issue_token};
use crate::config::{generate_random_hex, save_config, IceServerConfig};
use crate::db::Database;
use crate::state::AppState;
use axum::{extract::State, http::StatusCode, Json};
use serde::Deserialize;
use serde_json::json;


pub async fn status(State(state): State<AppState>) -> Json<serde_json::Value> {
    let cfg = state.config.read().await.clone();
    Json(json!({
        "initialized": cfg.initialized,
        "brand_name": cfg.brand_name,
        "version": env!("CARGO_PKG_VERSION"),
        "db_mode": state.require_db().await.ok().map(|db|db.kind().as_str()).unwrap_or("sqlite"),
        "allow_register": cfg.allow_register,
        "public_url": cfg.public_url,
        "ice_servers_configured": cfg.ice_servers.len(),
        "online_hosts": state.hosts.len(),
    }))
}

fn validate_setup_sqlite_path(path: &str) -> Result<(), (StatusCode, Json<serde_json::Value>)> {
    use std::path::{Component, Path};
    let p = Path::new(path);
    if p.is_absolute() || !p.starts_with("data") || p.components().any(|c| !matches!(c, Component::Normal(_))) || p.extension().and_then(|s| s.to_str()) != Some("db") {
        return Err((StatusCode::BAD_REQUEST, Json(json!({"error":"网页安装仅允许 data/ 下的 .db 文件；其他路径请在服务器本地配置"}))));
    }
    Ok(())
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
    State(state): State<AppState>,
    Json(req): Json<TestDbReq>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    if state.config.read().await.initialized {
        return Err((StatusCode::FORBIDDEN, Json(json!({"error":"安装向导已关闭；数据库迁移需独立管理员操作"}))));
    }
    if req.db_mode == "sqlite" {
        let path = if req.sqlite_path.trim().is_empty() {
            "data/uulink.db"
        } else {
            req.sqlite_path.trim()
        };
        validate_setup_sqlite_path(path)?;
        Database::open(path).await.map_err(|e| {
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

    Err((StatusCode::NOT_IMPLEMENTED, Json(json!({"ok":false,"error":"安装向导仅初始化 SQLite；完成后可在管理员后台通过独立数据库迁移流程切换"}))))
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

    if req.mode == "custom" && req.db_mode.as_deref().is_some_and(|m| m != "sqlite") {
        return Err((StatusCode::NOT_IMPLEMENTED, Json(json!({"error":"请先使用 SQLite 初始化，完成后通过管理员后台迁移至已配置的外部数据库"}))));
    }
    if let Some(path) = req.sqlite_path.as_deref().filter(|p| !p.trim().is_empty()) {
        validate_setup_sqlite_path(path.trim())?;
    }
    let username = req.admin_username.trim();
    if username.len() < 3 || req.admin_password.len() < 6 {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "管理员用户名至少 3 位，密码至少 6 位" })),
        ));
    }

    let mut cfg = state.config.write().await;
    if cfg.initialized {
        return Err((StatusCode::CONFLICT, Json(json!({"error":"服务端已初始化"}))));
    }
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
        cfg.allow_register = false;
    }

    let db = Database::open(&cfg.sqlite_path).await.map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": e })),
        )
    })?;

    let pwd_hash = hash_password(&req.admin_password);
    let admin_user = db.create_user(username, &pwd_hash, "admin").await.map_err(|e| {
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

    let token = issue_token(admin_user.id, &admin_user.username, &admin_user.role, &cfg.jwt_secret,admin_user.auth_epoch)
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
