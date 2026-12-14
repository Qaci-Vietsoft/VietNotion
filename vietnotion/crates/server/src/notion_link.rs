//! Đường ra mạng thứ ba, có chủ ý (quyết định 2026-12-15): **đọc** một trang mẫu Notion công khai
//! mà người dùng dán link, để nhập về thành mẫu của VietNotion.
//!
//! Giới hạn của đường này (bài kiểm `notion_link_is_read_only_and_fixed` trong `no_bypass.rs` canh):
//!
//! * Chỉ tới hai địa chỉ cố định: API đọc trang công khai `https://www.notion.so/api/v3/` và trang
//!   thư viện mẫu `https://www.notion.com/templates/<tên-mẫu>`. Link người dùng dán **không bao giờ**
//!   được gọi thẳng: chỉ tách lấy mã trang (32 chữ số hex) hoặc tên mẫu (chữ thường, số, gạch nối),
//!   nên không có đường SSRF tới địa chỉ nội bộ.
//! * Thứ gửi đi chỉ là mã trang/bảng do Notion cấp — không có nội dung trang nào của VietNotion.
//!   Tệp này không đụng tới cơ sở dữ liệu.
//! * Không theo chuyển hướng, không qua proxy, có hạn thời gian và giới hạn kích thước phản hồi.

use std::time::Duration;

use reqwest::redirect;
use serde_json::{json, Value};

const NOTION_API: &str = "https://www.notion.so/api/v3/";
const NOTION_GALLERY: &str = "https://www.notion.com/templates/";
/// Phản hồi lớn hơn mức này bị bỏ: một trang mẫu bình thường chỉ vài trăm KB.
const MAX_RESPONSE_BYTES: usize = 6 * 1024 * 1024;
/// Một trang dài được Notion chia nhiều đoạn; quá số đoạn này thì dừng.
const MAX_CHUNKS: u64 = 8;

#[derive(Debug)]
pub enum NotionError {
    /// Trang không công khai, không tồn tại, hoặc Notion từ chối.
    NotFound,
    /// Lỗi mạng, hết giờ, phản hồi quá lớn hoặc không đọc được.
    Unavailable(String),
}

pub struct NotionClient {
    http: reqwest::Client,
}

/// Mã trang Notion dạng 8-4-4-4-12, đã kiểm chỉ gồm chữ số hex.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotionId(String);

impl NotionId {
    /// Nhận 32 chữ số hex (có hoặc không có gạch nối).
    pub fn parse(text: &str) -> Option<Self> {
        let hex: String = text.chars().filter(|c| *c != '-').collect();
        if hex.len() != 32 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let hex = hex.to_ascii_lowercase();
        Some(Self(format!(
            "{}-{}-{}-{}-{}",
            &hex[0..8],
            &hex[8..12],
            &hex[12..16],
            &hex[16..20],
            &hex[20..32]
        )))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Tên mẫu trong thư viện Notion (`notion.com/templates/<tên>`): chữ thường, số, gạch nối.
pub fn gallery_slug(text: &str) -> Option<&str> {
    let ok = !text.is_empty()
        && text.len() <= 160
        && text.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    ok.then_some(text)
}

impl NotionClient {
    pub fn new() -> Result<Self, NotionError> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .redirect(redirect::Policy::none())
            .no_proxy()
            .user_agent("VietNotion-template-import")
            .build()
            .map_err(|error| NotionError::Unavailable(error.to_string()))?;
        Ok(Self { http })
    }

    async fn read(response: reqwest::Response) -> Result<Vec<u8>, NotionError> {
        let status = response.status();
        if status.is_client_error() {
            return Err(NotionError::NotFound);
        }
        if !status.is_success() {
            return Err(NotionError::Unavailable(format!("Notion trả mã {status}")));
        }
        if response.content_length().is_some_and(|length| length as usize > MAX_RESPONSE_BYTES) {
            return Err(NotionError::Unavailable("phản hồi quá lớn".into()));
        }
        let mut response = response;
        let mut bytes = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|error| NotionError::Unavailable(error.to_string()))?
        {
            bytes.extend_from_slice(&chunk);
            if bytes.len() > MAX_RESPONSE_BYTES {
                return Err(NotionError::Unavailable("phản hồi quá lớn".into()));
            }
        }
        Ok(bytes)
    }

    async fn call(&self, endpoint: &'static str, payload: Value) -> Result<Value, NotionError> {
        let response = self
            .http
            .post(format!("{NOTION_API}{endpoint}"))
            .json(&payload)
            .send()
            .await
            .map_err(|error| NotionError::Unavailable(error.to_string()))?;
        let bytes = Self::read(response).await?;
        serde_json::from_slice(&bytes).map_err(|error| NotionError::Unavailable(error.to_string()))
    }

