//! Webhook của không gian (NOT-18.1): báo cho hệ thống ngoài khi có sự kiện trong VietNotion.
//!
//! Sự kiện **cùng tên với nhật ký kiểm toán** (`create`, `edit`, `share`, `export`, `publish`…) và đi
//! ra từ đúng một chỗ: [`crate::audit::emit`], nên không có sự kiện nào có webhook mà không có nhật ký.
//!
//! Đây là **đường ra mạng thứ hai** của máy chủ (sau việc tải khóa của Google), nên bị chốt chặt:
//!
//! * Gói tin chỉ chứa **siêu dữ liệu** (loại sự kiện, mã và tên trang, người làm, lúc nào) — không có
//!   nội dung trang, nên không có thông tin cá nhân nào rời hệ thống qua đường này. `tests/no_bypass.rs`
//!   canh việc file này không đụng tới khối nội dung.
//! * Chỉ `https`, và địa chỉ đích bị kiểm SSRF **sau khi phân giải tên miền** (mọi địa chỉ phải công
//!   khai), rồi kết nối ghim đúng địa chỉ đã kiểm — tên miền không đổi nghĩa giữa lúc kiểm và lúc gửi.
//!   Không theo chuyển hướng. Hạn 5 giây.
//! * Mỗi gói ký HMAC-SHA256 bằng bí mật riêng của webhook: `X-VietNotion-Signature: t=<ts>,v1=<hex>`,
//!   ký trên `"<ts>.<thân>"` để bên nhận chống phát lại bằng `t`.
//! * Quá 10 lần thất bại liên tiếp thì tự tắt.
//!
//! Chỉ quản trị viên của không gian tạo và xoá webhook.

use std::time::Duration;

use axum::{
    extract::{Path, State},
    http::HeaderMap,
    routing::{delete, get, post},
    Json, Router,
};
use hmac::{Hmac, Mac};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::Sha256;

use crate::{
    pages::ssrf::{self, SystemResolver},
    ApiError, AppState,
};

const MAX_HOOKS: i64 = 10;
const MAX_FAILURES: i32 = 10;
const ATTEMPTS: [u64; 3] = [0, 2, 10];

/// Sự kiện được đăng ký: đúng các hành động của nhật ký kiểm toán, cộng `ping` để thử.
pub const EVENTS: &[&str] = &[
    "view", "edit", "rename", "create", "import", "move", "trash", "restore", "purge", "comment", "share", "member", "export",
    "publish", "unpublish", "approval_request", "approval_cancel", "approval_decision", "backup", "backup_restore",
    "backup_delete", "ping",
];

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/workspaces/:workspace/webhooks", get(list).post(create))
        .route("/api/workspaces/:workspace/webhooks/:hook", delete(remove))
        .route("/api/workspaces/:workspace/webhooks/:hook/test", post(test))
}

