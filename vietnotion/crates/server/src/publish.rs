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
//!
//! Truy cập có thể đặt **mật khẩu** và **ngày hết hạn** (T10):
//!
//! * Mật khẩu chỉ lưu dạng băm argon2id; trang công khai hỏi mật khẩu bằng một biểu mẫu thường (không script).
//! * Quá hạn thì trả 410 kèm thông báo hết hạn, kiểm trước mật khẩu.
//! * Chống thử mật khẩu liên tục: mỗi lần thử được tính **trước** khi băm so khớp (nên gửi dồn song song
//!   cũng không vượt hạn mức); sai [`MAX_ATTEMPTS`] lần thì khoá [`LOCK_MINUTES`] phút (429 + `Retry-After`).
//!   Khoá tính trên từng bản xuất bản, không theo IP, vì sau proxy không tin được địa chỉ máy khách.

use axum::{
    body::Bytes,
    extract::{Form, Path, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use pii_shield::{PiiKind, PiiShield};
use serde::{Deserialize, Deserializer};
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
            get(status).post(publish).patch(update_access).delete(unpublish),
        )
        .route("/api/public/:token", get(public_page).post(public_unlock))
}

/// Số lần nhập sai liên tiếp trước khi khoá, và thời gian khoá.
const MAX_ATTEMPTS: i32 = 5;
const LOCK_MINUTES: i32 = 15;
const MIN_PASSWORD: usize = 6;
const MAX_PASSWORD: usize = 128;

#[derive(Deserialize, Default)]
struct Input {
    /// Chủ trang xác nhận xuất bản dù kiểm tra PII báo có định danh.
    #[serde(default)]
    allow_pii: bool,
    #[serde(flatten)]
    access: AccessInput,
}

/// Một trường vắng mặt = giữ nguyên; `null` = bỏ; có giá trị = đặt.
fn present<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Option<String>>, D::Error> {
    Ok(Some(Option::deserialize(d)?))
}

#[derive(Deserialize, Default)]
struct AccessInput {
    #[serde(default, deserialize_with = "present")]
    password: Option<Option<String>>,
    /// Ngày hết hạn `YYYY-MM-DD` (hết ngày đó theo giờ Việt Nam).
    #[serde(default, deserialize_with = "present")]
    expires_on: Option<Option<String>>,
}

fn hash_password(password: &str) -> Result<String, ApiError> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|_| ApiError::InvalidInput)
}

fn password_matches(hash: &str, password: &str) -> bool {
    PasswordHash::new(hash)
        .map(|parsed| Argon2::default().verify_password(password.as_bytes(), &parsed).is_ok())
        .unwrap_or(false)
}

/// Kiểm `YYYY-MM-DD` là ngày có thật.
fn valid_date(text: &str) -> bool {
    let parts: Vec<&str> = text.split('-').collect();
    let [y, m, d] = parts.as_slice() else { return false };
    if y.len() != 4 || m.len() != 2 || d.len() != 2 || !text.bytes().all(|b| b.is_ascii_digit() || b == b'-') {
        return false;
    }
    let (y, m, d): (i32, u32, u32) = match (y.parse(), m.parse(), d.parse()) {
        (Ok(y), Ok(m), Ok(d)) => (y, m, d),
        _ => return false,
    };
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days).contains(&d)
}

/// Áp mật khẩu / ngày hết hạn đã gửi lên (trường vắng thì không đụng tới).
async fn apply_access(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    page: i64,
    input: AccessInput,
) -> Result<(), ApiError> {
    match input.password {
        None => {}
        Some(None) => {
            sqlx::query("UPDATE page_publications SET password_hash = NULL, failed_attempts = 0, locked_until = NULL WHERE page_id = $1")
                .bind(page)
                .execute(&mut **tx)
                .await?;
        }
        Some(Some(password)) => {
            let length = password.chars().count();
            if !(MIN_PASSWORD..=MAX_PASSWORD).contains(&length) {
                return Err(ApiError::Rejected(format!(
                    "Mật khẩu phải dài từ {MIN_PASSWORD} đến {MAX_PASSWORD} ký tự."
                )));
            }
            let hash = tokio::task::spawn_blocking(move || hash_password(&password))
                .await
                .map_err(|_| ApiError::InvalidInput)??;
            sqlx::query("UPDATE page_publications SET password_hash = $2, failed_attempts = 0, locked_until = NULL WHERE page_id = $1")
                .bind(page)
                .bind(hash)
                .execute(&mut **tx)
                .await?;
        }
    }
    match input.expires_on {
        None => {}
        Some(None) => {
            sqlx::query("UPDATE page_publications SET expires_at = NULL WHERE page_id = $1")
                .bind(page)
                .execute(&mut **tx)
                .await?;
        }
        Some(Some(day)) => {
            if !valid_date(&day) {
                return Err(ApiError::Rejected("Ngày hết hạn không hợp lệ (cần dạng năm-tháng-ngày).".into()));
            }
            // Hết hạn vào cuối ngày được chọn theo giờ Việt Nam; không cho chọn ngày đã qua.
            let ok: bool = sqlx::query_scalar(
                "SELECT $1::date >= (now() AT TIME ZONE 'Asia/Ho_Chi_Minh')::date",
            )
            .bind(&day)
            .fetch_one(&mut **tx)
            .await?;
            if !ok {
                return Err(ApiError::Rejected("Ngày hết hạn phải từ hôm nay trở đi.".into()));
            }
            sqlx::query(
                "UPDATE page_publications
                    SET expires_at = (($2::date + 1)::timestamp AT TIME ZONE 'Asia/Ho_Chi_Minh')
                  WHERE page_id = $1",
            )
            .bind(page)
            .bind(&day)
            .execute(&mut **tx)
            .await?;
        }
    }
    Ok(())
}

