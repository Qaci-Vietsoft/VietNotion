//! Biểu thức lọc: AND/OR lồng nhau, dịch sang SQL có tham số.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::kind::ColumnKind;
use super::sql::{Bind, Builder};
use super::DbError;

/// Một cột đã biết của bảng, dùng để kiểm điều kiện lọc trước khi dựng SQL.
#[derive(Clone, Copy, Debug)]
pub struct Column {
    pub id: i64,
    pub kind: ColumnKind,
}

pub type Columns = HashMap<i64, Column>;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Filter {
    All { all: Vec<Filter> },
    Any { any: Vec<Filter> },
    Not { not: Box<Filter> },
    Leaf(Condition),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Condition {
    pub column: i64,
    pub op: Op,
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub value: Value,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Op {
    Eq,
    Ne,
    Contains,
    Gt,
    Gte,
    Lt,
    Lte,
    IsEmpty,
    IsNotEmpty,
}

impl Op {
    fn comparison(self) -> Option<&'static str> {
        match self {
            Self::Gt => Some(">"),
            Self::Gte => Some(">="),
            Self::Lt => Some("<"),
            Self::Lte => Some("<="),
            _ => None,
        }
    }
}

/// Giá trị đặc biệt của bộ lọc cột Người: người đang xem.
pub const ME: &str = "me";

/// Giới hạn độ sâu để một biểu thức lồng quá sâu không dựng ra câu lệnh khổng lồ.
const MAX_DEPTH: usize = 16;

impl Filter {
    /// Dịch biểu thức thành một mệnh đề boolean trên hàng có bí danh `r`.
    pub fn to_sql(
        &self,
        builder: &mut Builder,
        columns: &Columns,
        user: i64,
        depth: usize,
    ) -> Result<String, DbError> {
        if depth > MAX_DEPTH {
            return Err(DbError::invalid(json!({"error": "filter_too_deep"})));
        }
        match self {
            Self::All { all } => Ok(join(builder, columns, user, all, "AND", "true", depth)?),
            Self::Any { any } => Ok(join(builder, columns, user, any, "OR", "false", depth)?),
            Self::Not { not } => {
                let inner = not.to_sql(builder, columns, user, depth + 1)?;
                Ok(format!("(NOT {inner})"))
            }
            Self::Leaf(condition) => condition.to_sql(builder, columns, user),
        }
    }
}

fn join(
    builder: &mut Builder,
    columns: &Columns,
    user: i64,
    parts: &[Filter],
    operator: &str,
    empty: &str,
    depth: usize,
) -> Result<String, DbError> {
    if parts.is_empty() {
        return Ok(empty.to_string());
    }
    let mut pieces = Vec::with_capacity(parts.len());
    for part in parts {
        pieces.push(part.to_sql(builder, columns, user, depth + 1)?);
    }
    Ok(format!("({})", pieces.join(&format!(" {operator} "))))
}

impl Filter {
    /// Mã các cột mà bộ lọc nhắc tới (để kiểm khi lưu chế độ xem, không đợi tới lúc đọc hàng).
    pub fn column_ids(&self) -> Vec<i64> {
        match self {
            Filter::All { all } => all.iter().flat_map(Filter::column_ids).collect(),
            Filter::Any { any } => any.iter().flat_map(Filter::column_ids).collect(),
            Filter::Not { not } => not.column_ids(),
            Filter::Leaf(condition) => vec![condition.column],
        }
    }
}

impl Condition {
    fn to_sql(&self, builder: &mut Builder, columns: &Columns, user: i64) -> Result<String, DbError> {
        let column = columns.get(&self.column).copied().ok_or_else(|| {
            DbError::invalid(json!({"error": "unknown_column", "column_id": self.column}))
        })?;
        if !column.kind.filterable() {
            return Err(DbError::invalid(json!({
                "error": "column_not_filterable",
                "column_id": column.id,
                "column_kind": column.kind.as_str(),
            })));
        }
        let id = builder.int(column.id);
        let exists = |predicate: &str| {
            format!(
                "EXISTS (SELECT 1 FROM db_cells dc WHERE dc.row_id = r.page_id \
                 AND dc.column_id = {id}{predicate})"
            )
        };
        match self.op {
            Op::IsEmpty => return Ok(format!("(NOT {})", exists(""))),
            Op::IsNotEmpty => return Ok(exists("")),
            _ => {}
        }
        let predicate = self.predicate(builder, column, user)?;
        // `ne` đúng cả với ô trống: không có giá trị thì không bằng giá trị nào.
        if self.op == Op::Ne {
            return Ok(format!("(NOT {})", exists(&format!(" AND {predicate}"))));
        }
        Ok(exists(&format!(" AND {predicate}")))
    }

    /// Mệnh đề so sánh trên `dc.value` của một ô đang có giá trị.
    fn predicate(&self, builder: &mut Builder, column: Column, user: i64) -> Result<String, DbError> {
        let unsupported = || {
            DbError::invalid(json!({
                "error": "unsupported_operator",
                "column_id": column.id,
                "column_kind": column.kind.as_str(),
                "op": self.op,
            }))
        };
        let wrong_type = || {
            DbError::invalid(json!({
                "error": "wrong_filter_value",
                "column_id": column.id,
                "expected": column.kind.as_str(),
                "got": ColumnKind::describe(&self.value),
            }))
        };
        if column.kind.textual() {
            let text = self.value.as_str().ok_or_else(wrong_type)?;
            let placeholder = builder.text(text);
            return Ok(match self.op {
                Op::Eq | Op::Ne => {
                    format!("(dc.value #>> '{{}}') COLLATE vn_vietnamese = {placeholder}")
                }
                // Chứa chuỗi: chuẩn hóa NFC hai bên để hai cách viết Unicode khớp nhau.
                Op::Contains => format!(
                    "strpos(lower(normalize(dc.value #>> '{{}}', NFC)), \
                     lower(normalize({placeholder}, NFC))) > 0"
                ),
                _ => {
                    let operator = self.op.comparison().ok_or_else(unsupported)?;
                    format!("(dc.value #>> '{{}}') COLLATE vn_vietnamese {operator} {placeholder}")
                }
            });
        }
        match column.kind {
            ColumnKind::Number => {
                let number = self.value.as_f64().ok_or_else(wrong_type)?;
                let placeholder = builder.text(number.to_string());
                let operator = match self.op {
                    Op::Eq | Op::Ne => "=",
                    other => other.comparison().ok_or_else(unsupported)?,
                };
                Ok(format!(
                    "jsonb_typeof(dc.value) = 'number' \
                     AND (dc.value #>> '{{}}')::numeric {operator} ({placeholder})::numeric"
                ))
            }
            ColumnKind::Date => {
                let text = self.value.as_str().ok_or_else(wrong_type)?;
                if !ColumnKind::Date.accepts(&self.value) {
                    return Err(wrong_type());
                }
                let placeholder = builder.text(text);
                let operator = match self.op {
                    Op::Eq | Op::Ne => "=",
                    other => other.comparison().ok_or_else(unsupported)?,
                };
                Ok(format!(
                    "jsonb_typeof(dc.value) = 'string' \
                     AND (dc.value #>> '{{}}')::date {operator} ({placeholder})::date"
                ))
            }
            ColumnKind::Checkbox => {
                if !matches!(self.op, Op::Eq | Op::Ne) {
                    return Err(unsupported());
                }
                let flag = self.value.as_bool().ok_or_else(wrong_type)?;
                let placeholder = builder.bind(Bind::Json(Value::Bool(flag)));
                Ok(format!("dc.value = {placeholder}"))
            }
            ColumnKind::Person => {
                if !matches!(self.op, Op::Eq | Op::Ne | Op::Contains) {
                    return Err(unsupported());
                }
                // `"me"` là người đang xem: bộ lọc lưu chung cho cả nhóm nên không thể ghi sẵn mã người.
                let who = match &self.value {
                    Value::String(text) if text == ME => user,
                    other => other.as_i64().filter(|id| *id > 0).ok_or_else(wrong_type)?,
                };
                let placeholder = builder.bind(Bind::Json(json!([who])));
                Ok(format!("jsonb_typeof(dc.value) = 'array' AND dc.value @> {placeholder}"))
            }
            ColumnKind::Text | ColumnKind::Select => unreachable!("đã xử lý ở nhánh textual"),
            // Đã chặn ở đầu hàm bằng `filterable()`.
            ColumnKind::Relation | ColumnKind::Rollup | ColumnKind::Formula => unreachable!("không lọc được"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn columns() -> Columns {
        [
            (
                1,
                Column {
                    id: 1,
                    kind: ColumnKind::Select,
                },
            ),
            (
                2,
                Column {
                    id: 2,
                    kind: ColumnKind::Text,
                },
            ),
        ]
        .into_iter()
        .collect()
    }

    #[test]
    fn nested_and_or_keeps_the_grouping_of_the_expression() {
        let filter: Filter = serde_json::from_value(json!({
            "all": [
                {"column": 1, "op": "eq", "value": "Đang làm"},
                {"any": [
                    {"column": 2, "op": "eq", "value": "An"},
                    {"column": 1, "op": "eq", "value": "Gấp"},
                ]},
            ]
        }))
        .unwrap();
        let mut builder = Builder::new();
        let clause = filter.to_sql(&mut builder, &columns(), 1, 0).unwrap();
        assert!(clause.starts_with('('));
        assert!(clause.contains(" AND ("));
        assert!(clause.contains(" OR "));
        assert_eq!(builder.binds().len(), 6);
    }

    #[test]
    fn a_condition_on_an_unknown_column_is_refused() {
        let filter: Filter =
            serde_json::from_value(json!({"column": 99, "op": "eq", "value": "x"})).unwrap();
        let mut builder = Builder::new();
        assert!(filter.to_sql(&mut builder, &columns(), 1, 0).is_err());
    }
}
