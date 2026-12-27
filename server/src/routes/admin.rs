use crate::auth::{AdminUser,hash_password};
use crate::config::{save_config, IceServerConfig};
use crate::state::{AppState, MonitorInfo};
use axum::{extract::{State,Path,Query}, http::{StatusCode,header}, Json};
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
        "default_fps": cfg.stream_policy().default_fps,
        "default_quality": cfg.stream_policy().default_quality,
        "max_bitrate_mbps": cfg.stream_policy().max_bitrate_mbps,
        "max_fps":cfg.stream_policy().max_fps,
        "max_quality":cfg.stream_policy().max_quality,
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
    pub max_fps: Option<u32>,
    pub max_quality: Option<u8>,
    pub ice_servers: Option<Vec<IceServerConfig>>,
}

pub async fn update_config(
    State(state): State<AppState>,
    AdminUser(admin): AdminUser,
    Json(req): Json<UpdateConfigReq>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let _gate=state.update_gate.lock().await;
    if super::update::pending(){return Err(account_error(StatusCode::CONFLICT,"系统正在维护"))}
    let db=state.require_db().await.map_err(|e|account_error(StatusCode::SERVICE_UNAVAILABLE,&e))?;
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
        cfg.default_fps = v.clamp(10, 120);
    }
    if let Some(v) = req.default_quality {
        cfg.default_quality = v.clamp(35, 96);
    }
    if let Some(v) = req.max_bitrate_mbps {
        cfg.max_bitrate_mbps = v.clamp(1, 500);
    }
    if let Some(v)=req.max_fps{cfg.max_fps=v;}
    if let Some(v)=req.max_quality{cfg.max_quality=v;}
    let policy=cfg.stream_policy();cfg.default_fps=policy.default_fps;cfg.default_quality=policy.default_quality;cfg.max_fps=policy.max_fps;cfg.max_quality=policy.max_quality;cfg.max_bitrate_mbps=policy.max_bitrate_mbps;
    if let Some(v) = req.ice_servers {
        cfg.ice_servers = v;
    }
    // The event is an intent, not a claim that the separate filesystem write succeeded.
    db.append_event(admin.sub,"config_change_requested","global","").await.map_err(|e|account_error(StatusCode::SERVICE_UNAVAILABLE,&e))?;
    save_config(&state.config_path, &cfg).map_err(|e| {
        (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e })))
    })?;
    *guard = cfg;
    // Keep configuration write lock across non-blocking policy publication so no older policy can follow it.
    let packet=axum::extract::ws::Message::Text(json!({"type":"stream_policy","policy":policy}).to_string());
    for host in state.hosts.iter(){let _=host.tx.send(packet.clone());for viewer in host.viewers.iter(){let _=viewer.value().send(packet.clone());}}
    Ok(Json(json!({ "ok": true,"stream_policy":policy })))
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

