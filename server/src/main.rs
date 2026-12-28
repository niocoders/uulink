mod tickets;
#[path = "../../shared/stream_policy.rs"]
mod stream_policy;
#[path = "../../shared/realtime_queue.rs"]
mod realtime_queue;
mod auth;
mod config;
mod host_grant;
mod db;
mod db_migration;
mod routes;
mod state;

use crate::config::{config_path, load_or_default};
use crate::state::AppState;
use axum::{
    http::{header, StatusCode, Uri},
    response::{IntoResponse, Response},
    Router,
};
use rust_embed::RustEmbed;
use tower_http::cors::{Any, CorsLayer};
use tracing_subscriber::EnvFilter;

#[derive(RustEmbed)]
#[folder = "../web-ui/dist"]
struct EmbeddedWebAssets;

async fn static_handler(uri: Uri) -> Response {
    let req_path = uri.path().trim_start_matches('/');
    let path = if req_path.is_empty() {
        "index.html"
    } else {
        req_path
    };

    if let Some(content) = EmbeddedWebAssets::get(path) {
        let mime = mime_guess::from_path(path).first_or_octet_stream();
        return (
            [(header::CONTENT_TYPE, mime.as_ref().to_string())],
            content.data,
        )
            .into_response();
    }

    // SPA 路由回退至 index.html
    if let Some(index) = EmbeddedWebAssets::get("index.html") {
        return (
            [(header::CONTENT_TYPE, "text/html; charset=utf-8".to_string())],
            index.data,
        )
            .into_response();
    }

    (
        StatusCode::OK,
        "UULink Server is running. Build web-ui/dist to enable the embedded Web UI.",
    )
        .into_response()
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let cfg_path = config_path();
    let cfg = load_or_default(&cfg_path);
    let args:Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|s|s=="db-plan"||s=="db-migrate"){
        match db_migration::execute(&cfg_path,cfg,&args).await {
            Ok(report)=>println!("{}",serde_json::to_string(&report).expect("report is serializable")),
            Err(e)=>{eprintln!("数据库迁移未完成：{e}");std::process::exit(1);}
        }
        return
    }
    let _database_guard=match db_migration::lock_service(&cfg_path,false){Ok(l)=>l,Err(e)=>{eprintln!("{e}");std::process::exit(1)}};
    let bind_addr = cfg.bind_addr.clone();

    let db = if cfg.initialized {
        match db_migration::open_configured(&cfg).await {
            Ok(d) => {
                tracing::info!("已连接数据库引擎: {}", d.kind().as_str());
                Some(d)
            }
            Err(e) => {
                tracing::error!("数据库打开失败: {e}");
                std::process::exit(1)
            }
        }
    } else {
        tracing::info!("首次启动：尚未初始化，请在浏览器打开 http://{bind_addr} 完成安装向导");
        None
    };

    let state = AppState::new(cfg_path, cfg, db);

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let app: Router = routes::api_router()
        .fallback(static_handler)
        .layer(cors)
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(&bind_addr)
        .await
        .unwrap_or_else(|e| panic!("无法监听 {bind_addr}: {e}"));

    tracing::info!("====================================================");
    tracing::info!("  UULink 超轻量远程桌面服务端已启动");
    tracing::info!("  访问地址: http://{bind_addr}");
    tracing::info!("====================================================");

    axum::serve(listener,app.into_make_service_with_connect_info::<std::net::SocketAddr>()).await.expect("server error");
}
