//! Admin update control plane. The HTTP service never downloads or runs shell code.
//! A locally installed, root-owned systemd worker consumes fixed-format requests.
use crate::{auth::AdminUser, state::AppState};
use axum::{extract::State, http::StatusCode, Json};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{fs::{self, OpenOptions}, io::Write, path::PathBuf};

type ApiError=(StatusCode,Json<Value>);
fn error(code:StatusCode,msg:&str)->ApiError{(code,Json(json!({"error":msg})))}
pub(crate) fn root()->PathBuf{
    std::env::var_os("UULINK_UPDATE_DIR").map(PathBuf::from)
        .unwrap_or_else(||PathBuf::from("/var/lib/uulink-updater"))
}
pub(crate) fn enabled()->bool{
    cfg!(target_os="linux") && root().join("enabled").is_file() && root().join("requests").is_dir()
}
pub fn pending()->bool{
    if !enabled(){return false}
    if root().join("requests/db-migrate").exists() || read_db_status().get("state").and_then(Value::as_str).is_some_and(|s|matches!(s,"migrating"|"queued")){return true}
    if root().join("requests/apply").exists(){return true}
    read_worker_status().get("state").and_then(Value::as_str).is_some_and(|s| matches!(s,"applying"|"queued"))
}
pub(crate) fn read_db_status()->Value{
    let path=root().join("db-status.json");
    if fs::metadata(&path).map(|m|m.len()<=64*1024).unwrap_or(false){if let Ok(s)=fs::read_to_string(path){if let Ok(v)=serde_json::from_str::<Value>(&s){return v}}}
    json!({"state":"idle","message":"尚未迁移"})
}
fn read_worker_status()->Value{
    let path=root().join("status.json");
    if fs::metadata(&path).map(|m|m.len()<=64*1024).unwrap_or(false){
        if let Ok(s)=fs::read_to_string(path){if let Ok(v)=serde_json::from_str::<Value>(&s){return v}}
    }
    json!({"state":"idle","message":"尚未检查版本"})
}
pub(crate) fn enqueue(kind:&str,value:&str)->Result<(),ApiError>{
    if !enabled(){return Err(error(StatusCode::SERVICE_UNAVAILABLE,"尚未安装可信升级执行器，请先由服务器管理员完成初始配置"))}
    if !matches!(kind,"check"|"apply"|"db-migrate"){return Err(error(StatusCode::BAD_REQUEST,"未知升级操作"))}
    let dir=root().join("requests");
    let path=dir.join(kind);
    let temp=dir.join(format!(".{}.{}",kind,uuid::Uuid::new_v4()));
    let mut f=OpenOptions::new().write(true).create_new(true).open(&temp)
        .map_err(|_|error(StatusCode::SERVICE_UNAVAILABLE,"升级请求目录不可写"))?;
    if f.write_all(value.as_bytes()).and_then(|_|f.sync_all()).is_err(){
        let _=fs::remove_file(&temp);return Err(error(StatusCode::INTERNAL_SERVER_ERROR,"无法保存升级请求"));
    }
    drop(f);
    let result=fs::hard_link(&temp,&path);
    let _=fs::remove_file(&temp);
    result.map_err(|e|if e.kind()==std::io::ErrorKind::AlreadyExists {error(StatusCode::CONFLICT,"已有请求正在处理")}else{error(StatusCode::SERVICE_UNAVAILABLE,"无法提交升级请求")})?;
    Ok(())
}
fn version_tuple(v:&str)->Option<(u32,u32,u32)>{
    let mut p=v.split('.');
    fn part(p:&str)->Option<u32>{
        if p.is_empty()||p.len()>6||!p.bytes().all(|b|b.is_ascii_digit())||(p.len()>1&&p.starts_with('0')){return None}
        p.parse().ok()
    }
    let t=(part(p.next()?)?,part(p.next()?)?,part(p.next()?)?);
    if p.next().is_some(){return None}Some(t)
}
pub(crate) fn busy_sessions(state:&AppState)->bool{
    state.hosts.iter().any(|h|!h.viewers.is_empty()) || !state.rdp_streams.is_empty()
}
pub async fn status(State(state):State<AppState>,AdminUser(_admin):AdminUser)->Json<Value>{
    let mut v=read_worker_status();
    if !v.is_object(){v=json!({"state":"unknown"})}
    v["enabled"]=json!(enabled());
    v["database_supported"]=json!(state.require_db().await.ok().is_some_and(|db|db.kind().as_str()=="sqlite"));
    v["running_version"]=json!(env!("CARGO_PKG_VERSION"));
    v["active_sessions"]=json!(state.hosts.iter().map(|h|h.viewers.len()).sum::<usize>()+state.rdp_streams.len());
    if enabled()&&root().join("requests/check").exists(){v["state"]=json!("checking")}
    if pending(){v["state"]=json!("applying")}
    Json(v)
}
pub async fn check(State(state):State<AppState>,AdminUser(_admin):AdminUser)->Result<Json<Value>,ApiError>{
    let _gate=state.update_gate.lock().await;
    if pending(){return Err(error(StatusCode::CONFLICT,"正在升级，请稍后重试"))}
    enqueue("check","check\n")?;
    Ok(Json(json!({"ok":true,"state":"checking"})))
}
#[derive(Deserialize)]pub struct StartUpdate{pub version:String}
pub async fn start(State(state):State<AppState>,AdminUser(admin):AdminUser,Json(req):Json<StartUpdate>)->Result<Json<Value>,ApiError>{
    let _gate=state.update_gate.lock().await;
    let target=version_tuple(&req.version).ok_or_else(||error(StatusCode::BAD_REQUEST,"版本格式无效"))?;
    let current=version_tuple(env!("CARGO_PKG_VERSION")).ok_or_else(||error(StatusCode::SERVICE_UNAVAILABLE,"当前版本格式不可升级"))?;
    if target<=current{return Err(error(StatusCode::BAD_REQUEST,"仅允许升级到更高的正式版本"))}
    if pending() || root().join("requests/check").exists() || busy_sessions(&state){return Err(error(StatusCode::CONFLICT,"存在远控会话或升级任务，请先结束会话"))}
    if !state.require_db().await.ok().is_some_and(|db|db.kind().as_str()=="sqlite"){
        return Err(error(StatusCode::CONFLICT,"当前自动程序升级仅支持标准 SQLite；外部数据库需先采用专用一致性备份与恢复方案"))
    }
    let status=read_worker_status();
    if status.get("state").and_then(Value::as_str)!=Some("available") || status.get("latest").and_then(Value::as_str)!=Some(req.version.as_str()) || status.get("signed").and_then(Value::as_bool)!=Some(true){
        return Err(error(StatusCode::CONFLICT,"请先确认官方发布包含签名的可用新版本"));
    }
    let db=state.require_db().await.map_err(|e|error(StatusCode::SERVICE_UNAVAILABLE,&e))?;
    db.append_event(admin.sub,"update_requested",&req.version,"").await.map_err(|e|error(StatusCode::SERVICE_UNAVAILABLE,&e))?;
    enqueue("apply",&format!("{}\n",req.version))?;
    Ok(Json(json!({"ok":true,"state":"queued"})))
}
#[cfg(test)]mod tests{use super::*;#[test]fn validates_only_numeric_stable_version(){
    assert_eq!(version_tuple("0.4.12"),Some((0,4,12)));for v in ["v0.4.1","0.4","0.4.1-rc","0.4.1/../../x","0.04.1","0.4.1;ls","1000000.0.0",""]{assert!(version_tuple(v).is_none())}
}}
