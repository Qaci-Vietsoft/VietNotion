use axum::{
    async_trait,
    extract::State,
    http::{header, HeaderMap, StatusCode},
    Json,
};
use std::sync::Arc;

use jsonwebtoken::{decode, decode_header, Algorithm, DecodingKey, Validation};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgPool;

use crate::{ApiError, AppState};

#[async_trait]
pub trait AuthProvider: Send + Sync {
    async fn login(&self, subject: &str) -> Result<String, ApiError>;
    async fn current_user(&self, token: &str) -> Result<i64, ApiError>;
    async fn logout(&self, token: &str) -> Result<(), ApiError>;
}

pub struct DevAuthProvider {
    pool: PgPool,
}

impl DevAuthProvider {
    /// Chỉ bật đăng nhập theo tên khi cấu hình phát triển yêu cầu rõ ràng.
    pub fn from_config(pool: PgPool, enable_dev_auth: bool) -> Option<Self> {
        enable_dev_auth.then_some(Self { pool })
    }
}

#[async_trait]
impl AuthProvider for DevAuthProvider {
    async fn login(&self, subject: &str) -> Result<String, ApiError> {
        let name = subject.trim();
        if name.is_empty() || name.len() > 256 {
            return Err(ApiError::InvalidInput);
        }
        start_session(&self.pool, &format!("dev:{name}")).await
    }

    async fn current_user(&self, token: &str) -> Result<i64, ApiError> {
        session_user(&self.pool, token).await
    }

    async fn logout(&self, token: &str) -> Result<(), ApiError> {
        end_session(&self.pool, token).await
    }
}

/// Tạo tài khoản nếu chưa có rồi mở một phiên mới, trả mã phiên.
async fn start_session(pool: &PgPool, subject: &str) -> Result<String, ApiError> {
    Ok(sqlx::query_scalar(
        "WITH account AS (
             INSERT INTO users(subject) VALUES ($1)
             ON CONFLICT (subject) DO UPDATE SET subject = EXCLUDED.subject RETURNING id
         )
         INSERT INTO sessions(user_id) SELECT id FROM account RETURNING token::text",
    )
    .bind(subject)
    .fetch_one(pool)
    .await?)
}

async fn session_user(pool: &PgPool, token: &str) -> Result<i64, ApiError> {
    sqlx::query_scalar("SELECT user_id FROM sessions WHERE token::text = $1 AND expires_at > now()")
        .bind(token)
        .fetch_optional(pool)
        .await?
        .ok_or(ApiError::Unauthorized)
}

async fn end_session(pool: &PgPool, token: &str) -> Result<(), ApiError> {
    sqlx::query("DELETE FROM sessions WHERE token::text = $1")
        .bind(token)
        .execute(pool)
        .await?;
    Ok(())
}

/// Nguồn khóa công khai dùng để kiểm chữ ký ID token của Firebase, tra theo `kid`.
#[async_trait]
pub trait SigningKeys: Send + Sync {
    async fn key(&self, kid: &str) -> Result<DecodingKey, ApiError>;
}

pub use crate::google_keys::GoogleSigningKeys;

/// Đăng nhập bằng Firebase Auth (Google hoặc email + mật khẩu). Trình duyệt gửi ID token,
/// máy chủ kiểm chữ ký, `aud`, `iss`, hạn dùng và email đã xác minh, rồi mở phiên của chính
/// máy chủ như đăng nhập phát triển. Định danh người dùng là email viết thường, nên thêm thành
/// viên bằng email và tên hiện ra là email.
pub struct FirebaseAuthProvider {
    pool: PgPool,
    project_id: String,
    keys: Arc<dyn SigningKeys>,
}

#[derive(Deserialize)]
struct FirebaseClaims {
    sub: String,
    #[serde(default)]
    email: Option<String>,
    #[serde(default)]
    email_verified: bool,
}

impl FirebaseAuthProvider {
    pub fn new(pool: PgPool, project_id: impl Into<String>, keys: Arc<dyn SigningKeys>) -> Self {
        Self {
            pool,
            project_id: project_id.into(),
            keys,
        }
    }

    /// Trả định danh (email viết thường) nếu ID token hợp lệ.
    pub async fn verify(&self, id_token: &str) -> Result<String, ApiError> {
        let header = decode_header(id_token).map_err(|_| ApiError::Unauthorized)?;
        if header.alg != Algorithm::RS256 {
            return Err(ApiError::Unauthorized);
        }
        let kid = header.kid.ok_or(ApiError::Unauthorized)?;
        let key = self.keys.key(&kid).await?;
        let mut validation = Validation::new(Algorithm::RS256);
        validation.set_audience(&[&self.project_id]);
        validation.set_issuer(&[format!("https://securetoken.google.com/{}", self.project_id)]);
        validation.set_required_spec_claims(&["exp", "iat", "aud", "iss", "sub"]);
        let claims = decode::<FirebaseClaims>(id_token, &key, &validation)
            .map_err(|_| ApiError::Unauthorized)?
            .claims;
        if claims.sub.is_empty() || claims.sub.len() > 128 || !claims.email_verified {
            return Err(ApiError::Unauthorized);
        }
        let email = claims
            .email
            .map(|email| email.trim().to_lowercase())
            .filter(|email| email.contains('@') && email.len() <= 256)
            .ok_or(ApiError::Unauthorized)?;
        Ok(email)
    }
}

#[async_trait]
impl AuthProvider for FirebaseAuthProvider {
    async fn login(&self, id_token: &str) -> Result<String, ApiError> {
        let subject = self.verify(id_token.trim()).await?;
        start_session(&self.pool, &subject).await
    }

    async fn current_user(&self, token: &str) -> Result<i64, ApiError> {
        session_user(&self.pool, token).await
    }

    async fn logout(&self, token: &str) -> Result<(), ApiError> {
        end_session(&self.pool, token).await
    }
}

fn bearer(headers: &HeaderMap) -> Result<&str, ApiError> {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .filter(|value| !value.is_empty())
        .ok_or(ApiError::Unauthorized)
}

impl AppState {
    fn provider(&self) -> Result<&dyn AuthProvider, ApiError> {
        self.auth.as_deref().ok_or(ApiError::Unavailable)
    }

    pub(crate) async fn user(&self, headers: &HeaderMap) -> Result<i64, ApiError> {
        // Chưa cấu hình xác thực thì 503 trước mọi thứ khác (giữ thứ tự cũ: nhà cung cấp rồi mới tới token).
        let provider = self.provider()?;
        let token = bearer(headers)?;
        // Token API cá nhân (`vnt_…`) đi đường riêng; mọi thứ khác là phiên đăng nhập.
        if token.starts_with(crate::tokens::PREFIX) {
            return Ok(crate::tokens::authenticate(self, token).await?.0);
        }
        provider.current_user(token).await
    }
}

/// Đăng nhập phát triển gửi `{"subject"}`; đăng nhập Firebase gửi `{"id_token"}`.
#[derive(Deserialize)]
pub(crate) struct Credentials {
    #[serde(alias = "id_token")]
    subject: String,
}

pub(crate) async fn login(
    State(state): State<AppState>,
    Json(input): Json<Credentials>,
) -> Result<Json<Value>, ApiError> {
    Ok(Json(
        json!({"token": state.provider()?.login(&input.subject).await?}),
    ))
}

pub(crate) async fn current(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    Ok(Json(json!({"id": state.user(&headers).await?})))
}

pub(crate) async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<StatusCode, ApiError> {
    state.provider()?.logout(bearer(&headers)?).await?;
    Ok(StatusCode::NO_CONTENT)
}