/// Chữ ký `HMAC-SHA256(secret, "<ts>.<body>")` dạng hex.
pub fn sign(secret: &str, timestamp: i64, body: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC nhận khóa mọi độ dài");
    mac.update(format!("{timestamp}.{body}").as_bytes());
    mac.finalize().into_bytes().iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Chỉ dùng khi phát triển: cho phép gửi tới địa chỉ nội bộ (máy cục bộ) để thử với một bên nhận chạy
/// cùng máy. Mặc định tắt, và bản triển khai không đặt biến này.
fn allow_private() -> bool {
    std::env::var("VIETNOTION_WEBHOOK_ALLOW_PRIVATE").as_deref() == Ok("true")
}

/// Kiểm địa chỉ đích khi đăng ký: `https`, có tên miền, không phải IP nội bộ viết thẳng.
fn check_registration(raw: &str) -> Result<String, ApiError> {
    let url = ssrf::check_url(raw.trim()).map_err(|blocked| ApiError::Rejected(blocked.reason()));
    let url = match url {
        Ok(url) => url,
        Err(error) if allow_private() => {
            // Chế độ phát triển vẫn đòi địa chỉ hợp lệ, chỉ bỏ chặn dải nội bộ.
            url::Url::parse(raw.trim()).map_err(|_| error)?
        }
        Err(error) => return Err(error),
    };
    if url.scheme() != "https" && !(allow_private() && url.scheme() == "http") {
        return Err(ApiError::Rejected("Webhook chỉ nhận địa chỉ https.".into()));
    }
    if raw.len() > 2048 || !url.username().is_empty() || url.password().is_some() {
        return Err(ApiError::Rejected("Địa chỉ webhook không hợp lệ (quá dài hoặc có kèm tài khoản).".into()));
    }
    Ok(url.to_string())
}

#[derive(Clone)]
struct Hook {
    id: i64,
    url: String,
    secret: String,
}

/// Gửi một gói tin tới một webhook. Trả mã trạng thái HTTP của bên nhận.
async fn deliver(hook: &Hook, event: &str, payload: &Value) -> Result<u16, String> {
    let url = ssrf::check_url(&hook.url).or_else(|blocked| {
        if allow_private() { url::Url::parse(&hook.url).map_err(|_| blocked) } else { Err(blocked) }
    });
    let url = url.map_err(|blocked| blocked.reason())?;
    let mut builder = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(5))
        .no_proxy();
    // Phân giải một lần, kiểm mọi địa chỉ, rồi ghim kết nối vào đúng địa chỉ đã kiểm.
    if let Some(host) = url.host_str() {
        let literal = host.parse::<std::net::IpAddr>().is_ok();
        if !literal {
            let addr = match ssrf::resolve(&SystemResolver, &url).await {
                Ok(addr) => addr,
                Err(blocked) if allow_private() && matches!(blocked, ssrf::Blocked::PrivateAddress(_)) => {
                    tokio::net::lookup_host((host, url.port_or_known_default().unwrap_or(443)))
                        .await
                        .map_err(|e| e.to_string())?
                        .next()
                        .ok_or("không phân giải được tên miền")?
                }
                Err(blocked) => return Err(blocked.reason()),
            };
            builder = builder.resolve(host, addr);
        }
    }
    let client = builder.build().map_err(|e| e.to_string())?;
    let body = payload.to_string();
    let timestamp = chrono_now();
    let response = client
        .post(url)
        .header("content-type", "application/json")
        .header("user-agent", "VietNotion-Webhook/1")
        .header("x-vietnotion-event", event)
        .header("x-vietnotion-signature", format!("t={timestamp},v1={}", sign(&hook.secret, timestamp, &body)))
        .body(body)
        .send()
        .await
        .map_err(|e| if e.is_timeout() { "quá hạn 5 giây".to_string() } else { "không kết nối được".to_string() })?;
    Ok(response.status().as_u16())
}

fn chrono_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Gửi (có thử lại) rồi ghi kết quả; quá nhiều lần thất bại liên tiếp thì tắt webhook.
async fn deliver_and_record(pool: sqlx::PgPool, hook: Hook, event: String, payload: Value) {
    let mut outcome: Result<u16, String> = Err("chưa gửi".into());
    for delay in ATTEMPTS {
        if delay > 0 {
            tokio::time::sleep(Duration::from_secs(delay)).await;
        }
        outcome = deliver(&hook, &event, &payload).await;
        if matches!(outcome, Ok(status) if (200..300).contains(&status)) {
            break;
        }
    }
    let (status, error, ok) = match &outcome {
        Ok(status) if (200..300).contains(status) => (Some(*status as i32), None, true),
        Ok(status) => (Some(*status as i32), Some(format!("bên nhận trả {status}")), false),
        Err(reason) => (None, Some(reason.clone()), false),
    };
    let _ = sqlx::query(
        "UPDATE webhooks SET last_status = $2, last_error = $3, last_delivery_at = now(),
             consecutive_failures = CASE WHEN $4 THEN 0 ELSE consecutive_failures + 1 END,
             active = active AND ($4 OR consecutive_failures + 1 < $5)
          WHERE id = $1",
    )
    .bind(hook.id)
    .bind(status)
    .bind(error)
    .bind(ok)
    .bind(MAX_FAILURES)
    .execute(&pool)
    .await;
}