    /// Toàn bộ khối của một trang công khai (không gồm nội dung trang con), gộp mọi đoạn.
    pub async fn load_page(&self, page: &NotionId) -> Result<Value, NotionError> {
        let mut merged = json!({});
        let mut cursor = json!({"stack": []});
        for chunk in 0..MAX_CHUNKS {
            let reply = self
                .call(
                    "loadPageChunk",
                    json!({
                        "pageId": page.as_str(),
                        "limit": 100,
                        "cursor": cursor,
                        "chunkNumber": chunk,
                        "verticalColumns": false,
                    }),
                )
                .await?;
            merge_record_maps(&mut merged, reply.get("recordMap").unwrap_or(&Value::Null));
            cursor = reply.get("cursor").cloned().unwrap_or(json!({"stack": []}));
            let more = cursor
                .get("stack")
                .and_then(Value::as_array)
                .is_some_and(|stack| !stack.is_empty());
            if !more {
                break;
            }
        }
        if merged.get("block").and_then(|blocks| blocks.get(page.as_str())).is_none() {
            return Err(NotionError::NotFound);
        }
        Ok(merged)
    }

    /// Các hàng của một bảng dữ liệu công khai, theo một chế độ xem của nó.
    pub async fn query_collection(
        &self,
        collection: &NotionId,
        view: &NotionId,
        space: &NotionId,
        limit: usize,
    ) -> Result<Value, NotionError> {
        self.call(
            "queryCollection",
            json!({
                "collection": {"id": collection.as_str(), "spaceId": space.as_str()},
                "collectionView": {"id": view.as_str(), "spaceId": space.as_str()},
                "loader": {
                    "type": "reducer",
                    "reducers": {"collection_group_results": {"type": "results", "limit": limit}},
                    "searchQuery": "",
                    "userTimeZone": "Asia/Ho_Chi_Minh",
                },
            }),
        )
        .await
    }

    /// Trang giới thiệu một mẫu trong thư viện Notion; tìm trong đó link bản công khai của mẫu.
    pub async fn gallery_page_id(&self, slug: &str) -> Result<NotionId, NotionError> {
        let slug = gallery_slug(slug).ok_or(NotionError::NotFound)?;
        let response = self
            .http
            .get(format!("{NOTION_GALLERY}{slug}"))
            .send()
            .await
            .map_err(|error| NotionError::Unavailable(error.to_string()))?;
        let bytes = Self::read(response).await?;
        let html = String::from_utf8_lossy(&bytes);
        public_site_id(&html).ok_or(NotionError::NotFound)
    }
}

/// Mã trang của mẫu trong trang thư viện: giá trị `public_site_url` đầu tiên (trang mẫu nêu chính
/// nó trước các mẫu liên quan).
pub fn public_site_id(html: &str) -> Option<NotionId> {
    let marker = "\"public_site_url\":\"";
    let start = html.find(marker)? + marker.len();
    let url = &html[start..start + html[start..].find('"')?];
    page_id_in_path(url)
}

/// Lấy mã trang (32 chữ số hex cuối cùng) trong đường dẫn của một link Notion.
pub fn page_id_in_path(url: &str) -> Option<NotionId> {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    let last = path.trim_end_matches('/').rsplit('/').next().unwrap_or(path);
    let candidate = if last.len() >= 32 { &last[last.len() - 32..] } else { last };
    NotionId::parse(candidate).or_else(|| NotionId::parse(last))
}

/// Gộp `recordMap` của nhiều lần đọc (mỗi loại bản ghi là một bảng tra theo mã).
pub fn merge_record_maps(into: &mut Value, from: &Value) {
    let (Some(into), Some(from)) = (into.as_object_mut(), from.as_object()) else {
        return;
    };
    for (table, records) in from {
        let target = into.entry(table.clone()).or_insert_with(|| json!({}));
        if let (Some(target), Some(records)) = (target.as_object_mut(), records.as_object()) {
            for (id, record) in records {
                target.insert(id.clone(), record.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ma_trang_lay_tu_nhieu_dang_link() {
        let id = "3a194c5b-3e62-802d-b163-e204bba04ce6";
        for url in [
            "https://clear-scallop-742.notion.site/Team-Meetings-Workspace-3a194c5b3e62802db163e204bba04ce6",
            "https://clear-scallop-742.notion.site/Team-Meetings-Workspace-3a194c5b3e62802db163e204bba04ce6?pvs=4",
            "https://www.notion.so/acme/3a194c5b3e62802db163e204bba04ce6",
            "3a194c5b-3e62-802d-b163-e204bba04ce6",
        ] {
            assert_eq!(page_id_in_path(url).unwrap().as_str(), id, "{url}");
        }
        assert!(page_id_in_path("https://example.com/khong-co-ma").is_none());
    }

    #[test]
    fn ten_mau_chi_nhan_chu_thuong_so_va_gach_noi() {
        assert_eq!(gallery_slug("1-1-meeting-agenda"), Some("1-1-meeting-agenda"));
        assert!(gallery_slug("../admin").is_none());
        assert!(gallery_slug("a/b").is_none());
        assert!(gallery_slug("").is_none());
    }

    #[test]
    fn trang_thu_vien_lay_ma_cua_chinh_mau() {
        let html = r#"..."public_site_url":"https://x.notion.site/Mau-1e706a78579a8147be88e464388a2e3d","a":1 ... "public_site_url":"https://y.notion.site/Khac-17006a78579a8028957bdde5a9d84aaa""#;
        assert_eq!(public_site_id(html).unwrap().as_str(), "1e706a78-579a-8147-be88-e464388a2e3d");
    }
}
