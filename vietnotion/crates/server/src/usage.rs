//! Thống kê sử dụng: mỗi ngày, mỗi người, mỗi tính năng một dòng kèm số lần (bảng `usage_daily`).
//!
//! Chỉ ghi `ngày · mã người dùng · tính năng · số lần`: không nội dung trang, không email, không địa
//! chỉ IP, không đường dẫn. Đủ để tính số người dùng theo ngày/tuần/tháng, người mới, tỉ lệ quay lại
//! và tính năng nào được dùng (xem `deploy/stats.sh`). Xoá tài khoản thì các dòng của người đó xoá theo.
//!
//! Để không thêm một lần ghi cơ sở dữ liệu vào mỗi yêu cầu, số lần được cộng trong bộ nhớ rồi đổ
//! xuống theo lô mỗi [`FLUSH_EVERY`]; mã người dùng của một phiên chỉ tra một lần mỗi ngày. Máy chủ
//! tắt đột ngột thì mất tối đa số đếm của lô đang chờ, chấp nhận được cho thống kê.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::{
    extract::{Request, State},
    http::{header, Method, StatusCode},
    middleware::Next,
    response::Response,
};
use sqlx::PgPool;

use crate::AppState;

/// Khoảng đổ số đếm xuống cơ sở dữ liệu.
pub const FLUSH_EVERY: Duration = Duration::from_secs(60);
/// Tính năng ghi cho mọi yêu cầu đã đăng nhập thành công: đếm người dùng trong ngày.
pub const OPEN_APP: &str = "mo_app";
/// Giới hạn số phiên nhớ trong bộ nhớ; vượt thì xoá hết (tra lại cũng chỉ tốn một truy vấn).
const MAX_CACHED_TOKENS: usize = 10_000;
/// Ngày tính theo giờ Việt Nam.
const VN_OFFSET_SECS: i64 = 7 * 3600;

