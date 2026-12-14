use axum::{
    async_trait,
    extract::State,
    http::{header, HeaderMap, StatusCode},
    Json,
};
use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};

use jsonwebtoken::{decode, decode_header, Algorithm, DecodingKey, Validation};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgPool;
use tokio::sync::RwLock;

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

/// Khóa của Google cho Firebase Auth, tải theo nhu cầu và giữ trong bộ nhớ một giờ.
/// Google xoay khóa vài ngày một lần; gặp `kid` lạ thì tải lại ngay (tối đa một lần mỗi phút).
pub struct GoogleSigningKeys {
    http: reqwest::Client,
    cache: RwLock<(Option<Instant>, HashMap<String, DecodingKey>)>,
}

const GOOGLE_JWKS: &str =
    "https://www.googleapis.com/service_accounts/v1/jwk/securetoken@system.gserviceaccount.com";

impl GoogleSigningKeys {
    pub fn new() -> Self {
        Self {
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(10))
                .build()
                .expect("dựng được HTTP client"),
            cache: RwLock::new((None, HashMap::new())),
        }
    }

    async fn refresh(&self) -> Result<(), ApiError> {
        let set: jsonwebtoken::jwk::JwkSet = self
            .http
            .get(GOOGLE_JWKS)
            .send()
            .await
            .and_then(|response| response.error_for_status())
            .map_err(|_| ApiError::Unavailable)?
            .json()
            .await
            .map_err(|_| ApiError::Unavailable)?;
        let keys = set
            .keys
            .iter()
            .filter_map(|jwk| {
                let kid = jwk.common.key_id.clone()?;
                DecodingKey::from_jwk(jwk).ok().map(|key| (kid, key))
            })
            .collect();
        *self.cache.write().await = (Some(Instant::now()), keys);
        Ok(())
    }
}

impl Default for GoogleSigningKeys {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl SigningKeys for GoogleSigningKeys {
    async fn key(&self, kid: &str) -> Result<DecodingKey, ApiError> {
        {
            let (fetched, keys) = &*self.cache.read().await;
            let fresh = fetched.is_some_and(|at| at.elapsed() < Duration::from_secs(3600));
            let recent = fetched.is_some_and(|at| at.elapsed() < Duration::from_secs(60));
            match keys.get(kid) {
                Some(key) if fresh => return Ok(key.clone()),
                None if recent => return Err(ApiError::Unauthorized),
                _ => {}
            }
        }
        self.refresh().await?;
        self.cache
            .read()
            .await
            .1
            .get(kid)
            .cloned()
            .ok_or(ApiError::Unauthorized)
    }
}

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
        self.provider()?.current_user(bearer(headers)?).await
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