type AccountError=(StatusCode,Json<serde_json::Value>);
fn account_error(code:StatusCode,msg:&str)->AccountError{(code,Json(json!({"error":msg})))}
fn valid_password(password:&str)->bool{(12..=128).contains(&password.chars().count())}
#[derive(Deserialize)]pub struct CreateUserReq{pub username:String,pub password:String}
pub async fn create_user(State(state):State<AppState>,AdminUser(admin):AdminUser,Json(req):Json<CreateUserReq>)->Result<Json<serde_json::Value>,AccountError>{
    let username=req.username.trim().to_owned();
    if !(3..=64).contains(&username.chars().count())||username.chars().any(|c|c.is_control()||c.is_whitespace())||!valid_password(&req.password){
        return Err(account_error(StatusCode::BAD_REQUEST,"用户名 3–64 位且不含空白；密码 12–128 位"))
    }
    let _gate=state.update_gate.lock().await;
    if super::update::pending(){return Err(account_error(StatusCode::CONFLICT,"系统正在维护"))}
    let db=state.require_db().await.map_err(|e|account_error(StatusCode::SERVICE_UNAVAILABLE,&e))?;
    let hash=tokio::task::spawn_blocking(move||hash_password(&req.password)).await.map_err(|_|account_error(StatusCode::INTERNAL_SERVER_ERROR,"生成密码哈希失败"))?;
    let user=db.admin_create_user(admin.sub,&username,&hash).await.map_err(|e|account_error(StatusCode::CONFLICT,&e))?;
    Ok(Json(json!({"user":user})))
}
#[derive(Deserialize)]pub struct AccountPolicyReq{pub action:String,#[serde(default)]pub password:Option<String>}
pub async fn account_policy(State(state):State<AppState>,AdminUser(admin):AdminUser,Path(id):Path<i64>,Json(req):Json<AccountPolicyReq>)->Result<Json<serde_json::Value>,AccountError>{
    let _gate=state.update_gate.lock().await;
    if super::update::pending(){return Err(account_error(StatusCode::CONFLICT,"系统正在维护"))}
    let db=state.require_db().await.map_err(|e|account_error(StatusCode::SERVICE_UNAVAILABLE,&e))?;
    let user=db.list_users().await.map_err(|e|account_error(StatusCode::INTERNAL_SERVER_ERROR,&e))?.into_iter().find(|u|u.id==id).ok_or_else(||account_error(StatusCode::NOT_FOUND,"账号不存在"))?;
    if user.role!="user"{return Err(account_error(StatusCode::FORBIDDEN,"保护管理员账号；此界面仅管理普通用户"))}
    let devices=db.list_devices(Some(id)).await.map_err(|e|account_error(StatusCode::INTERNAL_SERVER_ERROR,&e))?;
    if devices.iter().any(|d|state.hosts.contains_key(&d.device_id))||!state.rdp_streams.is_empty(){
        return Err(account_error(StatusCode::CONFLICT,"请先让该账号设备离线并结束 RDP 会话，以免中断正在使用的远程桌面"))
    }
    let magnitude=user.auth_epoch.checked_abs().and_then(|n|n.checked_add(1)).ok_or_else(||account_error(StatusCode::CONFLICT,"账号授权版本超限"))?;
    let (next,hash)=match req.action.as_str(){
        "disable" if user.auth_epoch>=0=>(-magnitude,None),
        "enable" if user.auth_epoch<0=>(magnitude,None),
        "reset_password"=>{
            let password=req.password.filter(|p|valid_password(p)).ok_or_else(||account_error(StatusCode::BAD_REQUEST,"新密码需 12–128 位"))?;
            let hash=tokio::task::spawn_blocking(move||hash_password(&password)).await.map_err(|_|account_error(StatusCode::INTERNAL_SERVER_ERROR,"生成密码哈希失败"))?;
            (if user.auth_epoch<0{-magnitude}else{magnitude},Some(hash))
        }
        _=>return Err(account_error(StatusCode::BAD_REQUEST,"未知操作或账号已处于该状态"))
    };
    let action=match req.action.as_str(){"disable"=>"account_disabled","enable"=>"account_enabled",_=>"account_password_reset"};
    db.admin_account_policy(admin.sub,id,user.auth_epoch,next,hash.as_deref(),action).await.map_err(|e|account_error(StatusCode::CONFLICT,&e))?;
    Ok(Json(json!({"ok":true,"disabled":next<0,"sessions_revoked":true})))
}

#[derive(Deserialize)]
pub struct AuditQuery{pub before:Option<i64>,pub limit:Option<u32>}
pub async fn audit(State(state):State<AppState>,AdminUser(_):AdminUser,Query(q):Query<AuditQuery>)->Result<impl axum::response::IntoResponse,AccountError>{
    if q.before.is_some_and(|id|id<=0){return Err(account_error(StatusCode::BAD_REQUEST,"审计分页参数无效"))}
    let db=state.require_db().await.map_err(|e|account_error(StatusCode::SERVICE_UNAVAILABLE,&e))?;
    let limit=q.limit.unwrap_or(50).clamp(1,100) as usize;
    let mut events=db.audit_page(q.before,limit as u32).await.map_err(|e|account_error(StatusCode::SERVICE_UNAVAILABLE,&e))?;
    let more=events.len()>limit;events.truncate(limit);
    let next=if more{events.last().map(|e|e.id)}else{None};
    Ok(([(header::CACHE_CONTROL,"no-store")],Json(json!({"events":events,"next_before":next}))))
}
