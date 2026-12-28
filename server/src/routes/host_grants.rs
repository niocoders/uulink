use crate::{auth::{AuthUser,claims_current,verify_password},db::HostGrantRecord,host_grant::{GrantTransport,HEADER_SCHEME,MAX_GRANT_SECONDS,generate_secret,secret_digest,one_header},state::AppState};
use axum::{extract::{ConnectInfo,Path,State},http::{header,HeaderMap,StatusCode},response::IntoResponse,Json};
use chrono::Utc;
use serde::Deserialize;
use serde_json::{json,Value};
use std::net::SocketAddr;

type GrantError=(StatusCode,Json<Value>);
fn error(status:StatusCode,message:&str)->GrantError{(status,Json(json!({"error":message})))}
pub async fn trusted_transport(state:&AppState,peer:Option<SocketAddr>,headers:&HeaderMap)->Option<GrantTransport>{
    let transport=GrantTransport::configured(&state.config.read().await.bind_addr)?;
    transport.permits(peer,headers).then_some(transport)
}
fn cancel_session(state:&AppState,device_id:&str,expected_id:Option<&str>){
    if let Some(host)=state.hosts.get(device_id){
        if let Some(session)=host.grant_session.as_ref(){
            if expected_id.is_none_or(|id|session.id==id){session.cancel();}
        }
    }
}
#[derive(Deserialize)]
pub struct IssueGrant{password:String,#[serde(default)]confirmed_local:bool}
/// Only the account owning the already-enrolled device may issue a dedicated grant.
/// Native client must show a local consent dialog; password re-auth is independently checked here.
pub async fn issue(State(state):State<AppState>,AuthUser(claims):AuthUser,Path(device_id):Path<String>,
    peer:Option<ConnectInfo<SocketAddr>>,headers:HeaderMap,Json(req):Json<IssueGrant>)->Result<impl IntoResponse,GrantError>{
    let transport=trusted_transport(&state,peer.map(|c|c.0),&headers).await.ok_or_else(||error(StatusCode::FORBIDDEN,"持久设备授权未启用或并非受信 HTTPS 代理连接"))?;
    if !req.confirmed_local||req.password.is_empty()||req.password.len()>1024{return Err(error(StatusCode::BAD_REQUEST,"需要本机明确授权并重新验证当前账号密码"))}
    let db=state.require_db().await.map_err(|_|error(StatusCode::SERVICE_UNAVAILABLE,"数据库不可用"))?;
    let device=db.get_device(&device_id).await.map_err(|_|error(StatusCode::SERVICE_UNAVAILABLE,"设备查询失败"))?;
    if !crate::auth::can_control_device(&claims,device.as_ref()){return Err(error(StatusCode::FORBIDDEN,"仅设备所属账号可签发被控待命授权"))}
    let user=db.find_user_by_username(&claims.username).await.map_err(|_|error(StatusCode::SERVICE_UNAVAILABLE,"账号查询失败"))?
        .filter(|u|u.id==claims.sub&&u.auth_epoch==claims.auth_epoch).ok_or_else(||error(StatusCode::UNAUTHORIZED,"账号已失效"))?;
    let verified=tokio::task::spawn_blocking(move||verify_password(&req.password,&user.password_hash)).await.unwrap_or(false);
    if !verified{return Err(error(StatusCode::UNAUTHORIZED,"账号密码验证失败"))}
    let _gate=state.update_gate.lock().await;
    if super::update::pending(){return Err(error(StatusCode::CONFLICT,"服务端正在维护"))}
    if !claims_current(&state,&claims).await{return Err(error(StatusCode::UNAUTHORIZED,"账号已失效"))}
    let token=generate_secret().map_err(|_|error(StatusCode::SERVICE_UNAVAILABLE,"授权随机数不可用"))?;
    let g=HostGrantRecord{device_id:device_id.clone(),owner_id:claims.sub,auth_epoch:claims.auth_epoch,
        grant_id:uuid::Uuid::new_v4().to_string(),token_hash:secret_digest(&token).ok_or_else(||error(StatusCode::SERVICE_UNAVAILABLE,"授权生成失败"))?,
        generation:transport.generation,expires_at:Utc::now().timestamp()+MAX_GRANT_SECONDS};
    db.issue_host_grant(&g).await.map_err(|_|error(StatusCode::CONFLICT,"设备授权未创建，设备或账号状态可能已经变化"))?;
    // Replacing a grant revokes any prior host-only connection, never the normal manual host.
    cancel_session(&state,&device_id,None);
    Ok(([(header::CACHE_CONTROL,"no-store")],Json(json!({"device_id":device_id,"owner_id":claims.sub,"origin":transport.origin,"expires_at":g.expires_at,"token":token}))))
}
/// Normal account owner can revoke even if durable transport has since been disabled.
/// This path accepts no durable secret, only the existing AuthUser account credential.
pub async fn revoke(State(state):State<AppState>,AuthUser(claims):AuthUser,Path(device_id):Path<String>)->Result<Json<Value>,GrantError>{
    let _gate=state.update_gate.lock().await;
    if super::update::pending(){return Err(error(StatusCode::CONFLICT,"服务端正在维护"))}
    if !claims_current(&state,&claims).await{return Err(error(StatusCode::UNAUTHORIZED,"账号已失效"))}
    let db=state.require_db().await.map_err(|_|error(StatusCode::SERVICE_UNAVAILABLE,"数据库不可用"))?;
    let device=db.get_device(&device_id).await.map_err(|_|error(StatusCode::SERVICE_UNAVAILABLE,"设备查询失败"))?;
    if !crate::auth::can_control_device(&claims,device.as_ref()){return Err(error(StatusCode::FORBIDDEN,"仅设备所属账号可撤销授权"))}
    let grant=db.revoke_host_grant(&device_id,claims.sub,claims.auth_epoch,None).await.map_err(|_|error(StatusCode::CONFLICT,"设备授权撤销未完成"))?;
    if let Some(id)=grant.as_deref(){cancel_session(&state,&device_id,Some(id));}
    Ok(Json(json!({"revoked":grant.is_some()})))
}
/// A local client without a live account login can revoke its OWN grant using its exact
/// host-only credential. This is the only HTTP endpoint accepting that credential.
pub async fn revoke_self(State(state):State<AppState>,Path(device_id):Path<String>,peer:Option<ConnectInfo<SocketAddr>>,headers:HeaderMap)->Result<Json<Value>,GrantError>{
    let transport=trusted_transport(&state,peer.map(|c|c.0),&headers).await.ok_or_else(||error(StatusCode::FORBIDDEN,"持久设备授权未启用或非受信 HTTPS 代理连接"))?;
    let digest=one_header(&headers,"authorization").and_then(|s|s.strip_prefix(HEADER_SCHEME)).and_then(secret_digest)
        .ok_or_else(||error(StatusCode::UNAUTHORIZED,"设备授权无效"))?;
    let _gate=state.update_gate.lock().await;
    if super::update::pending(){return Err(error(StatusCode::CONFLICT,"服务端正在维护"))}
    let db=state.require_db().await.map_err(|_|error(StatusCode::SERVICE_UNAVAILABLE,"数据库不可用"))?;
    let grant=db.find_current_host_grant(&device_id,&digest,&transport.generation,Utc::now().timestamp()).await
        .map_err(|_|error(StatusCode::SERVICE_UNAVAILABLE,"设备授权查询失败"))?.ok_or_else(||error(StatusCode::UNAUTHORIZED,"设备授权无效或已失效"))?;
    let removed=db.revoke_host_grant(&device_id,grant.owner_id,grant.auth_epoch,Some(&grant.grant_id)).await
        .map_err(|_|error(StatusCode::CONFLICT,"设备授权撤销未完成"))?;
    if let Some(id)=removed.as_deref(){cancel_session(&state,&device_id,Some(id));}
    Ok(Json(json!({"revoked":removed.is_some()})))
}
