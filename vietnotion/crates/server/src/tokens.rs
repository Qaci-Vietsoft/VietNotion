//! Token API cá nhân (NOT-18.1): cho tích hợp ngoài (script, cổng MCP, web clipper) dùng VietNotion
//! mà không cần phiên đăng nhập của trình duyệt.
//!
//! * Token có dạng `vnt_…` và **chỉ hiện đúng một lần** lúc tạo; trong cơ sở dữ liệu chỉ có mã băm.
//! * Token hành động đúng bằng quyền của chủ nó: mọi kiểm quyền vẫn đi qua `effective_role`. Phạm vi
//!   (`read` / `write`) chỉ **thu hẹp** thêm: token `read` không ghi được gì.
//! * Token không quản lý được token (không tự cấp thêm, không tự nâng phạm vi): các tuyến `/api/tokens`
//!   chỉ nhận phiên đăng nhập thật.

use axum::{
    extract::{Path, Request, State},
    http::{header, HeaderMap, Method, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    routing::{delete, get},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::{ApiError, AppState};

pub const PREFIX: &str = "vnt_";
const MAX_ACTIVE: i64 = 20;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scope {
    Read,
    Write,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/tokens", get(list).post(create))
        .route("/api/tokens/:token", delete(revoke))
}

fn bearer(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .filter(|value| !value.is_empty())
}

pub fn is_api_token(headers: &HeaderMap) -> bool {
    bearer(headers).is_some_and(|token| token.starts_with(PREFIX))
}

/// Chủ và phạm vi của một token API còn hiệu lực.
pub async fn authenticate(state: &AppState, token: &str) -> Result<(i64, Scope), ApiError> {
    let pool = state.db.as_ref().ok_or(ApiError::Unavailable)?;
    let row: Option<(i64, String)> = sqlx::query_as(
        "UPDATE api_tokens
            SET last_used_at = CASE WHEN last_used_at IS NULL OR last_used_at < now() - interval '1 minute'
                                    THEN now() ELSE last_used_at END
          WHERE token_hash = encode(sha256(convert_to($1, 'UTF8')), 'hex') AND revoked_at IS NULL
        RETURNING user_id, scope",
    )
    .bind(token)
    .fetch_optional(pool)
    .await?;
    let (user, scope) = row.ok_or(ApiError::Unauthorized)?;
    Ok((user, if scope == "write" { Scope::Write } else { Scope::Read }))
}

/// Phạm vi của người gọi: phiên đăng nhập thường có đủ quyền; token API theo phạm vi của nó.
pub async fn scope_of(state: &AppState, headers: &HeaderMap) -> Result<Scope, ApiError> {
    match bearer(headers) {
        Some(token) if token.starts_with(PREFIX) => Ok(authenticate(state, token).await?.1),
        Some(_) => Ok(Scope::Write),
        None => Err(ApiError::Unauthorized),
    }
}

/// Lớp trung gian: token `read` bị chặn ở mọi yêu cầu có thể ghi, và token API không vào được
/// `/api/tokens`. Tuyến MCP (`/api/mcp`) là POST nhưng đọc được bằng token `read`; nó tự kiểm phạm
/// vi theo từng công cụ.
pub async fn layer(State(state): State<AppState>, request: Request, next: Next) -> Response {
    let headers = request.headers();
    if !is_api_token(headers) {
        return next.run(request).await;
    }
    let path = request.uri().path().to_string();
    if path.starts_with("/api/tokens") {
        return (StatusCode::FORBIDDEN, "Token API không quản lý được token; hãy đăng nhập bằng tài khoản.").into_response();
    }
    let writes = !matches!(*request.method(), Method::GET | Method::HEAD | Method::OPTIONS);
    if writes && path != "/api/mcp" {
        match scope_of(&state, headers).await {
            Ok(Scope::Read) => {
                return (StatusCode::FORBIDDEN, "Token này chỉ có quyền đọc.").into_response();
            }
            Ok(Scope::Write) => {}
            // Token sai: để tuyến trả 401 như thường.
            Err(_) => {}
        }
    }
    next.run(request).await
}

#[derive(Deserialize)]
struct NewToken {
    name: String,
    #[serde(default = "default_scope")]
    scope: String,
}

fn default_scope() -> String {
    "read".into()
}

async fn create(State(state): State<AppState>, headers: HeaderMap, Json(input): Json<NewToken>) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let name = input.name.trim();
    if name.is_empty() || name.chars().count() > 80 || !["read", "write"].contains(&input.scope.as_str()) {
        return Err(ApiError::InvalidInput);
    }
    let pool = state.db.as_ref().ok_or(ApiError::Unavailable)?;
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock($1)").bind(user).execute(&mut *tx).await?;
    let active: i64 = sqlx::query_scalar("SELECT count(*) FROM api_tokens WHERE user_id = $1 AND revoked_at IS NULL")
        .bind(user)
        .fetch_one(&mut *tx)
        .await?;
    if active >= MAX_ACTIVE {
        return Err(ApiError::Rejected(format!("Đã có {MAX_ACTIVE} token đang dùng; thu hồi bớt trước khi tạo thêm.")));
    }
    let token: String = sqlx::query_scalar(
        "SELECT 'vnt_' || replace(gen_random_uuid()::text || gen_random_uuid()::text, '-', '')",
    )
    .fetch_one(&mut *tx)
    .await?;
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO api_tokens (user_id, name, token_hash, prefix, scope)
         VALUES ($1, $2, encode(sha256(convert_to($3, 'UTF8')), 'hex'), $4, $5) RETURNING id",
    )
    .bind(user)
    .bind(name)
    .bind(&token)
    .bind(&token[..PREFIX.len() + 4])
    .bind(&input.scope)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    // Lần duy nhất token xuất hiện nguyên vẹn.
    Ok(Json(json!({"id": id, "name": name, "scope": input.scope, "token": token})))
}

async fn list(State(state): State<AppState>, headers: HeaderMap) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let pool = state.db.as_ref().ok_or(ApiError::Unavailable)?;
    let rows: Vec<(i64, String, String, String, String, Option<String>)> = sqlx::query_as(
        "SELECT id, name, prefix, scope,
                to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
                to_char(last_used_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
           FROM api_tokens WHERE user_id = $1 AND revoked_at IS NULL ORDER BY id DESC",
    )
    .bind(user)
    .fetch_all(pool)
    .await?;
    Ok(Json(json!({"tokens": rows.into_iter().map(|(id, name, prefix, scope, created, used)| json!({
        "id": id, "name": name, "prefix": prefix, "scope": scope, "created_at": created, "last_used_at": used,
    })).collect::<Vec<_>>()})))
}

async fn revoke(State(state): State<AppState>, headers: HeaderMap, Path(id): Path<i64>) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let pool = state.db.as_ref().ok_or(ApiError::Unavailable)?;
    let done = sqlx::query("UPDATE api_tokens SET revoked_at = now() WHERE id = $1 AND user_id = $2 AND revoked_at IS NULL")
        .bind(id)
        .bind(user)
        .execute(pool)
        .await?
        .rows_affected();
    if done == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(Json(json!({"revoked": id})))
}
