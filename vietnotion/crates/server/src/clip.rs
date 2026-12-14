//! Web clipper (NOT-16.1): lưu trang web đang xem vào VietNotion.
//!
//! Phía trình duyệt (tiện ích hoặc bookmarklet; xem `tools/clipper/`) tự trích tiêu đề, địa chỉ và
//! nội dung rồi gửi tới đây — máy chủ **không** đi tải trang web, nên không có đường SSRF. Xác thực
//! bằng token API quyền ghi. Tuyến này mở CORS vì bookmarklet chạy trên trang của người khác; điều
//! đó an toàn vì xác thực bằng tiêu đề `Authorization` (không phải cookie), nên một trang lạ không
//! có gì để lợi dụng nếu không tự có token.

use axum::{
    extract::State,
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::post,
    Json, Router,
};
use serde::Deserialize;
use serde_json::json;

use crate::{
    audit,
    integrations::{self, MAX_TITLE_CHARS},
    tokens::{scope_of, Scope},
    ApiError, AppState,
};

pub fn router() -> Router<AppState> {
    Router::new().route("/api/clip", post(clip).options(preflight))
}

/// Lớp ngoài cùng của `app()`: thêm CORS cho **mọi** phản hồi của `/api/clip`, kể cả lỗi do các lớp
/// khác (đăng nhập, phạm vi token) trả về — bookmarklet cần đọc được lý do từ chối. Tuyến khác không đổi.
pub async fn cors_layer(request: axum::extract::Request, next: axum::middleware::Next) -> Response {
    let clip = request.uri().path() == "/api/clip";
    let response = next.run(request).await;
    if clip { cors(response) } else { response }
}

fn cors(mut response: Response) -> Response {
    let headers = response.headers_mut();
    headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, HeaderValue::from_static("*"));
    headers.insert(header::ACCESS_CONTROL_ALLOW_HEADERS, HeaderValue::from_static("authorization, content-type"));
    headers.insert(header::ACCESS_CONTROL_ALLOW_METHODS, HeaderValue::from_static("POST, OPTIONS"));
    headers.insert(header::ACCESS_CONTROL_MAX_AGE, HeaderValue::from_static("600"));
    response
}

async fn preflight() -> Response {
    StatusCode::NO_CONTENT.into_response()
}

#[derive(Deserialize)]
struct Clip {
    workspace_id: i64,
    #[serde(default)]
    parent_page_id: Option<i64>,
    #[serde(default)]
    title: String,
    url: String,
    /// Nội dung đã trích, dạng Markdown hoặc chữ thường.
    #[serde(default)]
    markdown: String,
}

/// Chỉ http(s): địa chỉ này được ghi vào trang làm nguồn, và `javascript:` / `data:` có thể thành
/// liên kết độc khi người khác bấm.
fn clean_url(raw: &str) -> Result<String, ApiError> {
    let url = url::Url::parse(raw.trim()).map_err(|_| ApiError::InvalidInput)?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() || raw.len() > 2048 {
        return Err(ApiError::InvalidInput);
    }
    Ok(url.to_string())
}

async fn clip(State(state): State<AppState>, headers: HeaderMap, Json(input): Json<Clip>) -> Result<Response, ApiError> {
    let user = state.user(&headers).await?;
    if scope_of(&state, &headers).await? == Scope::Read {
        return Err(ApiError::Forbidden);
    }
    let url = clean_url(&input.url)?;
    let title = {
        let given = input.title.trim();
        let title = if given.is_empty() { url.as_str() } else { given };
        title.chars().take(MAX_TITLE_CHARS).collect::<String>()
    };
    let pool = state.db.as_ref().ok_or(ApiError::Unavailable)?;
    let mut tx = pool.begin().await?;
    let source = format!("Nguồn: {url}");
    let page = integrations::create_page(&mut tx, input.workspace_id, input.parent_page_id, user, &title, &input.markdown, &[source]).await?;
    tx.commit().await?;
    let _ = audit::emit(&state, input.workspace_id, Some(page), Some(&title), user, "create", &json!({"via": "clipper", "url": url}), false).await;
    Ok(Json(json!({"page_id": page, "title": title})).into_response())
}
