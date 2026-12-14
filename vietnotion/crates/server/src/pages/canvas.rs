//! Khối bảng vẽ tự do: không gian vẽ vô tận mở toàn màn hình (nét tay, hình, mũi tên, chữ).
//!
//! Phần tử của bảng vẽ do trình vẽ ở trình duyệt sinh ra và nằm nguyên trong `props.scene`. Đây là dữ
//! liệu **từ máy khách** nên [`normalize`] là chỗ duy nhất quyết định cái gì được lưu:
//!
//! * chỉ nhận các kiểu phần tử vẽ được (hình, mũi tên, nét, chữ, khung); **ảnh, khung nhúng và iframe bị
//!   bỏ** — chúng sẽ tải nội dung từ nơi khác khi mở trang;
//! * liên kết gắn trên phần tử chỉ giữ nếu là `http(s)`, tránh `javascript:` trở thành liên kết bấm được;
//! * trần số phần tử và dung lượng, để một khối không kéo sập cả trang;
//! * bản xem trước phải là SVG (hiện qua thẻ `<img>`, không chạy script) và có trần dung lượng.

use serde_json::{json, Map, Value};

use crate::ApiError;

/// Kiểu phần tử được lưu.
pub const ALLOWED: &[&str] = &["rectangle", "diamond", "ellipse", "arrow", "line", "freedraw", "text", "frame"];

pub const MAX_ELEMENTS: usize = 5_000;
pub const MAX_SCENE_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_PREVIEW_BYTES: usize = 300 * 1024;
pub const MAX_CAPTION_CHARS: usize = 300;

fn safe_link(value: &Value) -> Value {
    match value.as_str().and_then(|raw| url::Url::parse(raw.trim()).ok()) {
        Some(url) if matches!(url.scheme(), "http" | "https") => json!(url.as_str()),
        _ => Value::Null,
    }
}

