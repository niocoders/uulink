use crate::auth::{decode_token, AuthUser};
use crate::db::DeviceRecord;
use crate::state::{AppState, MonitorInfo};
use axum::{
    extract::{Path, State},
    http::{header, HeaderMap, StatusCode},
    Json,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Serialize)]
pub struct DeviceView {
    pub device_id: String,
    pub owner_id: Option<i64>,
    pub name: String,
    pub remark: String,
    pub os: String,
    pub online: bool,
    pub active_viewers: usize,
    pub monitors: Vec<MonitorInfo>,
    pub last_ip: String,
    pub last_seen: String,
}

pub async fn list(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let db = state.require_db().await.map_err(|e| {
        (StatusCode::SERVICE_UNAVAILABLE, Json(json!({ "error": e })))
    })?;
    let owner_filter = if claims.role == "admin" {
        None
    } else {
        Some(claims.sub)
    };
    let records = db.list_devices(owner_filter).map_err(|e| {
        (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e })))
    })?;

    let mut views: Vec<DeviceView> = Vec::with_capacity(records.len());
    for rec in records {
        let online_entry = state.hosts.get(&rec.device_id);
        let (online, viewers, monitors) = if let Some(h) = online_entry {
            (true, h.viewers.len(), h.monitors.clone())
        } else {
            let parsed: Vec<MonitorInfo> =
                serde_json::from_str(&rec.monitors_json).unwrap_or_default();
            (false, 0, parsed)
        };
        views.push(DeviceView {
            device_id: rec.device_id,
            owner_id: rec.owner_id,
            name: rec.name,
            remark: rec.remark,
            os: rec.os,
            online,
            active_viewers: viewers,
            monitors,
            last_ip: rec.last_ip,
            last_seen: rec.last_seen,
        });
    }

    Ok(Json(json!({ "devices": views })))
}

#[derive(Deserialize)]
pub struct RegisterDeviceReq {
    pub device_id: String,
    pub name: String,
    #[serde(default = "default_os")]
    pub os: String,
    #[serde(default)]
    pub access_password: String,
    #[serde(default)]
    pub monitors: Vec<MonitorInfo>,
}

fn default_os() -> String {
    "Windows".to_string()
}

pub async fn register(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<RegisterDeviceReq>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let db = state.require_db().await.map_err(|e| {
        (StatusCode::SERVICE_UNAVAILABLE, Json(json!({ "error": e })))
    })?;

    let mut owner_id: Option<i64> = None;
    if let Some(auth_hdr) = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
    {
        if let Some(tok) = auth_hdr
            .strip_prefix("Bearer ")
            .or_else(|| auth_hdr.strip_prefix("bearer "))
        {
            let secret = state.config.read().await.jwt_secret.clone();
            if let Ok(claims) = decode_token(tok.trim(), &secret) {
                owner_id = Some(claims.sub);
            }
        }
    }

    let rec = DeviceRecord {
        device_id: req.device_id.trim().to_string(),
        owner_id,
        name: req.name.trim().to_string(),
        remark: String::new(),
        os: req.os,
        access_password: req.access_password,
        monitors_json: serde_json::to_string(&req.monitors).unwrap_or_else(|_| "[]".to_string()),
        last_ip: String::new(),
        last_seen: Utc::now().to_rfc3339(),
    };
    db.upsert_device(&rec).map_err(|e| {
        (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e })))
    })?;

    Ok(Json(json!({ "ok": true, "device_id": rec.device_id })))
}

#[derive(Deserialize)]
pub struct UpdateDeviceReq {
    pub remark: Option<String>,
    pub access_password: Option<String>,
    pub bind_to_me: Option<bool>,
}

pub async fn update(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(device_id): Path<String>,
    Json(req): Json<UpdateDeviceReq>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let db = state.require_db().await.map_err(|e| {
        (StatusCode::SERVICE_UNAVAILABLE, Json(json!({ "error": e })))
    })?;
    let bind_uid = if req.bind_to_me.unwrap_or(false) {
        Some(claims.sub)
    } else {
        None
    };
    db.update_device_meta(
        &device_id,
        req.remark.as_deref(),
        req.access_password.as_deref(),
        bind_uid,
    )
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e }))))?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn remove(
    State(state): State<AppState>,
    AuthUser(_claims): AuthUser,
    Path(device_id): Path<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let db = state.require_db().await.map_err(|e| {
        (StatusCode::SERVICE_UNAVAILABLE, Json(json!({ "error": e })))
    })?;
    db.delete_device(&device_id)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e }))))?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
pub struct VerifyDeviceReq {
    pub device_id: String,
    #[serde(default)]
    pub password: String,
}

pub async fn verify(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<VerifyDeviceReq>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let db = state.require_db().await.map_err(|e| {
        (StatusCode::SERVICE_UNAVAILABLE, Json(json!({ "error": e })))
    })?;
    let online = state.hosts.contains_key(&req.device_id);
    if !online {
        return Err((
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "目标设备当前不在线或尚未启动客户端" })),
        ));
    }

    let dev = db.get_device(&req.device_id).ok().flatten();
    let mut authorized = false;

    if let Some(auth_hdr) = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
    {
        if let Some(tok) = auth_hdr
            .strip_prefix("Bearer ")
            .or_else(|| auth_hdr.strip_prefix("bearer "))
        {
            let secret = state.config.read().await.jwt_secret.clone();
            if let Ok(claims) = decode_token(tok.trim(), &secret) {
                if claims.role == "admin"
                    || dev.as_ref().and_then(|d| d.owner_id) == Some(claims.sub)
                {
                    authorized = true;
                }
            }
        }
    }

    if !authorized {
        if let Some(ref d) = dev {
            if d.access_password.is_empty() || d.access_password == req.password {
                authorized = true;
            }
        } else {
            authorized = true;
        }
    }

    if !authorized {
        return Err((
            StatusCode::FORBIDDEN,
            Json(json!({ "error": "访问密码错误" })),
        ));
    }

    Ok(Json(json!({ "ok": true, "online": true })))
}
