//! Truy vấn hàng cho một chế độ xem: lọc, sắp xếp, nhóm và phân trang theo con trỏ.
//!
//! Quyền xem nằm ngay trong mệnh đề `WHERE` của mọi truy vấn ở đây, kể cả truy vấn đếm,
//! nên một hàng ngoài quyền không lọt ra và cũng không được tính vào tổng số.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::PgConnection;

use super::filter::{Column, Columns, Filter};
use super::kind::ColumnKind;
use super::sql::{Bind, Builder};
use super::DbError;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sort {
    pub column: i64,
    #[serde(default)]
    pub descending: bool,
}

pub const MAX_SORTS: usize = 4;
pub const MAX_LIMIT: i64 = 200;

/// Vị trí đã duyệt tới: khóa sắp xếp của hàng cuối trang trước cộng khóa chính của nó.
///
/// Không dùng OFFSET: với OFFSET, một hàng thêm vào trước vị trí đang duyệt sẽ đẩy mọi
/// hàng sau xuống một bậc và trang kế lặp lại hàng cuối của trang trước.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Cursor {
    #[serde(rename = "k")]
    pub keys: Vec<Option<String>>,
    #[serde(rename = "r")]
    pub row: i64,
    /// Vị trí do người dùng đặt của hàng cuối — khóa xếp ngay trước khóa chính.
    #[serde(rename = "p", default)]
    pub position: Option<f64>,
}

impl Cursor {
    pub fn encode(&self) -> String {
        let json = serde_json::to_vec(self).unwrap_or_default();
        json.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    pub fn decode(token: &str) -> Result<Self, DbError> {
        let invalid = || DbError::invalid(json!({"error": "bad_cursor"}));
        if !token.len().is_multiple_of(2) {
            return Err(invalid());
        }
        let mut bytes = Vec::with_capacity(token.len() / 2);
        for pair in token.as_bytes().chunks(2) {
            let text = std::str::from_utf8(pair).map_err(|_| invalid())?;
            bytes.push(u8::from_str_radix(text, 16).map_err(|_| invalid())?);
        }
        serde_json::from_slice(&bytes).map_err(|_| invalid())
    }
}

pub struct RowQuery<'a> {
    pub table: i64,
    pub user: i64,
    pub columns: &'a Columns,
    pub filter: Option<&'a Filter>,
    pub sorts: &'a [Sort],
    pub limit: i64,
    pub cursor: Option<&'a Cursor>,
}

/// Biểu thức khóa sắp xếp và cách ép giá trị con trỏ về cùng kiểu.
fn key_expression(alias: &str, kind: ColumnKind) -> (String, &'static str) {
    let raw = format!("({alias}.value #>> '{{}}')");
    match kind {
        ColumnKind::Number => (format!("{raw}::numeric"), "::numeric"),
        ColumnKind::Date => (format!("{raw}::date"), "::date"),
        // Chữ, lựa chọn và đánh dấu đều so theo thứ tự chữ cái tiếng Việt.
        _ => (
            format!("{raw} COLLATE vn_vietnamese"),
            "::text COLLATE vn_vietnamese",
        ),
    }
}

impl<'a> RowQuery<'a> {
    fn sort_columns(&self) -> Result<Vec<Column>, DbError> {
        if self.sorts.len() > MAX_SORTS {
            return Err(DbError::invalid(
                json!({"error": "too_many_sorts", "limit": MAX_SORTS}),
            ));
        }
        self.sorts
            .iter()
            .map(|sort| {
                let column = self.columns.get(&sort.column).copied().ok_or_else(|| {
                    DbError::invalid(json!({"error": "unknown_column", "column_id": sort.column}))
                })?;
                if !column.kind.sortable() {
                    return Err(DbError::invalid(json!({
                        "error": "column_not_sortable",
                        "column_id": column.id,
                        "column_kind": column.kind.as_str(),
                    })));
                }
                Ok(column)
            })
            .collect()
    }

