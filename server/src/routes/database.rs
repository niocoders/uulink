use crate::{auth::AdminUser,db::available_profiles,db_migration::destination,state::AppState};
use axum::{extract::State,http::StatusCode,Json};
use serde::Deserialize;
use serde_json::{json,Value};
type ApiError=(StatusCode,Json<Value>);
fn error(code:StatusCode,msg:&str)->ApiError{(code,Json(json!({"error":msg})))}
#[derive(Deserialize)]pub struct Target{pub engine:String,pub profile:String}
#[derive(Deserialize)]pub struct Apply{pub engine:String,pub profile:String,pub confirm:bool,#[serde(default)]pub backup_confirmed:bool}

pub async fn status(State(state):State<AppState>,AdminUser(_):AdminUser)->Json<Value>{
    let engine=state.require_db().await.ok().map(|db|db.kind().as_str()).unwrap_or("unknown");
    let configured=state.config.read().await.db_profile.clone();
    let profiles=available_profiles().into_iter().map(|(name,engine)|json!({"name":name,"engine":engine})).collect::<Vec<_>>();
    let status=super::update::read_db_status();
    Json(json!({"engine":engine,"profile":configured,"profiles":profiles,"worker_enabled":super::update::enabled(),"maintenance_pending":super::update::pending(),"migration":status}))
}
pub async fn plan(State(state):State<AppState>,AdminUser(_):AdminUser,Json(req):Json<Target>)->Result<Json<Value>,ApiError>{
    let _gate=state.update_gate.lock().await;
    if super::update::pending(){return Err(error(StatusCode::CONFLICT,"当前有维护任务"))}
    let source=state.require_db().await.map_err(|e|error(StatusCode::SERVICE_UNAVAILABLE,&e))?;
    let (target,_)=destination(&state.config_path,&req.engine,&req.profile).await.map_err(|e|error(StatusCode::BAD_REQUEST,&e))?;
    let plan=source.migration_plan(&target).await.map_err(|e|error(StatusCode::CONFLICT,&e))?;
    Ok(Json(json!({"plan":plan,"note":"已验证目标连接和空架构；尚未复制源数据或切换配置。正式迁移会在停机后重新验证。"})))
}
pub async fn start(State(state):State<AppState>,AdminUser(admin):AdminUser,Json(req):Json<Apply>)->Result<Json<Value>,ApiError>{
    let _gate=state.update_gate.lock().await;
    if !req.confirm{return Err(error(StatusCode::BAD_REQUEST,"必须明确确认维护与备份"))}
    if !super::update::enabled(){return Err(error(StatusCode::SERVICE_UNAVAILABLE,"尚未安装可信维护执行器"))}
    if super::update::pending()||super::update::busy_sessions(&state){return Err(error(StatusCode::CONFLICT,"有活跃会话或维护任务，请先结束"))}
    let source=state.require_db().await.map_err(|e|error(StatusCode::SERVICE_UNAVAILABLE,&e))?;
    if source.kind().as_str()!="sqlite"&&!req.backup_confirmed{return Err(error(StatusCode::BAD_REQUEST,"外部源库必须先完成独立一致性备份"))}
    let (target,_)=destination(&state.config_path,&req.engine,&req.profile).await.map_err(|e|error(StatusCode::BAD_REQUEST,&e))?;
    source.migration_plan(&target).await.map_err(|e|error(StatusCode::CONFLICT,&e))?;
    let request=json!({"engine":req.engine,"profile":req.profile,"backup_confirmed":req.backup_confirmed}).to_string();
    source.append_event(admin.sub,"database_migration_requested",&req.engine,"").await.map_err(|e|error(StatusCode::SERVICE_UNAVAILABLE,&e))?;
    super::update::enqueue("db-migrate",&request)?;
    Ok(Json(json!({"ok":true,"state":"queued"})))
}
