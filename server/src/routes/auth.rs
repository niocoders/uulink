use crate::auth::{hash_password, issue_token, verify_password, AuthUser};
use crate::state::AppState;
use axum::{extract::State, http::StatusCode, Json};
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
pub struct AuthPayload {
    pub username: String,
    pub password: String,
}

pub async fn login(
    State(state): State<AppState>,
    Json(req): Json<AuthPayload>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let db = state.require_db().await.map_err(|e| {
        (StatusCode::SERVICE_UNAVAILABLE, Json(json!({ "error": e })))
    })?;
    let user = db
        .find_user_by_username(req.username.trim()).await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e }))))?
        .ok_or_else(|| {
            (
                StatusCode::UNAUTHORIZED,
                Json(json!({ "error": "用户名或密码错误" })),
            )
        })?;

    if user.auth_epoch<0 || !verify_password(&req.password, &user.password_hash) {
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "用户名或密码错误" })),
        ));
    }

    if !user.password_hash.starts_with("$argon2id$") {
        let upgraded = hash_password(&req.password);
        db.update_user_password_hash(user.id, &user.password_hash, &upgraded).await
            .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"error":"账户安全升级失败，请稍后重试"}))))?;
    }
    let secret = state.config.read().await.jwt_secret.clone();
    let token = issue_token(user.id, &user.username, &user.role, &secret,user.auth_epoch).map_err(|e| {
        (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e })))
    })?;

    Ok(Json(json!({
        "token": token,
        "user": {
            "id": user.id,
            "username": user.username,
            "role": user.role
        }
    })))
}

pub async fn register(
    State(state): State<AppState>,
    Json(req): Json<AuthPayload>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let cfg = state.config.read().await.clone();
    if !cfg.allow_register {
        return Err((
            StatusCode::FORBIDDEN,
            Json(json!({ "error": "管理员已关闭自助注册" })),
        ));
    }
    let username = req.username.trim();
    if username.len() < 3 || req.password.len() < 6 {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "用户名至少 3 位，密码至少 6 位" })),
        ));
    }
    let db = state.require_db().await.map_err(|e| {
        (StatusCode::SERVICE_UNAVAILABLE, Json(json!({ "error": e })))
    })?;
    let pwd_hash = hash_password(&req.password);
    let user = db.create_user(username, &pwd_hash, "user").await.map_err(|e| {
        (StatusCode::BAD_REQUEST, Json(json!({ "error": e })))
    })?;
    let token = issue_token(user.id, &user.username, &user.role, &cfg.jwt_secret,user.auth_epoch).map_err(|e| {
        (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e })))
    })?;

    Ok(Json(json!({
        "token": token,
        "user": user
    })))
}

pub async fn me(AuthUser(claims): AuthUser) -> Json<serde_json::Value> {
    Json(json!({
        "id": claims.sub,
        "username": claims.username,
        "role": claims.role
    }))
}