    /// `FROM` và `WHERE` dùng chung cho đếm, lấy trang và xếp nhóm.
    fn scope(&self, builder: &mut Builder, sort_joins: bool) -> Result<(String, String), DbError> {
        let table = builder.int(self.table);
        let user = builder.int(self.user);
        let mut from = "db_rows r JOIN pages p ON p.id = r.page_id".to_string();
        if sort_joins {
            for (index, column) in self.sort_columns()?.into_iter().enumerate() {
                let id = builder.int(column.id);
                from.push_str(&format!(
                    " LEFT JOIN db_cells s{index} ON s{index}.row_id = r.page_id \
                     AND s{index}.column_id = {id}"
                ));
            }
        }
        let mut clauses = vec![
            format!("r.table_id = {table}"),
            // Thùng rác của hàng là thùng rác của trang: một nguồn sự thật duy nhất.
            "p.deleted_at IS NULL".to_string(),
            format!("effective_role(r.page_id, {user}) IS NOT NULL"),
        ];
        if let Some(filter) = self.filter {
            clauses.push(filter.to_sql(builder, self.columns, self.user, 0)?);
        }
        Ok((from, clauses.join(" AND ")))
    }

    fn order_by(&self, sorts: &[Column]) -> String {
        let mut parts = Vec::new();
        for (index, column) in sorts.iter().enumerate() {
            let (key, _) = key_expression(&format!("s{index}"), column.kind);
            let direction = if self.sorts[index].descending {
                "DESC"
            } else {
                "ASC"
            };
            // Ô trống luôn xếp cuối, không đổi khi đảo chiều sắp xếp.
            parts.push(format!("(s{index}.value IS NULL) ASC"));
            parts.push(format!("{key} {direction}"));
        }
        // Không sắp theo cột nào thì theo thứ tự người dùng đặt (chèn trên/dưới, kéo đổi chỗ).
        parts.push("r.position ASC".to_string());
        parts.push("r.page_id ASC".to_string());
        parts.join(", ")
    }

    /// Mệnh đề "đứng sau vị trí con trỏ", so sánh từ điển trên các khóa sắp xếp rồi
    /// tới khóa chính, nên không hàng nào bị lặp hay bỏ sót khi dữ liệu đổi giữa hai trang.
    fn after_cursor(
        &self,
        builder: &mut Builder,
        sorts: &[Column],
        cursor: &Cursor,
    ) -> Result<String, DbError> {
        if cursor.keys.len() != sorts.len() {
            return Err(DbError::invalid(json!({"error": "bad_cursor"})));
        }
        let row = builder.int(cursor.row);
        let mut clause = match cursor.position {
            Some(position) => {
                let at = builder.bind(Bind::MaybeText(Some(format!("{position:?}"))));
                format!(
                    "(r.position > ({at}::float8) OR (r.position = ({at}::float8) AND r.page_id > {row}))"
                )
            }
            None => format!("r.page_id > {row}"),
        };
        for (index, column) in sorts.iter().enumerate().rev() {
            let (key, cast) = key_expression(&format!("s{index}"), column.kind);
            let value = builder.bind(Bind::MaybeText(cursor.keys[index].clone()));
            let bound = format!("({value}{cast})");
            let empty = format!("(s{index}.value IS NULL)");
            let was_empty = format!("({value}::text IS NULL)");
            let operator = if self.sorts[index].descending {
                "<"
            } else {
                ">"
            };
            clause = format!(
                "({empty} > {was_empty} \
                 OR ({empty} = {was_empty} AND {key} {operator} {bound}) \
                 OR ({empty} = {was_empty} AND {key} IS NOT DISTINCT FROM {bound} AND {clause}))"
            );
        }
        Ok(clause)
    }

    /// Tổng số hàng khớp bộ lọc mà người dùng được xem.
    pub async fn count(&self, db: &mut PgConnection) -> Result<i64, DbError> {
        let mut builder = Builder::new();
        let (from, where_clause) = self.scope(&mut builder, false)?;
        builder.push(&format!("SELECT count(*) FROM {from} WHERE {where_clause}"));
        Ok(builder.scalar::<i64>().fetch_one(db).await?)
    }