type StatusRow = (String, String, bool, bool, Option<String>, bool);

const STATUS_SQL: &str = "SELECT token, to_char(published_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
        pii_acknowledged, password_hash IS NOT NULL,
        to_char((expires_at - interval '1 second') AT TIME ZONE 'Asia/Ho_Chi_Minh', 'YYYY-MM-DD'),
        expires_at IS NOT NULL AND expires_at <= now()
   FROM page_publications WHERE page_id = $1";

fn status_json(row: Option<StatusRow>) -> Value {
    match row {
        Some((token, at, ack, has_password, expires_on, expired)) => json!({
            "published": true, "token": token, "url": format!("/api/public/{token}"),
            "published_at": at, "pii_acknowledged": ack,
            "has_password": has_password, "expires_on": expires_on, "expired": expired,
        }),
        None => json!({"published": false}),
    }
}

async fn update_access(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(page): Path<i64>,
    Json(input): Json<AccessInput>,
) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let pool = state.db.as_ref().ok_or(ApiError::Unavailable)?;
    let mut tx = pool.begin().await?;
    authorize(&mut tx, page, user, PageRole::Owner).await?;
    let exists: Option<i64> = sqlx::query_scalar("SELECT page_id FROM page_publications WHERE page_id = $1")
        .bind(page)
        .fetch_optional(&mut *tx)
        .await?;
    if exists.is_none() {
        return Err(ApiError::NotFound);
    }
    apply_access(&mut tx, page, input).await?;
    let row: Option<StatusRow> = sqlx::query_as(STATUS_SQL).bind(page).fetch_optional(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(status_json(row)))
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
    let row: Option<StatusRow> = sqlx::query_as(STATUS_SQL).bind(page).fetch_optional(&mut *tx).await?;
    Ok(Json(status_json(row)))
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
    let _: (String, String) = sqlx::query_as(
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
    apply_access(&mut tx, page, input.access).await?;
    let row: Option<StatusRow> = sqlx::query_as(STATUS_SQL).bind(page).fetch_optional(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(status_json(row)).into_response())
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

fn secure_headers(response: &mut Response, form_action: &'static str) {
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/html; charset=utf-8"));
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(if form_action == "self" {
            "default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'"
        } else {
            "default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"
        }),
    );
    headers.insert("x-content-type-options", HeaderValue::from_static("nosniff"));
    headers.insert("x-robots-tag", HeaderValue::from_static("noindex, nofollow"));
    headers.insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
}

fn shell(title: &str, body: &str) -> String {
    format!(
        "<!doctype html>\n<html lang=\"vi\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
         <meta name=\"robots\" content=\"noindex,nofollow\"><title>{}</title><style>{STYLE}\
         form{{margin:1.5rem 0}}input{{font:inherit;padding:.4rem .6rem;margin-right:.4rem}}\
         button{{font:inherit;padding:.4rem 1rem}}.err{{color:#b91c1c}}</style></head>\
         <body><main>{body}<footer>Trang này được xuất bản từ VietNotion.</footer></main></body></html>",
        escape(title)
    )
}

fn notice(status: StatusCode, title: &str, message: &str) -> Response {
    let mut response = (status, shell(title, &format!("<h1>{}</h1><p>{}</p>", escape(title), escape(message)))).into_response();
    secure_headers(&mut response, "none");
    response
}