/// Chuẩn hoá thuộc tính khối bảng vẽ trên mọi đường ghi.
pub fn normalize(props: &mut Map<String, Value>) -> Result<(), ApiError> {
    // Phía giao diện giữ `scene` dạng chuỗi JSON (thuộc tính khối chỉ nhận giá trị đơn); cũng nhận mảng.
    let raw = match props.remove("scene") {
        None | Some(Value::Null) => Value::Array(Vec::new()),
        Some(Value::String(text)) if text.trim().is_empty() => Value::Array(Vec::new()),
        Some(Value::String(text)) => {
            if text.len() > MAX_SCENE_BYTES {
                return Err(ApiError::Rejected("Bảng vẽ quá lớn (tối đa 2 MB).".into()));
            }
            serde_json::from_str(&text).map_err(|_| ApiError::Rejected("Dữ liệu bảng vẽ không đọc được.".into()))?
        }
        Some(other) => other,
    };
    let Value::Array(items) = raw else {
        return Err(ApiError::Rejected("Bảng vẽ phải là một danh sách phần tử.".into()));
    };
    if items.len() > MAX_ELEMENTS {
        return Err(ApiError::Rejected(format!("Bảng vẽ nhiều hơn {MAX_ELEMENTS} phần tử.")));
    }
    let mut kept = Vec::with_capacity(items.len());
    let mut dropped = 0usize;
    for item in items {
        let Value::Object(mut element) = item else {
            return Err(ApiError::Rejected("Mỗi phần tử bảng vẽ phải là một đối tượng.".into()));
        };
        let kind = element.get("type").and_then(Value::as_str).unwrap_or("");
        if !ALLOWED.contains(&kind) {
            dropped += 1;
            continue;
        }
        if element.contains_key("link") {
            let link = safe_link(&element["link"]);
            element.insert("link".into(), link);
        }
        kept.push(Value::Object(element));
    }
    if serde_json::to_vec(&kept).map(|bytes| bytes.len()).unwrap_or(usize::MAX) > MAX_SCENE_BYTES {
        return Err(ApiError::Rejected("Bảng vẽ quá lớn (tối đa 2 MB).".into()));
    }
    props.insert("scene".into(), Value::Array(kept));
    if dropped > 0 {
        props.insert("dropped".into(), json!(dropped));
    } else {
        props.remove("dropped");
    }

    match props.get("preview").and_then(Value::as_str) {
        Some(svg) if svg.trim_start().starts_with("<svg") && svg.len() <= MAX_PREVIEW_BYTES => {}
        _ => {
            props.remove("preview");
        }
    }
    let caption = props.get("caption").and_then(Value::as_str).unwrap_or("").trim().chars().take(MAX_CAPTION_CHARS).collect::<String>();
    props.insert("caption".into(), json!(caption));
    super::handwriting::clamp_height(props, 120.0, 1_200.0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn props(value: Value) -> Map<String, Value> {
        value.as_object().cloned().unwrap()
    }

    #[test]
    fn drawable_elements_are_kept_and_loading_kinds_are_dropped() {
        let mut p = props(json!({"scene": serde_json::to_string(&json!([
            {"type": "rectangle", "id": "a"}, {"type": "freedraw", "id": "b"}, {"type": "text", "id": "c", "text": "xin chào"},
            {"type": "image", "id": "d"}, {"type": "embeddable", "id": "e", "link": "https://evil.example"}, {"type": "iframe", "id": "f"}
        ])).unwrap()}));
        normalize(&mut p).unwrap();
        let kinds: Vec<&str> = p["scene"].as_array().unwrap().iter().map(|e| e["type"].as_str().unwrap()).collect();
        assert_eq!(kinds, ["rectangle", "freedraw", "text"]);
        assert_eq!(p["dropped"], 3);
    }

    #[test]
    fn only_http_links_survive_on_elements() {
        let mut p = props(json!({"scene": [
            {"type": "rectangle", "link": "javascript:alert(1)"}, {"type": "rectangle", "link": "https://example.com/a"},
            {"type": "text", "link": "data:text/html,x"}, {"type": "text"}
        ]}));
        normalize(&mut p).unwrap();
        let scene = p["scene"].as_array().unwrap();
        assert!(scene[0]["link"].is_null());
        assert_eq!(scene[1]["link"], "https://example.com/a");
        assert!(scene[2]["link"].is_null());
        assert!(scene[3].get("link").is_none());
    }

    #[test]
    fn junk_and_oversized_scenes_are_refused() {
        for bad in [json!({"scene": "không phải json"}), json!({"scene": 5}), json!({"scene": [1, 2]}), json!({"scene": {"a": 1}})] {
            assert!(normalize(&mut props(bad.clone())).is_err(), "{bad}");
        }
        let many: Vec<Value> = (0..MAX_ELEMENTS + 1).map(|_| json!({"type": "line"})).collect();
        assert!(normalize(&mut props(json!({"scene": many}))).is_err());
        let big = json!({"scene": [{"type": "text", "text": "x".repeat(MAX_SCENE_BYTES + 10)}]});
        assert!(normalize(&mut props(big)).is_err());
    }

    #[test]
    fn preview_must_be_a_small_svg_and_caption_is_trimmed() {
        let mut p = props(json!({"scene": [], "preview": "<svg xmlns='x'></svg>", "caption": "  Sơ đồ  "}));
        normalize(&mut p).unwrap();
        assert!(p.contains_key("preview"));
        assert_eq!(p["caption"], "Sơ đồ");
        for bad in ["<script>alert(1)</script>", "<html></html>"] {
            let mut p = props(json!({"scene": [], "preview": bad}));
            normalize(&mut p).unwrap();
            assert!(!p.contains_key("preview"), "{bad}");
        }
        let mut p = props(json!({"preview": format!("<svg>{}</svg>", "a".repeat(MAX_PREVIEW_BYTES))}));
        normalize(&mut p).unwrap();
        assert!(!p.contains_key("preview"));
    }

    #[test]
    fn an_empty_scene_is_a_valid_blank_canvas() {
        let mut p = props(json!({"scene": ""}));
        normalize(&mut p).unwrap();
        assert_eq!(p["scene"], json!([]));
    }
}