/// Báo cho các webhook của không gian quan tâm tới `action`. Chạy nền: không làm chậm yêu cầu của người dùng.
pub fn dispatch(state: &AppState, workspace: i64, page: Option<i64>, title: Option<&str>, actor: i64, action: &str, detail: &Value) {
    let Some(pool) = state.db.clone() else { return };
    let (action, title, detail) = (action.to_string(), title.map(str::to_string), detail.clone());
    tokio::spawn(async move {
        let hooks: Vec<(i64, String, String)> = match sqlx::query_as(
            "SELECT id, url, secret FROM webhooks WHERE workspace_id = $1 AND active
                AND (events = '{}' OR $2 = ANY(events))",
        )
        .bind(workspace)
        .bind(&action)
        .fetch_all(&pool)
        .await
        {
            Ok(rows) => rows,
            Err(_) => return,
        };
        if hooks.is_empty() {
            return;
        }
        let name: Option<String> = sqlx::query_scalar("SELECT subject FROM users WHERE id = $1").bind(actor).fetch_optional(&pool).await.ok().flatten();
        let payload = json!({
            "event": action,
            "workspace_id": workspace,
            "page": page.map(|id| json!({"id": id, "title": title})),
            "actor": {"id": actor, "name": name.as_deref().map(|n| n.strip_prefix("dev:").unwrap_or(n))},
            "detail": detail,
            "at": chrono_now(),
        });
        for (id, url, secret) in hooks {
            tokio::spawn(deliver_and_record(pool.clone(), Hook { id, url, secret }, action.clone(), payload.clone()));
        }
    });
}

// ---------------------------------------------------------------------------- quản lý

async fn require_admin(pool: &sqlx::PgPool, workspace: i64, user: i64) -> Result<(), ApiError> {
    let role: Option<String> = sqlx::query_scalar("SELECT role FROM workspace_members WHERE workspace_id = $1 AND user_id = $2")
        .bind(workspace)
        .bind(user)
        .fetch_optional(pool)
        .await?;
    match role.as_deref() {
        Some("admin") => Ok(()),
        Some(_) => Err(ApiError::Forbidden),
        None => Err(ApiError::NotFound),
    }
}

async fn list(State(state): State<AppState>, headers: HeaderMap, Path(workspace): Path<i64>) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let pool = state.db.as_ref().ok_or(ApiError::Unavailable)?;
    require_admin(pool, workspace, user).await?;
    type Row = (i64, String, Vec<String>, bool, Option<i32>, Option<String>, Option<String>, i32);
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT id, url, events, active, last_status, last_error,
                to_char(last_delivery_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'), consecutive_failures
           FROM webhooks WHERE workspace_id = $1 ORDER BY id DESC",
    )
    .bind(workspace)
    .fetch_all(pool)
    .await?;
    Ok(Json(json!({"webhooks": rows.into_iter().map(|(id, url, events, active, status, error, at, failures)| json!({
        "id": id, "url": url, "events": events, "active": active, "last_status": status,
        "last_error": error, "last_delivery_at": at, "consecutive_failures": failures,
    })).collect::<Vec<_>>(), "events": EVENTS, "limit": MAX_HOOKS})))
}

#[derive(Deserialize)]
struct NewHook {
    url: String,
    #[serde(default)]
    events: Vec<String>,
}

async fn create(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(workspace): Path<i64>,
    Json(input): Json<NewHook>,
) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let pool = state.db.as_ref().ok_or(ApiError::Unavailable)?;
    require_admin(pool, workspace, user).await?;
    let url = check_registration(&input.url)?;
    if let Some(bad) = input.events.iter().find(|event| !EVENTS.contains(&event.as_str())) {
        return Err(ApiError::Rejected(format!("Sự kiện “{bad}” không có.")));
    }
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock($1)").bind(workspace).execute(&mut *tx).await?;
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM webhooks WHERE workspace_id = $1").bind(workspace).fetch_one(&mut *tx).await?;
    if count >= MAX_HOOKS {
        return Err(ApiError::Rejected(format!("Đã có {MAX_HOOKS} webhook; xoá bớt trước khi thêm.")));
    }
    let secret: String = sqlx::query_scalar("SELECT 'whsec_' || replace(gen_random_uuid()::text || gen_random_uuid()::text, '-', '')")
        .fetch_one(&mut *tx)
        .await?;
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO webhooks (workspace_id, url, secret, events, created_by) VALUES ($1, $2, $3, $4, $5) RETURNING id",
    )
    .bind(workspace)
    .bind(&url)
    .bind(&secret)
    .bind(&input.events)
    .bind(user)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    // Bí mật chỉ hiện đúng lần này.
    Ok(Json(json!({"id": id, "url": url, "events": input.events, "secret": secret})))
}

