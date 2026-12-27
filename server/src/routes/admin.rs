use crate::auth::AdminUser;
use crate::config::{save_config, IceServerConfig};
use crate::state::{AppState, MonitorInfo};
use axum::{extract::State, http::StatusCode, Json};
use chrono::Utc;
use serde::Deserialize;
use serde_json::json;

pub async fn overview(
    State(state): State<AppState>,
    AdminUser(_admin): AdminUser,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let db = state.require_db().await.map_err(|e| {
        (StatusCode::SERVICE_UNAVAILABLE, Json(json!({ "error": e })))
    })?;
    let users = db.list_users().await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"error": e}))))?;
    let devices = db.list_devices(None).await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"error": e}))))?;
    let online_hosts = state.hosts.len();
    let active_sessions: usize = state.hosts.iter().map(|h| h.viewers.len()).sum();
    let uptime_secs = (Utc::now() - state.started_at).num_seconds().max(0);
    let cfg = state.config.read().await.clone();

    Ok(Json(json!({
        "version": env!("CARGO_PKG_VERSION"),
        "uptime_secs": uptime_secs,
        "total_users": users.len(),
        "total_devices": devices.len(),
        "online_hosts": online_hosts,
        "active_sessions": active_sessions,
        "db_mode": db.kind().as_str(),
        "configured_db_mode": cfg.db_mode,
        "brand_name": cfg.brand_name
    })))
}

pub async fn get_config(
    State(state): State<AppState>,
    AdminUser(_admin): AdminUser,
) -> Json<serde_json::Value> {
    let cfg = state.config.read().await.clone();
    Json(json!({
        "brand_name": cfg.brand_name,
        "public_url": cfg.public_url,
        "db_mode": state.require_db().await.ok().map(|db|db.kind().as_str()).unwrap_or("unknown"),
        "db_profile": cfg.db_profile,
        "sqlite_path": cfg.sqlite_path,
        "external_db_configured": !cfg.db_profile.is_empty(),
        "allow_register": cfg.allow_register,
        "default_fps": cfg.default_fps,
        "default_quality": cfg.default_quality,
        "max_bitrate_mbps": cfg.max_bitrate_mbps,
        "ice_servers": cfg.ice_servers.iter().map(|s| json!({"urls":s.urls, "username":s.username, "credential_configured":!s.credential.is_empty()})).collect::<Vec<_>>()
    }))
}

#[derive(Deserialize)]
pub struct UpdateConfigReq {
    pub brand_name: Option<String>,
    pub public_url: Option<String>,
    pub allow_register: Option<bool>,
    pub default_fps: Option<u32>,
    pub default_quality: Option<u8>,
    pub max_bitrate_mbps: Option<u32>,
    pub ice_servers: Option<Vec<IceServerConfig>>,
}

pub async fn update_config(
    State(state): State<AppState>,
    AdminUser(_admin): AdminUser,
    Json(req): Json<UpdateConfigReq>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let mut guard = state.config.write().await;
    let mut cfg = guard.clone();
    if let Some(v) = req.brand_name.filter(|s| !s.trim().is_empty()) {
        cfg.brand_name = v.trim().to_string();
    }
    if let Some(v) = req.public_url {
        cfg.public_url = v.trim().trim_end_matches('/').to_string();
    }
    if let Some(v) = req.allow_register {
        cfg.allow_register = v;
    }
    if let Some(v) = req.default_fps {
        cfg.default_fps = v.clamp(15, 120);
    }
    if let Some(v) = req.default_quality {
        cfg.default_quality = v.clamp(30, 100);
    }
    if let Some(v) = req.max_bitrate_mbps {
        cfg.max_bitrate_mbps = v.clamp(1, 500);
    }
    if let Some(v) = req.ice_servers {
        cfg.ice_servers = v;
    }
    save_config(&state.config_path, &cfg).map_err(|e| {
        (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e })))
    })?;
    *guard = cfg;
    Ok(Json(json!({ "ok": true })))
}

pub async fn list_users(
    State(state): State<AppState>,
    AdminUser(_admin): AdminUser,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let db = state.require_db().await.map_err(|e| {
        (StatusCode::SERVICE_UNAVAILABLE, Json(json!({ "error": e })))
    })?;
    let users = db.list_users().await.map_err(|e| {
        (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e })))
    })?;
    Ok(Json(json!({ "users": users })))
}

pub async fn list_all_devices(
    State(state): State<AppState>,
    AdminUser(_admin): AdminUser,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let db = state.require_db().await.map_err(|e| {
        (StatusCode::SERVICE_UNAVAILABLE, Json(json!({ "error": e })))
    })?;
    let list = db.list_devices(None).await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"error":e}))))?;
    let devices: Vec<_> = list
        .into_iter()
        .map(|d| {
            let online = state.hosts.contains_key(&d.device_id);
            let monitors: Vec<MonitorInfo> = state
                .hosts
                .get(&d.device_id)
                .map(|h| h.monitors.clone())
                .unwrap_or_else(|| serde_json::from_str(&d.monitors_json).unwrap_or_default());
            json!({
                "device_id": d.device_id,
                "owner_id": d.owner_id,
                "name": d.name,
                "remark": d.remark,
                "os": d.os,
                "online": online,
                "monitors": monitors,
                "last_seen": d.last_seen,
            })
        })
        .collect();
    Ok(Json(json!({ "devices": devices })))
}
