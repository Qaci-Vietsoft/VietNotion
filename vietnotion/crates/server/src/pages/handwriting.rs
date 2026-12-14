//! Khối viết tay: lưu theo **nét**, không lưu ảnh.
//!
//! Mỗi nét là một dãy điểm kèm công cụ, màu và độ dày. Nhờ vậy tẩy được đúng một nét đã vẽ,
//! và mở trang trên máy khác thì mọi nét hiện lại đúng chỗ, đúng màu, đúng độ dày — việc một
//! ảnh PNG không làm được.
//!
//! Hàm [`normalize`] ở đây là chỗ duy nhất quyết định hình dạng dữ liệu nét, nên một khối
//! viết tay hỏng không bao giờ vào được cơ sở dữ liệu.

use serde_json::{json, Map, Value};

use crate::ApiError;

/// Hai công cụ vẽ của đặc tả. Bút dạ quang hiện mờ **phía sau** chữ đã có, nên máy khách cần
/// biết nét thuộc loại nào chứ không chỉ biết màu.
pub const TOOLS: &[&str] = &["pen", "highlighter"];

/// Độ dày cho phép, tính bằng điểm ảnh CSS.
pub const MIN_WIDTH: f64 = 0.5;
pub const MAX_WIDTH: f64 = 48.0;

/// Chiều cao khung (điểm ảnh CSS) mà người dùng kéo được.
pub const MIN_HEIGHT: f64 = 120.0;
pub const MAX_HEIGHT: f64 = 2_400.0;

/// Giữ `height` trong khoảng cho phép; giá trị không phải số thì bỏ (khung dùng chiều cao mặc định).
pub fn clamp_height(props: &mut Map<String, Value>, min: f64, max: f64) {
    match props.get("height").and_then(Value::as_f64) {
        Some(value) if value.is_finite() => {
            // Số nguyên: chiều cao điểm ảnh không cần phần thập phân.
            props.insert("height".into(), json!(value.clamp(min, max).round() as i64));
        }
        _ => {
            props.remove("height");
        }
    }
}

/// Trần kích thước một khối: đủ cho một trang chép tay, đủ chặt để một khối không kéo sập
/// cả trang khi có ai đó gửi lên dữ liệu rác.
pub const MAX_STROKES: usize = 2_000;
pub const MAX_POINTS_PER_STROKE: usize = 20_000;

/// Chuẩn hóa thuộc tính của khối viết tay.
///
/// Chấp nhận đúng những gì vẽ lại được, và chỉ thế: nét lạ, màu lạ, điểm không phải số đều bị
/// từ chối kèm lý do thay vì lưu im lặng rồi vẽ sai ở máy khác.
pub fn normalize(props: &mut Map<String, Value>) -> Result<(), ApiError> {
    clamp_height(props, MIN_HEIGHT, MAX_HEIGHT);
    let raw = props.remove("strokes").unwrap_or(Value::Null);
    let strokes = match raw {
        Value::Null => Vec::new(),
        Value::Array(items) => items,
        _ => {
            return Err(ApiError::Rejected(
                "Nét viết tay phải là một danh sách".into(),
            ))
        }
    };
    if strokes.len() > MAX_STROKES {
        return Err(ApiError::Rejected(format!(
            "Khối viết tay nhiều hơn {MAX_STROKES} nét"
        )));
    }
    let cleaned: Vec<Value> = strokes
        .iter()
        .map(normalize_stroke)
        .collect::<Result<_, _>>()?;
    props.insert("strokes".into(), Value::Array(cleaned));
    Ok(())
}

