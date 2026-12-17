//! Kiểu cột và việc kiểm giá trị. Kiểm ở đây là nơi duy nhất quyết định một giá trị có
//! ghi được vào cột hay không, nên yêu cầu đến từ ngoài giao diện cũng bị chặn như nhau.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ColumnKind {
    Text,
    Number,
    Checkbox,
    Date,
    Select,
    /// Liên kết tới hàng của một bảng khác (lưu mảng mã hàng).
    Relation,
    /// Người phụ trách: mảng mã người dùng, mỗi người phải là thành viên của không gian chứa bảng.
    Person,
    /// Gom giá trị của các hàng liên kết; tính lúc đọc, không lưu.
    Rollup,
    /// Biểu thức trên các cột cùng hàng; tính lúc đọc, không lưu.
    Formula,
}

impl ColumnKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Number => "number",
            Self::Checkbox => "checkbox",
            Self::Date => "date",
            Self::Select => "select",
            Self::Relation => "relation",
            Self::Person => "person",
            Self::Rollup => "rollup",
            Self::Formula => "formula",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "text" => Some(Self::Text),
            "number" => Some(Self::Number),
            "checkbox" => Some(Self::Checkbox),
            "date" => Some(Self::Date),
            "select" => Some(Self::Select),
            "relation" => Some(Self::Relation),
            "person" => Some(Self::Person),
            "rollup" => Some(Self::Rollup),
            "formula" => Some(Self::Formula),
            _ => None,
        }
    }

    /// Cột so sánh và sắp xếp theo thứ tự chữ cái tiếng Việt.
    pub fn textual(self) -> bool {
        matches!(self, Self::Text | Self::Select)
    }

    /// Cột dùng được làm trường xếp nhóm (kanban, nhóm theo giá trị cột).
    pub fn groupable(self) -> bool {
        matches!(self, Self::Text | Self::Select | Self::Checkbox | Self::Person)
    }

    /// Cột tính lúc đọc, không có ô nào được ghi vào.
    pub fn computed(self) -> bool {
        matches!(self, Self::Rollup | Self::Formula)
    }

    /// Cột nhận bộ lọc và sắp xếp. Quan hệ và cột tính không có giá trị đơn để so sánh.
    pub fn filterable(self) -> bool {
        !matches!(self, Self::Relation | Self::Rollup | Self::Formula)
    }

    /// Cột có cấu hình hoặc ngữ nghĩa riêng nên chỉ chọn lúc thêm cột, không đổi kiểu qua lại.
    pub fn fixed(self) -> bool {
        self.computed() || matches!(self, Self::Relation | Self::Person)
    }

    /// Cột sắp xếp được: mảng người không có thứ tự tự nhiên.
    pub fn sortable(self) -> bool {
        self.filterable() && self != Self::Person
    }

    /// Giá trị đúng kiểu đã khai báo chưa. `null` không bao giờ tới đây: ô trống được
    /// xóa khỏi `db_cells` chứ không lưu thành `null`.
    pub fn accepts(self, value: &Value) -> bool {
        match self {
            Self::Text | Self::Select => value.is_string(),
            Self::Number => value.as_f64().is_some(),
            Self::Checkbox => value.is_boolean(),
            Self::Date => value.as_str().is_some_and(is_iso_date),
            // Mảng mã hàng, tối đa 200 hàng liên kết một ô.
            Self::Relation => value
                .as_array()
                .is_some_and(|ids| ids.len() <= 200 && ids.iter().all(|id| id.as_i64().is_some_and(|n| n > 0))),
            // Mảng mã người dùng, không trùng, tối đa 50 người một ô.
            Self::Person => value.as_array().is_some_and(|ids| {
                let mut seen = std::collections::HashSet::new();
                ids.len() <= 50
                    && ids.iter().all(|id| id.as_i64().is_some_and(|n| n > 0 && seen.insert(n)))
            }),
            // Cột tính không ghi được: mọi giá trị gửi lên đều bị từ chối.
            Self::Rollup | Self::Formula => false,
        }
    }

    /// Tên kiểu của giá trị nhận được, dùng trong thông báo từ chối.
    pub fn describe(value: &Value) -> &'static str {
        match value {
            Value::Null => "null",
            Value::Bool(_) => "boolean",
            Value::Number(_) => "number",
            Value::String(_) => "string",
            Value::Array(_) => "array",
            Value::Object(_) => "object",
        }
    }

    /// Chuyển một giá trị sẵn có sang kiểu này, `None` khi không chuyển được.
    pub fn convert(self, value: &Value) -> Option<Value> {
        if self.accepts(value) {
            return Some(value.clone());
        }
        match self {
            Self::Text | Self::Select => match value {
                Value::Number(number) => Some(Value::String(number.to_string())),
                Value::Bool(flag) => Some(Value::String(flag.to_string())),
                _ => None,
            },
            Self::Number => value
                .as_str()?
                .trim()
                .replace(',', "")
                .parse::<f64>()
                .ok()
                .and_then(serde_json::Number::from_f64)
                .map(Value::Number),
            Self::Checkbox => match value.as_str()?.trim().to_lowercase().as_str() {
                "true" | "co" | "có" | "1" => Some(Value::Bool(true)),
                "false" | "khong" | "không" | "0" => Some(Value::Bool(false)),
                _ => None,
            },
            Self::Date | Self::Relation | Self::Person | Self::Rollup | Self::Formula => None,
        }
    }
}

/// Ngày theo dạng `YYYY-MM-DD`, kiểm luôn số ngày của tháng.
fn is_iso_date(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return false;
    }
    let number = |range: std::ops::Range<usize>| {
        text.get(range)
            .filter(|part| part.bytes().all(|byte| byte.is_ascii_digit()))
            .and_then(|part| part.parse::<u32>().ok())
    };
    let (Some(year), Some(month), Some(day)) = (number(0..4), number(5..7), number(8..10)) else {
        return false;
    };
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days).contains(&day)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn number_column_rejects_text_and_booleans() {
        assert!(ColumnKind::Number.accepts(&json!(12.5)));
        assert!(!ColumnKind::Number.accepts(&json!("12")));
        assert!(!ColumnKind::Number.accepts(&json!(true)));
    }

    #[test]
    fn date_column_checks_the_calendar() {
        assert!(ColumnKind::Date.accepts(&json!("2026-02-28")));
        assert!(!ColumnKind::Date.accepts(&json!("2026-02-30")));
        assert!(!ColumnKind::Date.accepts(&json!("2026-2-8")));
    }

    #[test]
    fn person_column_takes_distinct_positive_user_ids() {
        assert!(ColumnKind::Person.accepts(&json!([3, 7])));
        assert!(ColumnKind::Person.accepts(&json!([])));
        assert!(!ColumnKind::Person.accepts(&json!([3, 3])));
        assert!(!ColumnKind::Person.accepts(&json!([0])));
        assert!(!ColumnKind::Person.accepts(&json!(["An"])));
        assert!(!ColumnKind::Person.accepts(&json!(3)));
        assert!(ColumnKind::Person.groupable() && ColumnKind::Person.filterable() && !ColumnKind::Person.sortable());
    }

    #[test]
    fn text_to_number_conversion_reports_what_it_cannot_carry_over() {
        assert_eq!(ColumnKind::Number.convert(&json!("7")), Some(json!(7.0)));
        assert_eq!(ColumnKind::Number.convert(&json!("bảy")), None);
    }
}
