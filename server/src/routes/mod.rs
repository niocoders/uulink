pub mod admin;
pub mod auth;
pub mod devices;
pub mod rdp;
pub mod relay;
pub mod setup;
pub mod update;
pub mod database;
pub mod host_grants;

use crate::state::AppState;
use axum::{
    routing::{delete, get, patch, post, put},
    Json, Router,
};
use serde_json::json;

pub fn api_router() -> Router<AppState> {
    Router::new()
        .route("/api/health", get(health))
        // 初始化引导向导
        .route("/api/setup/status", get(setup::status))
        .route("/api/setup/test-db", post(setup::test_db))
        .route("/api/setup/complete", post(setup::complete))
        // 账号认证
        .route("/api/auth/login", post(auth::login))
        .route("/api/auth/register", post(auth::register))
        .route("/api/auth/me", get(auth::me))
        // 设备管理
        .route("/api/devices", get(devices::list))
        .route("/api/devices/register", post(devices::register))
        .route("/api/devices/verify", post(devices::verify))
        .route("/api/devices/:device_id/control-ticket",post(relay::issue_control_ticket))
        .route("/api/devices/:device_id/host-grant",post(host_grants::issue).delete(host_grants::revoke))
        .route("/api/devices/:device_id/host-grant/revoke-self",post(host_grants::revoke_self))
        .route("/api/devices/:device_id", patch(devices::update))
        .route("/api/devices/:device_id", delete(devices::remove))
        // Windows MSTSC (RDP 3389) 穿透隧道与 .rdp 文件下载
        .route("/api/devices/:device_id/rdp-tunnel", post(rdp::create_rdp_tunnel))
        .route("/api/devices/:device_id/rdp-file", get(rdp::download_rdp_file))
        .route("/ws/rdp/:conn_id", get(rdp::ws_rdp_bridge))
        // 管理员控制台
        .route("/api/admin/overview", get(admin::overview))
        .route("/api/admin/config", get(admin::get_config))
        .route("/api/admin/config", put(admin::update_config))
        .route("/api/admin/users", get(admin::list_users).post(admin::create_user))
        .route("/api/admin/users/:id/policy", post(admin::account_policy))
        .route("/api/admin/update/status", get(update::status))
        .route("/api/admin/update/check", post(update::check))
        .route("/api/admin/update/start", post(update::start))
        .route("/api/admin/database/status", get(database::status))
        .route("/api/admin/database/plan", post(database::plan))
        .route("/api/admin/database/start", post(database::start))
        .route("/api/admin/devices", get(admin::list_all_devices))
        .route("/api/admin/audit",get(admin::audit))
        // 高速信令与二进制帧中继 WebSocket
        .route("/ws/host/:device_id", get(relay::ws_host))
        .route("/ws/control/:device_id", get(relay::ws_control))
}

async fn health() -> Json<serde_json::Value> {
    Json(json!({
        "status": "ok",
        "service": "uulink-server",
        "version": env!("CARGO_PKG_VERSION")
    }))
}
