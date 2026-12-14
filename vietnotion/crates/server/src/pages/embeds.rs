//! Nhúng nội dung ngoài: lấy tiêu đề và ảnh xem trước từ siêu dữ liệu công khai, chỉ nhúng khung
//! tương tác cho nguồn trong danh sách cho phép, và không bao giờ đi tới mạng nội bộ.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::{
    async_trait,
    body::Bytes,
    extract::{Path, State},
    http::HeaderMap,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use url::Url;

use super::{blocks, decode, ssrf, Ctx, Ids, Trash};
use crate::{permissions::PageRole, ApiError, AppState};

/// Thời gian chờ đã định cho một lần lấy xem trước.
pub const PREVIEW_TIMEOUT: Duration = Duration::from_secs(5);
/// Số bước chuyển hướng tối đa được đi theo.
pub const MAX_REDIRECTS: usize = 3;
/// Chỉ đọc phần đầu của trang đích: siêu dữ liệu xem trước luôn nằm trong `<head>`.
pub const MAX_PREVIEW_BYTES: usize = 512 * 1024;

/// Nguồn được phép nhúng khung tương tác. Mọi nguồn khác chỉ hiện liên kết kèm xem trước.
pub const INTERACTIVE_HOSTS: &[&str] = &[
    "youtube.com",
    "youtube-nocookie.com",
    "youtu.be",
    "vimeo.com",
    "docs.google.com",
    "drive.google.com",
    "figma.com",
    "codesandbox.io",
    "codepen.io",
    "spotify.com",
    "soundcloud.com",
];

/// Khung nhúng chạy ở chế độ hạn chế quyền: không có `allow-same-origin`, nên nội dung nhúng
/// không với được phiên đăng nhập của người xem.
pub const SANDBOX: &str = "allow-scripts allow-popups allow-presentation";

#[derive(Debug)]
pub enum FetchError {
    Timeout,
    Transport(String),
}

pub struct FetchedPage {
    pub status: u16,
    pub location: Option<String>,
    pub body: String,
}

/// Cửa **duy nhất** để máy chủ tự đi lấy một địa chỉ ngoài.
///
/// `addr` là địa chỉ IP đã được [`ssrf`] duyệt: bản cài đặt thật phải nối thẳng tới nó, để tên
/// miền không đổi nghĩa được giữa lúc kiểm và lúc gửi (DNS rebinding).
///
/// Crate này **không** kèm bản cài đặt dùng thư viện khách HTTP: bất biến của nhóm `ai`
/// (`crates/llm-gateway/tests/no_bypass.rs`) cấm mọi crate trong kho kéo về một khách HTTP
/// riêng, vì như thế là mở một đường ra Internet không đi qua lớp che định danh. Bộ đi lấy
/// thật được cắm từ ngoài qua [`crate::AppState::with_url_fetcher`], đúng như nhà cung cấp mô
/// hình được cắm vào gateway.
#[async_trait]
pub trait UrlFetcher: ssrf::Resolver {
    async fn get(&self, url: &str, addr: SocketAddr) -> Result<FetchedPage, FetchError>;
}

/// Mặc định khi chưa cắm bộ đi lấy nào: không gửi gì cả, khối nhúng hiện địa chỉ trần.
/// Việc kiểm địa chỉ nội bộ vẫn chạy trước đó, nên đường này không nới lỏng gì về an toàn.
#[derive(Default)]
pub struct UnconfiguredFetcher;

#[async_trait]
impl ssrf::Resolver for UnconfiguredFetcher {
    async fn lookup(&self, host: &str, port: u16) -> Result<Vec<SocketAddr>, String> {
        ssrf::SystemResolver.lookup(host, port).await
    }
}