    /// Một trang kết quả kèm con trỏ cho trang kế.
    pub async fn page(
        &self,
        db: &mut PgConnection,
    ) -> Result<(Vec<Value>, Option<String>), DbError> {
        let limit = self.limit.clamp(1, MAX_LIMIT);
        let sorts = self.sort_columns()?;
        let mut builder = Builder::new();
        let (from, mut where_clause) = self.scope(&mut builder, true)?;
        if let Some(cursor) = self.cursor {
            let after = self.after_cursor(&mut builder, &sorts, cursor)?;
            where_clause = format!("{where_clause} AND {after}");
        }
        let keys = (0..sorts.len())
            .map(|index| format!("s{index}.value #>> '{{}}'"))
            .collect::<Vec<_>>()
            .join(", ");
        let cap = builder.int(limit + 1);
        builder.push(&format!(
            "SELECT jsonb_build_object(
                 'id', r.page_id,
                 'title', p.title,
                 'cells', COALESCE((SELECT jsonb_object_agg(dc.column_id::text, dc.value)
                     FROM db_cells dc WHERE dc.row_id = r.page_id), '{{}}'::jsonb),
                 'cursor_keys', jsonb_build_array({keys}),
                 'cursor_position', r.position)
             FROM {from} WHERE {where_clause} ORDER BY {order} LIMIT {cap}",
            order = self.order_by(&sorts),
        ));
        let mut rows: Vec<Value> = builder.scalar::<Value>().fetch_all(db).await?;
        let more = rows.len() as i64 > limit;
        rows.truncate(limit as usize);
        let next = more.then(|| rows.last()).flatten().map(|row| {
            let keys = row["cursor_keys"]
                .as_array()
                .map(|items| {
                    items
                        .iter()
                        .map(|item| item.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            Cursor {
                keys,
                row: row["id"].as_i64().unwrap_or_default(),
                position: row["cursor_position"].as_f64(),
            }
            .encode()
        });
        for row in &mut rows {
            if let Some(object) = row.as_object_mut() {
                object.remove("cursor_keys");
                object.remove("cursor_position");
            }
        }
        Ok((rows, next))
    }

    /// Các nhóm theo giá trị một cột, kèm số hàng. Hàng không có giá trị nằm trong nhóm
    /// riêng mang `value = null`, xếp cuối.
    pub async fn groups(
        &self,
        db: &mut PgConnection,
        group_by: Column,
    ) -> Result<Vec<Value>, DbError> {
        let mut builder = Builder::new();
        let (from, where_clause) = self.scope(&mut builder, false)?;
        let column = builder.int(group_by.id);
        if group_by.kind == ColumnKind::Person {
            // Một hàng có nhiều người thì xuất hiện ở nhóm của từng người; không ai thì vào nhóm trống.
            builder.push(&format!(
                "SELECT jsonb_build_object('value', g, 'count', n) FROM (
                     SELECT u.k AS g, count(*) AS n FROM (
                         SELECT (SELECT dc.value FROM db_cells dc
                                 WHERE dc.row_id = r.page_id AND dc.column_id = {column}) AS v
                         FROM {from} WHERE {where_clause}
                     ) keys
                     LEFT JOIN LATERAL jsonb_array_elements(
                         CASE WHEN jsonb_typeof(keys.v) = 'array' THEN keys.v ELSE '[]'::jsonb END
                     ) AS u(k) ON true
                     GROUP BY 1
                 ) grouped ORDER BY (g IS NULL) ASC, g ASC"
            ));
            return Ok(builder.scalar::<Value>().fetch_all(db).await?);
        }
        builder.push(&format!(
            "SELECT jsonb_build_object('value', to_jsonb(g), 'count', n) FROM (
                 SELECT (k COLLATE vn_vietnamese) AS g, count(*) AS n FROM (
                     SELECT (SELECT dc.value #>> '{{}}' FROM db_cells dc
                             WHERE dc.row_id = r.page_id AND dc.column_id = {column}) AS k
                     FROM {from} WHERE {where_clause}
                 ) keys GROUP BY 1
             ) grouped ORDER BY (g IS NULL) ASC, g ASC"
        ));
        Ok(builder.scalar::<Value>().fetch_all(db).await?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cursor_survives_a_round_trip_through_its_token() {
        let cursor = Cursor {
            keys: vec![Some("Ân".to_string()), None],
            row: 42,
            position: Some(12.5),
        };
        let decoded = Cursor::decode(&cursor.encode()).unwrap();
        assert_eq!(decoded.keys, cursor.keys);
        assert_eq!(decoded.row, 42);
        assert_eq!(decoded.position, Some(12.5));
        // Con trỏ phát ra trước khi có vị trí hàng vẫn đọc được.
        let old = Cursor {
            keys: vec![],
            row: 7,
            position: None,
        }
        .encode();
        assert_eq!(Cursor::decode(&old).unwrap().position, None);
    }

    #[test]
    fn a_damaged_cursor_token_is_refused() {
        assert!(Cursor::decode("zz").is_err());
        assert!(Cursor::decode("abc").is_err());
    }
}
