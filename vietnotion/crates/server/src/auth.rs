use axum::{
    async_trait,
    extract::State,
    http::{header, HeaderMap, StatusCode},
    Json,
};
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
        Ok(sqlx::query_scalar(
            "WITH account AS (
                 INSERT INTO users(subject) VALUES ($1)
                 ON CONFLICT (subject) DO UPDATE SET subject = EXCLUDED.subject RETURNING id
             )
             INSERT INTO sessions(user_id) SELECT id FROM account RETURNING token::text",
        )
        .bind(format!("dev:{name}"))
        .fetch_one(&self.pool)
        .await?)
    }

    async fn current_user(&self, token: &str) -> Result<i64, ApiError> {
        sqlx::query_scalar(
            "SELECT user_id FROM sessions WHERE token::text = $1 AND expires_at > now()",
        )
        .bind(token)
        .fetch_optional(&self.pool)
        .await?
        .ok_or(ApiError::Unauthorized)
    }

    async fn logout(&self, token: &str) -> Result<(), ApiError> {
        sqlx::query("DELETE FROM sessions WHERE token::text = $1")
            .bind(token)
            .execute(&self.pool)
            .await?;
        Ok(())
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

#[derive(Deserialize)]
pub(crate) struct Credentials {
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