#[async_trait]
impl UrlFetcher for UnconfiguredFetcher {
    async fn get(&self, _url: &str, _addr: SocketAddr) -> Result<FetchedPage, FetchError> {
        Err(FetchError::Transport(
            "chưa cấu hình dịch vụ lấy xem trước".into(),
        ))
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Preview {
    pub url: String,
    pub title: Option<String>,
    pub image: Option<String>,
    /// Lý do chưa lấy được xem trước; khối vẫn hiện địa chỉ trần.
    pub unavailable: Option<String>,
}

/// Khung tương tác chỉ dành cho nguồn trong danh sách cho phép (khớp cả tên miền con).
pub fn interactive(url: &Url) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    let host = host.trim_end_matches('.').to_lowercase();
    INTERACTIVE_HOSTS
        .iter()
        .any(|allowed| host == *allowed || host.ends_with(&format!(".{allowed}")))
}

fn unescape(value: &str) -> String {
    value
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// Giá trị của một thuộc tính trong một thẻ HTML.
fn attribute(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_lowercase();
    let mut from = 0;
    while let Some(found) = lower[from..].find(name) {
        let start = from + found;
        let after = start + name.len();
        let before_is_space = start == 0
            || lower[..start]
                .chars()
                .next_back()
                .is_some_and(char::is_whitespace);
        let rest = lower[after..].trim_start();
        if before_is_space && rest.starts_with('=') {
            let value = tag[after..]
                .trim_start()
                .trim_start_matches('=')
                .trim_start();
            let quote = value.chars().next()?;
            let value = if quote == '"' || quote == '\'' {
                value[1..].split(quote).next()?
            } else {
                value.split_whitespace().next()?
            };
            return Some(unescape(value));
        }
        from = after;
    }
    None
}

/// Tiêu đề và ảnh xem trước lấy từ siêu dữ liệu công khai của trang đích.
pub fn metadata(html: &str) -> (Option<String>, Option<String>) {
    let mut title = None;
    let mut image = None;
    let lower = html.to_lowercase();
    let mut cursor = 0;
    while let Some(found) = lower[cursor..].find("<meta") {
        let start = cursor + found;
        let end = lower[start..].find('>').map_or(lower.len(), |o| start + o);
        let tag = &html[start..end];
        let key = attribute(tag, "property")
            .or_else(|| attribute(tag, "name"))
            .unwrap_or_default()
            .to_lowercase();
        if let Some(content) = attribute(tag, "content") {
            match key.as_str() {
                "og:title" | "twitter:title" => title = title.or(Some(content)),
                "og:image" | "og:image:url" | "twitter:image" => image = image.or(Some(content)),
                _ => {}
            }
        }
        cursor = end.max(start + 5);
    }
    if title.is_none() {
        if let Some(start) = lower.find("<title") {
            if let Some(open) = lower[start..].find('>') {
                let from = start + open + 1;
                if let Some(close) = lower[from..].find("</title") {
                    let text = unescape(html[from..from + close].trim());
                    if !text.is_empty() {
                        title = Some(text);
                    }
                }
            }
        }
    }
    (title, image)
}

/// Lấy xem trước của một địa chỉ. `Err(ApiError::Rejected)` nghĩa là địa chỉ bị chặn vì trỏ vào
/// mạng nội bộ; máy chủ đích không trả lời thì trả về `Preview` có `unavailable`, không phải lỗi,
/// để thao tác soạn thảo không bị chặn.
pub async fn preview(fetcher: &dyn UrlFetcher, raw: &str) -> Result<Preview, ApiError> {
    let mut url = ssrf::check_url(raw).map_err(|blocked| ApiError::Rejected(blocked.reason()))?;
    for _ in 0..=MAX_REDIRECTS {
        let addr = ssrf::resolve(fetcher, &url)
            .await
            .map_err(|blocked| ApiError::Rejected(blocked.reason()))?;
        let page = match fetcher.get(url.as_str(), addr).await {
            Ok(page) => page,
            Err(FetchError::Timeout) => {
                return Ok(Preview {
                    url: url.to_string(),
                    unavailable: Some("Máy chủ đích không trả lời trong thời gian chờ".into()),
                    ..Preview::default()
                })
            }
            Err(FetchError::Transport(_)) => {
                return Ok(Preview {
                    url: url.to_string(),
                    unavailable: Some("Chưa lấy được xem trước của địa chỉ này".into()),
                    ..Preview::default()
                })
            }
        };
        if (300..400).contains(&page.status) {
            let Some(location) = page.location else {
                break;
            };
            let next = url
                .join(&location)
                .map_err(|_| ApiError::Rejected("Chuyển hướng tới địa chỉ không hợp lệ".into()))?;
            // Dừng ngay tại bước chuyển hướng trỏ vào mạng nội bộ.
            url = ssrf::check_url(next.as_str())
                .map_err(|blocked| ApiError::Rejected(blocked.reason()))?;
            continue;
        }
        if page.status >= 400 {
            return Ok(Preview {
                url: url.to_string(),
                unavailable: Some(format!("Máy chủ đích trả về mã {}", page.status)),
                ..Preview::default()
            });
        }
        let (title, image) = metadata(&page.body);
        return Ok(Preview {
            url: url.to_string(),
            title,
            image,
            unavailable: None,
        });
    }
    Ok(Preview {
        url: url.to_string(),
        unavailable: Some("Địa chỉ chuyển hướng quá nhiều lần".into()),
        ..Preview::default()
    })
}

/// Chuẩn hoá thuộc tính khối nhúng trên **mọi** đường ghi (tạo, sửa, lưu cả trang), không chỉ
/// đường `POST /embeds`: khung tương tác và `sandbox` do máy chủ quyết từ địa chỉ, không tin
/// giá trị máy khách gửi lên — nếu không, một máy khách sửa tay `interactive: true` là nhúng
/// được khung của bất kỳ trang nào.
pub(crate) fn normalize(props: &mut serde_json::Map<String, Value>) -> Result<(), ApiError> {
    let raw = props
        .get("url")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim();
    let url = Url::parse(raw)
        .ok()
        .filter(|url| matches!(url.scheme(), "http" | "https"))
        .ok_or_else(|| ApiError::Rejected("Khối nhúng cần một địa chỉ http hoặc https".into()))?;
    let interactive = interactive(&url);
    props.insert("url".into(), json!(url.as_str()));
    props.insert("interactive".into(), json!(interactive));
    props.insert(
        "sandbox".into(),
        if interactive {
            json!(SANDBOX)
        } else {
            Value::Null
        },
    );
    props.insert("referrer_policy".into(), json!("no-referrer"));
    super::handwriting::clamp_height(props, 120.0, 2_400.0);
    Ok(())
}

#[derive(Deserialize)]
struct NewEmbed {
    url: String,
    #[serde(default)]
    after: Option<i64>,
}

pub(crate) async fn create(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(ids): Path<Ids>,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    let input: NewEmbed = decode(&body)?;
    let fetcher: Arc<dyn UrlFetcher> = state.url_fetcher()?;
    let mut ctx = Ctx::begin(&state, &headers).await?;
    let page = ctx.open(ids.page()?, PageRole::Editor, Trash::Live).await?;
    // Quyền được quyết định trước khi có bất kỳ yêu cầu nào ra ngoài.
    let preview = preview(fetcher.as_ref(), &input.url).await?;
    let parsed = Url::parse(&preview.url).map_err(|_| ApiError::InvalidInput)?;
    let interactive = interactive(&parsed);
    let props = json!({
        "url": preview.url,
        "title": preview.title,
        "image": preview.image,
        "interactive": interactive,
        "sandbox": if interactive { Some(SANDBOX) } else { None },
        "referrer_policy": "no-referrer",
        "preview": if preview.unavailable.is_some() { "unavailable" } else { "ok" },
        "unavailable": preview.unavailable,
    });
    let block = blocks::insert(
        &mut ctx,
        page.id,
        blocks::NewBlock {
            block_type: "embed".into(),
            content: preview.title.clone().unwrap_or_else(|| preview.url.clone()),
            props,
            parent_block_id: None,
            after: input.after,
            first: false,
        },
    )
    .await?;
    ctx.commit().await?;
    Ok(Json(block))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metadata_comes_from_open_graph_tags_then_the_title_element() {
        let html = r#"<html><head><title>Bỏ qua</title>
            <meta property="og:title" content="Tiêu đề &amp; mô tả">
            <meta name="og:image" content="https://anh.example/xem-truoc.png"></head></html>"#;
        assert_eq!(
            metadata(html),
            (
                Some("Tiêu đề & mô tả".into()),
                Some("https://anh.example/xem-truoc.png".into())
            )
        );
        assert_eq!(
            metadata("<html><head><title>Chỉ có tiêu đề</title></head></html>"),
            (Some("Chỉ có tiêu đề".into()), None)
        );
    }

    #[test]
    fn client_cannot_force_an_interactive_frame_or_a_script_url() {
        let mut forged = serde_json::Map::new();
        forged.insert("url".into(), json!("https://example.com/x"));
        forged.insert("interactive".into(), json!(true));
        forged.insert("sandbox".into(), json!("allow-scripts allow-same-origin"));
        normalize(&mut forged).unwrap();
        assert_eq!(forged["interactive"], json!(false));
        assert_eq!(forged["sandbox"], Value::Null);

        let mut video = serde_json::Map::new();
        video.insert("url".into(), json!("https://youtu.be/abc"));
        normalize(&mut video).unwrap();
        assert_eq!(video["sandbox"], json!(SANDBOX));

        for bad in [
            "javascript:alert(1)",
            "data:text/html,x",
            "",
            "khong-phai-dia-chi",
        ] {
            let mut props = serde_json::Map::new();
            props.insert("url".into(), json!(bad));
            assert!(normalize(&mut props).is_err(), "{bad}");
        }
    }

    #[test]
    fn only_allowlisted_hosts_get_an_interactive_frame() {
        for allowed in [
            "https://www.youtube.com/watch?v=1",
            "https://youtu.be/1",
            "https://docs.google.com/document/d/1",
        ] {
            assert!(interactive(&Url::parse(allowed).unwrap()), "{allowed}");
        }
        for other in ["https://example.com/", "https://notyoutube.com/"] {
            assert!(!interactive(&Url::parse(other).unwrap()), "{other}");
        }
    }
}