fn normalize_stroke(stroke: &Value) -> Result<Value, ApiError> {
    let Some(stroke) = stroke.as_object() else {
        return Err(ApiError::Rejected("Mỗi nét phải là một đối tượng".into()));
    };
    let tool = stroke.get("tool").and_then(Value::as_str).unwrap_or("pen");
    if !TOOLS.contains(&tool) {
        return Err(ApiError::Rejected(format!(
            "Công cụ vẽ không được hỗ trợ: {tool}"
        )));
    }
    let color = stroke
        .get("color")
        .and_then(Value::as_str)
        .unwrap_or("#1f2937");
    if !is_hex_color(color) {
        return Err(ApiError::Rejected(format!("Màu nét không hợp lệ: {color}")));
    }
    let width = stroke
        .get("width")
        .and_then(Value::as_f64)
        .unwrap_or(2.0)
        .clamp(MIN_WIDTH, MAX_WIDTH);

    let points = stroke
        .get("points")
        .and_then(Value::as_array)
        .ok_or_else(|| ApiError::Rejected("Nét phải có danh sách điểm".into()))?;
    if points.is_empty() {
        return Err(ApiError::Rejected("Nét không có điểm nào".into()));
    }
    if points.len() > MAX_POINTS_PER_STROKE {
        return Err(ApiError::Rejected(format!(
            "Một nét nhiều hơn {MAX_POINTS_PER_STROKE} điểm"
        )));
    }
    let cleaned: Vec<Value> = points
        .iter()
        .map(|point| {
            let pair = point
                .as_array()
                .filter(|pair| pair.len() == 2)
                .ok_or_else(|| ApiError::Rejected("Mỗi điểm phải là cặp [x, y]".into()))?;
            let x = coordinate(&pair[0])?;
            let y = coordinate(&pair[1])?;
            Ok(json!([x, y]))
        })
        .collect::<Result<_, ApiError>>()?;

    Ok(json!({
        "tool": tool,
        "color": color.to_ascii_lowercase(),
        "width": width,
        "points": cleaned,
    }))
}

/// Tọa độ phải là số hữu hạn: `NaN` hay vô cực sẽ thành một nét không vẽ lại được.
fn coordinate(value: &Value) -> Result<f64, ApiError> {
    value
        .as_f64()
        .filter(|number| number.is_finite())
        .ok_or_else(|| ApiError::Rejected("Tọa độ điểm phải là số".into()))
}

fn is_hex_color(color: &str) -> bool {
    let Some(digits) = color.strip_prefix('#') else {
        return false;
    };
    matches!(digits.len(), 6 | 8) && digits.chars().all(|c| c.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn props_from(value: Value) -> Map<String, Value> {
        value.as_object().cloned().unwrap()
    }

    #[test]
    fn height_is_clamped_and_junk_is_dropped() {
        for (given, expected) in [(json!(50), Some(120.0)), (json!(99999), Some(2400.0)), (json!(333.4), Some(333.0))] {
            let mut props = Map::new();
            props.insert("height".into(), given);
            normalize(&mut props).unwrap();
            assert_eq!(props.get("height").and_then(Value::as_f64), expected);
        }
        let mut props = Map::new();
        props.insert("height".into(), json!("cao"));
        normalize(&mut props).unwrap();
        assert!(props.get("height").is_none());
    }

    #[test]
    fn a_stroke_keeps_its_points_colour_and_width() {
        let mut props = props_from(json!({
            "strokes": [
                {"tool": "pen", "color": "#1F2937", "width": 2.5,
                 "points": [[10.0, 12.5], [11.0, 13.0]]}
            ]
        }));
        normalize(&mut props).unwrap();
        let stroke = &props["strokes"][0];
        assert_eq!(stroke["tool"], "pen");
        assert_eq!(stroke["color"], "#1f2937");
        assert_eq!(stroke["width"], 2.5);
        assert_eq!(stroke["points"], json!([[10.0, 12.5], [11.0, 13.0]]));
    }

    #[test]
    fn a_stroke_that_cannot_be_drawn_again_is_refused() {
        for broken in [
            json!({"strokes": [{"tool": "spray", "points": [[0, 0]]}]}),
            json!({"strokes": [{"tool": "pen", "color": "đỏ", "points": [[0, 0]]}]}),
            json!({"strokes": [{"tool": "pen", "points": []}]}),
            json!({"strokes": [{"tool": "pen", "points": [[0]]}]}),
            json!({"strokes": [{"tool": "pen", "points": [["x", 0]]}]}),
            json!({"strokes": "một nét"}),
        ] {
            let mut props = props_from(broken.clone());
            assert!(normalize(&mut props).is_err(), "{broken}");
        }
    }

    #[test]
    fn width_is_held_inside_the_range_that_can_be_drawn() {
        let mut props = props_from(json!({
            "strokes": [{"tool": "highlighter", "width": 9_000.0, "points": [[0, 0]]}]
        }));
        normalize(&mut props).unwrap();
        assert_eq!(props["strokes"][0]["width"], MAX_WIDTH);
    }
}
