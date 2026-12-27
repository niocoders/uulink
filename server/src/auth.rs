use crate::db::DeviceRecord;
use crate::state::AppState;
use axum::{
    async_trait,
    extract::FromRequestParts,
    http::{header, request::Parts, StatusCode},
    Json,
};
use chrono::{Duration, Utc};
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use argon2::{Argon2, password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString, rand_core::OsRng}};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    pub sub: i64,
    pub username: String,
    pub role: String,
    pub exp: usize,
    pub auth_epoch: i64,
}

pub fn hash_password(password: &str) -> String {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default().hash_password(password.as_bytes(), &salt)
        .expect("valid Argon2id parameters and salt").to_string()
}

pub fn verify_password(password: &str, stored: &str) -> bool {
    if let Ok(hash) = PasswordHash::new(stored) {
        return Argon2::default().verify_password(password.as_bytes(), &hash).is_ok();
    }
    // Legacy account hashes are verified only for migration at successful login.
    let Some((salt, expected)) = stored.split_once('$') else {
        return false;
    };
    pbkdf_sha256(password, salt) == expected
}

fn pbkdf_sha256(password: &str, salt: &str) -> String {
    let mut current = format!("{salt}:{password}").into_bytes();
    for _ in 0..4096 {
        let mut hasher = Sha256::new();
        hasher.update(&current);
        hasher.update(salt.as_bytes());
        current = hasher.finalize().to_vec();
    }
    hex::encode(current)
}

/// Owner-only remote session authorization for enrolled devices. Unknown or unbound devices fail closed.
/// Cross-account support requires a separate expiring, locally approved grant.
pub fn can_control_device(claims: &Claims, device: Option<&DeviceRecord>) -> bool {
    device.and_then(|d| d.owner_id).is_some_and(|owner| owner == claims.sub)
}

/// Global management is separate from remote-control grants.
pub fn can_manage_device(claims: &Claims, device: Option<&DeviceRecord>) -> bool {
    device.is_some_and(|d| claims.role == "admin" || d.owner_id == Some(claims.sub))
}

pub fn issue_token(
    user_id: i64,
    username: &str,
    role: &str,
    secret: &str,
    auth_epoch: i64,
) -> Result<String, String> {
    let exp = (Utc::now() + Duration::days(30)).timestamp() as usize;
    let claims = Claims {
        sub: user_id,
        username: username.to_string(),
        role: role.to_string(),
        exp,
        auth_epoch,
    };
    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|e| format!("签发 Token 失败: {e}"))
}

pub fn decode_token(token: &str, secret: &str) -> Result<Claims, String> {
    decode::<Claims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &Validation::default(),
    )
    .map(|data| data.claims)
    .map_err(|e| format!("Token 无效或已过期: {e}"))
}

#[derive(Debug, Clone)]
pub struct AuthUser(pub Claims);

pub async fn claims_current(state:&AppState,claims:&Claims)->bool {
    if claims.exp < Utc::now().timestamp() as usize{return false}
    match state.require_db().await {Ok(db)=>db.account_current(claims.sub,&claims.username,&claims.role,claims.auth_epoch).await.unwrap_or(false),Err(_)=>false}
}
pub async fn authenticate_token(state:&AppState,token:&str)->Result<Claims,String>{
    let secret=state.config.read().await.jwt_secret.clone();
    let claims=decode_token(token,&secret)?;
    if !claims_current(state,&claims).await{return Err("账号已停用或登录已失效，请重新登录".into())}
    Ok(claims)
}

#[derive(Debug, Clone)]
pub struct AdminUser(pub Claims);

#[async_trait]
impl FromRequestParts<AppState> for AuthUser {
    type Rejection = (StatusCode, Json<serde_json::Value>);

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let header_val = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        let token = header_val
            .strip_prefix("Bearer ")
            .or_else(|| header_val.strip_prefix("bearer "))
            .unwrap_or("")
            .trim();
        if token.is_empty() {
            return Err((
                StatusCode::UNAUTHORIZED,
                Json(json!({ "error": "未登录，请先登录账号" })),
            ));
        }
        let claims = authenticate_token(state,token).await.map_err(|msg| {
            (
                StatusCode::UNAUTHORIZED,
                Json(json!({ "error": msg })),
            )
        })?;
        Ok(AuthUser(claims))
    }
}

#[async_trait]
impl FromRequestParts<AppState> for AdminUser {
    type Rejection = (StatusCode, Json<serde_json::Value>);

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let AuthUser(claims) = AuthUser::from_request_parts(parts, state).await?;
        if claims.role != "admin" {
            return Err((
                StatusCode::FORBIDDEN,
                Json(json!({ "error": "需要管理员权限" })),
            ));
        }
        Ok(AdminUser(claims))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_hash_and_verify() {
        let h = hash_password("MyStrongPwd!123");
        assert!(verify_password("MyStrongPwd!123", &h));
        assert!(!verify_password("WrongPwd", &h));
        assert!(h.starts_with("$argon2id$"));
        let old = format!("legacy${}", pbkdf_sha256("old_password", "legacy"));
        assert!(verify_password("old_password", &old));
        assert!(!verify_password("wrong", &old));
    }

    #[test]
    fn device_access_requires_enrollment_and_matching_owner_or_admin() {
        let owner = Claims { sub: 1, username: "owner".into(), role: "user".into(), exp: usize::MAX, auth_epoch:0 };
        let other = Claims { sub: 2, username: "other".into(), role: "user".into(), exp: usize::MAX, auth_epoch:0 };
        let admin = Claims { sub: 3, username: "admin".into(), role: "admin".into(), exp: usize::MAX, auth_epoch:0 };
        let mut device = DeviceRecord { device_id: "test".into(), owner_id: Some(1), name: "test".into(),
            remark: String::new(), os: "test".into(), access_password: String::new(), monitors_json: "[]".into(),
            last_ip: String::new(), last_seen: String::new() };
        assert!(can_control_device(&owner, Some(&device)));
        assert!(!can_control_device(&admin, Some(&device)));
        assert!(can_manage_device(&admin, Some(&device)));
        assert!(!can_control_device(&other, Some(&device)));
        assert!(!can_control_device(&admin, None));
        device.owner_id = None;
        assert!(!can_control_device(&owner, Some(&device)));
        assert!(!can_control_device(&admin, Some(&device)));
    }

    #[test]
    fn jwt_roundtrip() {
        let tok = issue_token(1, "admin", "admin", "secret-key-test",0).unwrap();
        let claims = decode_token(&tok, "secret-key-test").unwrap();
        assert_eq!(claims.sub, 1);
        assert_eq!(claims.username, "admin");
        assert_eq!(claims.role, "admin");
    }
}