fn password_form(title: &str, error: Option<&str>) -> Response {
    let error = error.map(|e| format!("<p class=\"err\" role=\"alert\">{}</p>", escape(e))).unwrap_or_default();
    let body = format!(
        "<h1>{}</h1><p>Trang này được bảo vệ bằng mật khẩu.</p>{error}\
         <form method=\"post\" action=\"\"><label>Mật khẩu <input type=\"password\" name=\"password\" \
         autocomplete=\"off\" required autofocus></label><button type=\"submit\">Mở trang</button></form>",
        escape(title)
    );
    let status = if error.is_empty() { StatusCode::OK } else { StatusCode::UNAUTHORIZED };
    let mut response = (status, shell(title, &body)).into_response();
    secure_headers(&mut response, "self");
    response
}

fn locked(title: &str, seconds: i64) -> Response {
    let minutes = (seconds + 59) / 60;
    let mut response = notice(
        StatusCode::TOO_MANY_REQUESTS,
        title,
        &format!("Nhập sai mật khẩu quá nhiều lần. Hãy thử lại sau khoảng {minutes} phút."),
    );
    if let Ok(value) = HeaderValue::from_str(&seconds.max(1).to_string()) {
        response.headers_mut().insert(header::RETRY_AFTER, value);
    }
    response
}

#[derive(Deserialize)]
struct Unlock {
    #[serde(default)]
    password: String,
}

/// Trang công khai: không cần đăng nhập, không chạy script nào.
async fn public_page(State(state): State<AppState>, Path(token): Path<String>) -> Result<Response, ApiError> {
    serve(&state, &token, None).await
}

async fn public_unlock(
    State(state): State<AppState>,
    Path(token): Path<String>,
    Form(form): Form<Unlock>,
) -> Result<Response, ApiError> {
    serve(&state, &token, Some(form.password)).await
}

type PublicRow = (String, String, Option<String>, bool, i64);

async fn serve(state: &AppState, token: &str, password: Option<String>) -> Result<Response, ApiError> {
    let pool = state.db.as_ref().ok_or(ApiError::Unavailable)?;
    let row: Option<PublicRow> = sqlx::query_as(
        "SELECT p.title, u.html, u.password_hash,
                u.expires_at IS NOT NULL AND u.expires_at <= now(),
                COALESCE(CEIL(EXTRACT(EPOCH FROM u.locked_until - now()))::bigint, 0)
           FROM page_publications u JOIN pages p ON p.id = u.page_id
          WHERE u.token = $1 AND p.deleted_at IS NULL",
    )
    .bind(token)
    .fetch_optional(pool)
    .await?;
    let (title, html, hash, expired, locked_for) = row.ok_or(ApiError::NotFound)?;
    if expired {
        return Ok(notice(StatusCode::GONE, "Liên kết đã hết hạn", "Chủ trang đã đặt ngày hết hạn cho liên kết này và ngày đó đã qua."));
    }
    if let Some(hash) = hash {
        let Some(password) = password else { return Ok(password_form(&title, None)) };
        if locked_for > 0 {
            return Ok(locked(&title, locked_for));
        }
        // Tính lượt thử TRƯỚC khi băm so khớp để gửi dồn song song không vượt hạn mức. Sau khi hết
        // khoá (`locked_until` còn giá trị nhưng đã qua) bộ đếm bắt đầu lại từ 1.
        let reserved: Option<(i32,)> = sqlx::query_as(
            "UPDATE page_publications SET
                 failed_attempts = CASE WHEN locked_until IS NOT NULL THEN 1 ELSE failed_attempts + 1 END,
                 locked_until = CASE WHEN (CASE WHEN locked_until IS NOT NULL THEN 1 ELSE failed_attempts + 1 END) >= $2
                                     THEN now() + make_interval(mins => $3) END
           WHERE token = $1 AND (locked_until IS NULL OR locked_until <= now())
       RETURNING failed_attempts",
        )
        .bind(token)
        .bind(MAX_ATTEMPTS)
        .bind(LOCK_MINUTES)
        .fetch_optional(pool)
        .await?;
        if reserved.is_none() {
            return Ok(locked(&title, i64::from(LOCK_MINUTES) * 60));
        }
        let candidate = password.chars().take(MAX_PASSWORD + 1).collect::<String>();
        let ok = candidate.chars().count() <= MAX_PASSWORD
            && tokio::task::spawn_blocking(move || password_matches(&hash, &candidate))
                .await
                .unwrap_or(false);
        if !ok {
            return Ok(password_form(&title, Some("Mật khẩu không đúng.")));
        }
        sqlx::query("UPDATE page_publications SET failed_attempts = 0, locked_until = NULL WHERE token = $1")
            .bind(token)
            .execute(pool)
            .await?;
    }
    let mut response = shell(&title, &html).into_response();
    secure_headers(&mut response, "none");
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