/// Tính năng của một yêu cầu, theo phương thức và đường dẫn. `None`: chỉ đếm là "mở app".
pub fn feature(method: &Method, path: &str) -> Option<&'static str> {
    let read = method == Method::GET || method == Method::HEAD;
    let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    let has = |segment: &str| parts.iter().skip(2).any(|part| *part == segment);
    match parts.as_slice() {
        ["api", "ai", "chat"] | ["api", "ask"] => Some("copilot"),
        ["api", "search"] | ["api", "workspaces", _, "search"] => Some("tim_kiem"),
        ["api", "databases", ..] => Some("bang_du_lieu"),
        ["api", "imports", ..] => Some("nhap_xuat"),
        ["api", "invitations", ..] => Some("chia_se"),
        ["api", "workspaces", _, "templates", ..] => Some("mau"),
        ["api", "workspaces", _, "backups", ..] | ["api", "workspaces", _, "export"] => Some("nhap_xuat"),
        ["api", "workspaces", _, "members" | "invitations", ..] => Some("chia_se"),
        ["api", "workspaces", _, "pages"] if !read => Some("soan_trang"),
        ["api", "pages", _, ..] => {
            if has("ai") {
                Some("viet_ai")
            } else if has("database") {
                Some("bang_du_lieu")
            } else if has("comments") {
                Some("binh_luan")
            } else if has("permissions") || has("invitations") || has("publication") || has("inheritance") || has("general-access") {
                Some("chia_se")
            } else if has("template") || has("instantiate") {
                Some("mau")
            } else if has("export") || has("imports") || (has("markdown") && read) {
                Some("nhap_xuat")
            } else if has("attachments") {
                Some("tep_dinh_kem")
            } else if parts.len() == 3 && read {
                Some("doc_trang")
            } else if !read || has("ws") {
                Some("soan_trang")
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Đường không tính là sử dụng: kiểm tra sức khoẻ, đăng nhập, trang công khai, đếm trạng thái AI.
fn counted(path: &str) -> bool {
    path.starts_with("/api/")
        && !matches!(path, "/api/health" | "/api/auth/login" | "/api/auth/logout" | "/api/ai/status" | "/api/ai/warmup")
        && !path.starts_with("/api/public/")
}

/// Ngày hiện tại (giờ Việt Nam), dạng số ngày kể từ 1970-01-01.
fn today() -> i64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() as i64)
        .unwrap_or_default();
    (now + VN_OFFSET_SECS).div_euclid(86_400)
}

#[derive(Default)]
struct Inner {
    /// Phiên → (ngày đã tra, mã người dùng). Tra lại khi sang ngày mới.
    users: HashMap<String, (i64, i64)>,
    /// (ngày, người, tính năng) → số lần chưa đổ xuống.
    pending: HashMap<(i64, i64, &'static str), i32>,
}

/// Bộ đếm dùng chung trong `AppState`.
#[derive(Default, Clone)]
pub struct UsageCounter {
    inner: Arc<Mutex<Inner>>,
}

impl UsageCounter {
    fn cached_user(&self, token: &str, day: i64) -> Option<i64> {
        let inner = self.inner.lock().ok()?;
        inner.users.get(token).filter(|(seen, _)| *seen == day).map(|(_, user)| *user)
    }

    fn remember(&self, token: &str, day: i64, user: i64) {
        if let Ok(mut inner) = self.inner.lock() {
            if inner.users.len() >= MAX_CACHED_TOKENS {
                inner.users.clear();
            }
            inner.users.insert(token.to_string(), (day, user));
        }
    }

    fn add(&self, day: i64, user: i64, feature: &'static str) {
        if let Ok(mut inner) = self.inner.lock() {
            *inner.pending.entry((day, user, feature)).or_default() += 1;
        }
    }

    fn take(&self) -> Vec<((i64, i64, &'static str), i32)> {
        self.inner
            .lock()
            .map(|mut inner| inner.pending.drain().collect())
            .unwrap_or_default()
    }

    /// Đổ số đếm đang chờ xuống bảng `usage_daily`, cộng dồn vào dòng đã có. Lỗi thì trả số đếm lại
    /// hàng chờ để lần sau thử tiếp.
    pub async fn flush(&self, pool: &PgPool) -> Result<usize, sqlx::Error> {
        let batch = self.take();
        if batch.is_empty() {
            return Ok(0);
        }
        let (mut days, mut users, mut features, mut counts) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for ((day, user, feature), count) in &batch {
            days.push(*day as i32);
            users.push(*user);
            features.push(feature.to_string());
            counts.push(*count);
        }
        let result = sqlx::query(
            "INSERT INTO usage_daily (day, user_id, feature, count)
             SELECT DATE '1970-01-01' + d, u, f, c
             FROM unnest($1::int[], $2::bigint[], $3::text[], $4::int[]) AS t(d, u, f, c)
             WHERE EXISTS (SELECT 1 FROM users WHERE users.id = u)
             ON CONFLICT (day, user_id, feature) DO UPDATE SET count = usage_daily.count + EXCLUDED.count",
        )
        .bind(&days)
        .bind(&users)
        .bind(&features)
        .bind(&counts)
        .execute(pool)
        .await;
        match result {
            Ok(_) => Ok(batch.len()),
            Err(error) => {
                if let Ok(mut inner) = self.inner.lock() {
                    for (key, count) in batch {
                        *inner.pending.entry(key).or_default() += count;
                    }
                }
                Err(error)
            }
        }
    }
}

/// Tiến trình nền đổ số đếm theo lô.
pub fn spawn_flusher(counter: UsageCounter, pool: PgPool, every: Duration) {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(every);
        tick.tick().await;
        loop {
            tick.tick().await;
            if let Err(error) = counter.flush(&pool).await {
                eprintln!("thống kê sử dụng: chưa ghi được lô số đếm ({error}), sẽ thử lại");
            }
        }
    });
}

/// Lớp trung gian: sau một yêu cầu đã đăng nhập thành công, cộng một lần "mở app" và một lần cho
/// tính năng của yêu cầu (nếu có).
pub async fn layer(State(state): State<AppState>, request: Request, next: Next) -> Response {
    let path = request.uri().path().to_string();
    let token = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .filter(|token| !token.is_empty())
        .map(str::to_string);
    let (Some(token), true, true) = (token, counted(&path), state.db.is_some()) else {
        return next.run(request).await;
    };
    let feature = feature(request.method(), &path);
    let headers = request.headers().clone();
    let response = next.run(request).await;
    let status = response.status();
    if !(status.is_success() || status == StatusCode::SWITCHING_PROTOCOLS) {
        return response;
    }
    let day = today();
    let counter = state.usage();
    let user = match counter.cached_user(&token, day) {
        Some(user) => Some(user),
        None => match state.user(&headers).await {
            Ok(user) => {
                counter.remember(&token, day, user);
                Some(user)
            }
            Err(_) => None,
        },
    };
    if let Some(user) = user {
        counter.add(day, user, OPEN_APP);
        if let Some(feature) = feature {
            counter.add(day, user, feature);
        }
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phan_loai_tinh_nang() {
        let get = Method::GET;
        let post = Method::POST;
        let patch = Method::PATCH;
        assert_eq!(feature(&post, "/api/ai/chat"), Some("copilot"));
        assert_eq!(feature(&post, "/api/pages/4/ai/suggestions"), Some("viet_ai"));
        assert_eq!(feature(&get, "/api/pages/4"), Some("doc_trang"));
        assert_eq!(feature(&patch, "/api/pages/4/content/9"), Some("soan_trang"));
        assert_eq!(feature(&patch, "/api/pages/4/title"), Some("soan_trang"));
        assert_eq!(feature(&post, "/api/workspaces/2/pages"), Some("soan_trang"));
        assert_eq!(feature(&get, "/api/workspaces/2/pages"), None);
        assert_eq!(feature(&patch, "/api/databases/3/rows/8"), Some("bang_du_lieu"));
        assert_eq!(feature(&get, "/api/pages/4/database"), Some("bang_du_lieu"));
        assert_eq!(feature(&get, "/api/workspaces/2/search"), Some("tim_kiem"));
        assert_eq!(feature(&post, "/api/pages/4/collab/comments"), Some("binh_luan"));
        assert_eq!(feature(&Method::PUT, "/api/pages/4/permissions/7"), Some("chia_se"));
        assert_eq!(feature(&post, "/api/workspaces/2/members"), Some("chia_se"));
        assert_eq!(feature(&post, "/api/workspaces/2/templates/starter"), Some("mau"));
        assert_eq!(feature(&get, "/api/pages/4/export/pdf"), Some("nhap_xuat"));
        assert_eq!(feature(&post, "/api/pages/4/attachments"), Some("tep_dinh_kem"));
        assert_eq!(feature(&get, "/api/pages/4/collab/ws"), Some("soan_trang"));
        assert_eq!(feature(&get, "/api/pages/4/tree"), None);
        assert_eq!(feature(&get, "/api/workspaces"), None);
    }

    #[test]
    fn duong_khong_tinh_la_su_dung() {
        assert!(counted("/api/pages/4"));
        assert!(!counted("/api/health"));
        assert!(!counted("/api/auth/login"));
        assert!(!counted("/api/public/abc"));
        assert!(!counted("/api/ai/status"));
        assert!(!counted("/assets/index.js"));
    }

    #[test]
    fn cong_don_trong_bo_nho_va_tra_phien_theo_ngay() {
        let counter = UsageCounter::default();
        counter.remember("t", 100, 7);
        assert_eq!(counter.cached_user("t", 100), Some(7));
        assert_eq!(counter.cached_user("t", 101), None, "sang ngày mới thì tra lại");
        counter.add(100, 7, OPEN_APP);
        counter.add(100, 7, OPEN_APP);
        counter.add(100, 7, "copilot");
        let mut batch = counter.take();
        batch.sort();
        assert_eq!(batch, vec![((100, 7, "copilot"), 1), ((100, 7, OPEN_APP), 2)]);
        assert!(counter.take().is_empty());
    }
}
