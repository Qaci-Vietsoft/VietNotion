//! Xuất bản một trang ra web công khai, kiểm tra PII trước (NOT-11.3).
//!
//! Ba điều giữ nguyên:
//!
//! * **Chỉ chủ trang** (`owner`) xuất bản hay gỡ.
//! * **Kiểm tra PII trước**: nội dung bị quét bằng đúng lớp che định danh của sản phẩm. Có định danh
//!   thì xuất bản bị từ chối kèm danh sách (đã che bớt) cho tới khi chủ trang xác nhận rõ.
//! * **Bản chụp**: phục vụ đúng bản HTML đã kiểm tra, không dựng lại theo trang đang sửa.
//!
//! Địa chỉ công khai là `/api/public/:token` (nằm dưới `/api/` để đi qua proxy của giao diện).
//! Trang phục vụ không chạy script nào (`default-src 'none'`) và dặn máy tìm kiếm đừng lập chỉ mục.

use axum::{
    body::Bytes,
    extract::{Path, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use pii_shield::{PiiKind, PiiShield};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::{
    permissions::{authorize, PageRole},
    search_data::export::snapshot,
    ApiError, AppState,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/pages/:page/publication",
            get(status).post(publish).delete(unpublish),
        )
        .route("/api/public/:token", get(public_page))
}

#[derive(Deserialize, Default)]
struct Input {
    /// Chủ trang xác nhận xuất bản dù kiểm tra PII báo có định danh.
    #[serde(default)]
    allow_pii: bool,
}

fn label(kind: PiiKind) -> &'static str {
    match kind {
        PiiKind::Cccd => "Số căn cước công dân",
        PiiKind::MaSoThue => "Mã số thuế",
        PiiKind::Bhxh => "Số bảo hiểm xã hội",
        PiiKind::SoDienThoai => "Số điện thoại",
        PiiKind::BienSoXe => "Biển số xe",
        PiiKind::Email => "Địa chỉ email",
        PiiKind::TenNguoi => "Tên người",
    }
}

/// Giữ hai ký tự đầu và hai ký tự cuối, che phần giữa: đủ để chủ trang nhận ra chỗ nào mà không
/// phơi lại cả định danh trong phản hồi.
pub(crate) fn mask_sample(value: &str) -> String {
    let chars: Vec<char> = value.chars().collect();
    if chars.len() <= 6 {
        return "*".repeat(chars.len());
    }
    let head: String = chars[..2].iter().collect();
    let tail: String = chars[chars.len() - 2..].iter().collect();
    format!("{head}{}{tail}", "*".repeat(chars.len() - 4))
}

/// Quét `text`; mỗi loại định danh một dòng: số lần thấy và tối đa hai mẫu đã che.
pub(crate) fn scan(text: &str) -> Result<Vec<Value>, ApiError> {
    let matches = PiiShield::new()
        .detect_all(text)
        .map_err(|error| ApiError::Rejected(format!("Không kiểm tra được PII nên chưa xuất bản: {error}")))?;
    let mut out: Vec<Value> = Vec::new();
    for kind in PiiKind::ALL {
        let found: Vec<_> = matches.iter().filter(|m| m.kind == kind).collect();
        if found.is_empty() {
            continue;
        }
        out.push(json!({
            "kind": label(kind),
            "count": found.len(),
            "examples": found.iter().take(2).map(|m| mask_sample(&m.value)).collect::<Vec<_>>(),
        }));
    }
    Ok(out)
}

async fn status(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(page): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let pool = state.db.as_ref().ok_or(ApiError::Unavailable)?;
    let mut tx = pool.begin().await?;
    authorize(&mut tx, page, user, PageRole::Owner).await?;
    let row: Option<(String, String, bool)> = sqlx::query_as(
        "SELECT token, to_char(published_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'), pii_acknowledged
           FROM page_publications WHERE page_id = $1",
    )
    .bind(page)
    .fetch_optional(&mut *tx)
    .await?;
    Ok(Json(match row {
        Some((token, at, ack)) => json!({
            "published": true, "token": token, "url": format!("/api/public/{token}"),
            "published_at": at, "pii_acknowledged": ack,
        }),
        None => json!({"published": false}),
    }))
}