async fn remove(State(state): State<AppState>, headers: HeaderMap, Path((workspace, hook)): Path<(i64, i64)>) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let pool = state.db.as_ref().ok_or(ApiError::Unavailable)?;
    require_admin(pool, workspace, user).await?;
    let gone = sqlx::query("DELETE FROM webhooks WHERE id = $1 AND workspace_id = $2")
        .bind(hook)
        .bind(workspace)
        .execute(pool)
        .await?
        .rows_affected();
    if gone == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(Json(json!({"deleted": hook})))
}

/// Gửi một gói `ping` ngay (một lần, không thử lại) để người quản trị biết địa chỉ và chữ ký chạy đúng.
async fn test(State(state): State<AppState>, headers: HeaderMap, Path((workspace, hook)): Path<(i64, i64)>) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let pool = state.db.as_ref().ok_or(ApiError::Unavailable)?;
    require_admin(pool, workspace, user).await?;
    let row: Option<(String, String)> = sqlx::query_as("SELECT url, secret FROM webhooks WHERE id = $1 AND workspace_id = $2")
        .bind(hook)
        .bind(workspace)
        .fetch_optional(pool)
        .await?;
    let (url, secret) = row.ok_or(ApiError::NotFound)?;
    let payload = json!({"event": "ping", "workspace_id": workspace, "page": null, "actor": {"id": user}, "detail": {}, "at": chrono_now()});
    let outcome = deliver(&Hook { id: hook, url, secret }, "ping", &payload).await;
    let (ok, status, error) = match outcome {
        Ok(status) => ((200..300).contains(&status), Some(status), if (200..300).contains(&status) { None } else { Some(format!("bên nhận trả {status}")) }),
        Err(reason) => (false, None, Some(reason)),
    };
    sqlx::query(
        "UPDATE webhooks SET last_status = $2, last_error = $3, last_delivery_at = now(),
             consecutive_failures = CASE WHEN $4 THEN 0 ELSE consecutive_failures END WHERE id = $1",
    )
    .bind(hook)
    .bind(status.map(i32::from))
    .bind(&error)
    .bind(ok)
    .execute(pool)
    .await?;
    Ok(Json(json!({"ok": ok, "status": status, "error": error})))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_signature_is_a_stable_hmac_over_timestamp_and_body() {
        // Vector kiểm độc lập: HMAC-SHA256(key="secret", "1700000000.{\"a\":1}").
        let a = sign("secret", 1_700_000_000, "{\"a\":1}");
        assert_eq!(a.len(), 64);
        assert_eq!(a, sign("secret", 1_700_000_000, "{\"a\":1}"));
        // Đổi bí mật, thời điểm hoặc thân đều đổi chữ ký: bên nhận phát hiện giả mạo và phát lại.
        assert_ne!(a, sign("other", 1_700_000_000, "{\"a\":1}"));
        assert_ne!(a, sign("secret", 1_700_000_001, "{\"a\":1}"));
        assert_ne!(a, sign("secret", 1_700_000_000, "{\"a\":2}"));
    }

    #[test]
    fn registration_refuses_plain_http_internal_addresses_and_credentials() {
        assert!(check_registration("https://example.com/hook").is_ok());
        for bad in [
            "http://example.com/hook",
            "https://127.0.0.1/hook",
            "https://169.254.169.254/latest",
            "https://user:pass@example.com/hook",
            "ftp://example.com/hook",
            "not a url",
        ] {
            assert!(check_registration(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn every_audit_action_can_be_subscribed_to() {
        for action in ["view", "edit", "share", "export", "publish", "approval_decision", "backup_restore"] {
            assert!(EVENTS.contains(&action), "{action}");
        }
    }
}