async fn publish(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(page): Path<i64>,
    body: Bytes,
) -> Result<Response, ApiError> {
    let input: Input = if body.is_empty() {
        Input::default()
    } else {
        serde_json::from_slice(&body).map_err(|_| ApiError::InvalidInput)?
    };
    let user = state.user(&headers).await?;
    let pool = state.db.as_ref().ok_or(ApiError::Unavailable)?;
    let mut tx = pool.begin().await?;
    authorize(&mut tx, page, user, PageRole::Owner).await?;
    let live: Option<bool> = sqlx::query_scalar("SELECT deleted_at IS NULL FROM pages WHERE id = $1")
        .bind(page)
        .fetch_optional(&mut *tx)
        .await?;
    if live != Some(true) {
        return Err(ApiError::NotFound);
    }
    let shot = snapshot(&mut tx, page, user).await?;
    let findings = scan(&shot.text)?;
    if !findings.is_empty() && !input.allow_pii {
        return Ok((
            StatusCode::CONFLICT,
            Json(json!({"error": "pii_found", "findings": findings})),
        )
            .into_response());
    }
    let (token, at): (String, String) = sqlx::query_as(
        "INSERT INTO page_publications (page_id, title, html, published_by, pii_acknowledged, pii_summary)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (page_id) DO UPDATE SET title = EXCLUDED.title, html = EXCLUDED.html,
             published_by = EXCLUDED.published_by, published_at = now(),
             pii_acknowledged = EXCLUDED.pii_acknowledged, pii_summary = EXCLUDED.pii_summary
         RETURNING token, to_char(published_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')",
    )
    .bind(page)
    .bind(&shot.title)
    .bind(&shot.body_html)
    .bind(user)
    .bind(!findings.is_empty())
    .bind(json!(findings))
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({
        "published": true, "token": token, "url": format!("/api/public/{token}"),
        "published_at": at, "pii_acknowledged": !findings.is_empty(),
    }))
    .into_response())
}

async fn unpublish(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(page): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let pool = state.db.as_ref().ok_or(ApiError::Unavailable)?;
    let mut tx = pool.begin().await?;
    authorize(&mut tx, page, user, PageRole::Owner).await?;
    sqlx::query("DELETE FROM page_publications WHERE page_id = $1")
        .bind(page)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(json!({"published": false})))
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

const STYLE: &str = "body{margin:0;background:#fff;color:#1f2937;font:18px/1.75 system-ui,-apple-system,'Segoe UI',sans-serif}\
main{max-width:44rem;margin:0 auto;padding:2rem 1.25rem 4rem}\
h1,h2,h3{line-height:1.3}table{border-collapse:collapse}td,th{border:1px solid #d1d5db;padding:.3rem .6rem}\
pre,code{background:#f3f4f6;border-radius:4px}pre{padding:.8rem;overflow:auto}\
blockquote{margin-left:0;padding-left:1rem;border-left:3px solid #d1d5db;color:#4b5563}\
footer{margin-top:3rem;color:#6b7280;font-size:.85rem}";

/// Trang công khai: không cần đăng nhập, không chạy script nào.
async fn public_page(State(state): State<AppState>, Path(token): Path<String>) -> Result<Response, ApiError> {
    let pool = state.db.as_ref().ok_or(ApiError::Unavailable)?;
    let row: Option<(String, String)> = sqlx::query_as(
        "SELECT p.title, u.html FROM page_publications u JOIN pages p ON p.id = u.page_id
          WHERE u.token = $1 AND p.deleted_at IS NULL",
    )
    .bind(&token)
    .fetch_optional(pool)
    .await?;
    let (title, html) = row.ok_or(ApiError::NotFound)?;
    let document = format!(
        "<!doctype html>\n<html lang=\"vi\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
         <meta name=\"robots\" content=\"noindex,nofollow\"><title>{}</title><style>{STYLE}</style></head>\
         <body><main>{html}<footer>Trang này được xuất bản từ VietNotion.</footer></main></body></html>",
        escape(&title)
    );
    let mut response = document.into_response();
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/html; charset=utf-8"));
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"),
    );
    headers.insert("x-content-type-options", HeaderValue::from_static("nosniff"));
    headers.insert("x-robots-tag", HeaderValue::from_static("noindex, nofollow"));
    headers.insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_hide_the_middle_of_an_identifier() {
        assert_eq!(mask_sample("0912345678"), "09******78");
        assert_eq!(mask_sample("abc"), "***");
        assert!(!mask_sample("012345678901").contains("2345678"));
    }

    #[test]
    fn a_clean_page_has_no_findings_and_a_page_with_a_phone_number_does() {
        assert!(scan("Họp nhóm vào thứ Hai, chuẩn bị báo cáo quý.").unwrap().is_empty());
        let found = scan("Liên hệ: 0912345678 hoặc an.nguyen@example.com").unwrap();
        let kinds: Vec<&str> = found.iter().map(|f| f["kind"].as_str().unwrap()).collect();
        assert!(kinds.contains(&"Số điện thoại"), "{found:?}");
        assert!(kinds.contains(&"Địa chỉ email"), "{found:?}");
        // Phản hồi không chứa số điện thoại nguyên vẹn.
        assert!(!found.iter().any(|f| f.to_string().contains("0912345678")));
    }
}
