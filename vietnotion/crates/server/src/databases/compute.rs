//! Cột quan hệ, tổng hợp và công thức (NOT-07.2).
//!
//! Quan hệ là dữ liệu thật (mảng mã hàng trong `db_cells`). Tổng hợp và công thức **không lưu**:
//! chúng được tính lúc đọc từ dữ liệu hiện có, nên không bao giờ lệch so với nguồn.
//!
//! Điều phải giữ: **quyền**. Một hàng liên kết chỉ hiện (tên) và chỉ được tính vào tổng hợp khi
//! người đang đọc xem được trang của hàng đó (`effective_role`). Nếu không, tổng hợp sẽ lộ số liệu
//! của trang mà người đọc không có quyền xem.

use std::collections::{HashMap, HashSet};

use serde_json::{json, Map, Value as Json};
use sqlx::PgConnection;

use super::{
    formula::{self, Value},
    kind::ColumnKind,
    ColumnRow, DbError,
};

const ROLLUP_FNS: &[&str] = &["count", "sum", "avg", "min", "max"];

fn invalid(error: &str, extra: Json) -> DbError {
    let mut detail = json!({ "error": error });
    if let (Some(target), Some(extra)) = (detail.as_object_mut(), extra.as_object()) {
        target.extend(extra.clone());
    }
    DbError::invalid(detail)
}

/// Kiểm và chuẩn hoá cấu hình của một cột mới (hoặc cấu hình mới của cột sẵn có).
pub(super) async fn validate_config(
    db: &mut PgConnection,
    table: i64,
    user: i64,
    kind: ColumnKind,
    config: &Json,
    others: &[ColumnRow],
) -> Result<Json, DbError> {
    let empty = Json::Object(Map::new());
    let config = if config.is_null() { &empty } else { config };
    match kind {
        ColumnKind::Relation => {
            let target = config
                .get("target_table")
                .and_then(Json::as_i64)
                .ok_or_else(|| invalid("relation_needs_target", json!({})))?;
            // Cùng không gian làm việc và người tạo phải xem được bảng đích.
            let ok: Option<bool> = sqlx::query_scalar(
                "SELECT effective_role($2, $3) IS NOT NULL
                   FROM db_tables t
                   JOIN pages a ON a.id = $1 JOIN pages b ON b.id = t.page_id
                  WHERE t.page_id = $2 AND a.workspace_id = b.workspace_id",
            )
            .bind(table)
            .bind(target)
            .bind(user)
            .fetch_optional(&mut *db)
            .await?;
            if ok != Some(true) {
                return Err(invalid("relation_target_unavailable", json!({"target_table": target})));
            }
            Ok(json!({ "target_table": target }))
        }
        ColumnKind::Rollup => {
            let relation = config
                .get("relation")
                .and_then(Json::as_i64)
                .and_then(|id| others.iter().find(|c| c.id == id && c.kind == ColumnKind::Relation))
                .ok_or_else(|| invalid("rollup_needs_relation", json!({})))?;
            let function = config.get("fn").and_then(Json::as_str).unwrap_or("count");
            if !ROLLUP_FNS.contains(&function) {
                return Err(invalid("unknown_rollup_fn", json!({"supported": ROLLUP_FNS})));
            }
            if function == "count" {
                return Ok(json!({"relation": relation.id, "fn": "count"}));
            }
            let target_table = relation.config.get("target_table").and_then(Json::as_i64).unwrap_or_default();
            let target = config
                .get("target")
                .and_then(Json::as_i64)
                .ok_or_else(|| invalid("rollup_needs_target_column", json!({})))?;
            let kind: Option<String> = sqlx::query_scalar(
                "SELECT kind::text FROM db_columns WHERE id = $1 AND table_id = $2",
            )
            .bind(target)
            .bind(target_table)
            .fetch_optional(&mut *db)
            .await?;
            let allowed = match function {
                "min" | "max" => ["number", "date"].as_slice(),
                _ => ["number"].as_slice(),
            };
            if !kind.as_deref().is_some_and(|k| allowed.contains(&k)) {
                return Err(invalid("rollup_target_unsuitable", json!({"fn": function, "allowed_kinds": allowed})));
            }
            Ok(json!({"relation": relation.id, "target": target, "fn": function}))
        }
        ColumnKind::Formula => {
            let expr = config
                .get("expr")
                .and_then(Json::as_str)
                .ok_or_else(|| invalid("formula_needs_expr", json!({})))?;
            let parsed = formula::parse(expr).map_err(|reason| invalid("bad_formula", json!({"reason": reason})))?;
            for name in formula::props(&parsed) {
                match others.iter().find(|c| c.name == name) {
                    None => return Err(invalid("formula_unknown_column", json!({"column": name}))),
                    // Công thức đọc công thức khác sẽ mở ra vòng tham chiếu; không cho.
                    Some(c) if c.kind == ColumnKind::Formula => {
                        return Err(invalid("formula_cannot_read_formula", json!({"column": name})))
                    }
                    Some(_) => {}
                }
            }
            Ok(json!({ "expr": expr }))
        }
        _ => Ok(empty),
    }
}

/// Mọi mã hàng trong một ô quan hệ phải là hàng của bảng đích mà người ghi xem được.
pub(super) async fn check_relation_writes(
    db: &mut PgConnection,
    user: i64,
    columns: &[ColumnRow],
    writes: &[(i64, Option<Json>)],
) -> Result<(), DbError> {
    for (id, value) in writes {
        let Some(column) = columns.iter().find(|c| c.id == *id && c.kind == ColumnKind::Relation) else {
            continue;
        };
        let Some(ids) = value.as_ref().and_then(Json::as_array) else { continue };
        let wanted: HashSet<i64> = ids.iter().filter_map(Json::as_i64).collect();
        if wanted.is_empty() {
            continue;
        }
        let target = column.config.get("target_table").and_then(Json::as_i64).unwrap_or_default();
        let list: Vec<i64> = wanted.iter().copied().collect();
        let found: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM db_rows r JOIN pages p ON p.id = r.page_id
              WHERE r.table_id = $1 AND r.page_id = ANY($2) AND p.deleted_at IS NULL
                AND effective_role(r.page_id, $3) IS NOT NULL",
        )
        .bind(target)
        .bind(&list)
        .bind(user)
        .fetch_one(&mut *db)
        .await?;
        if found as usize != wanted.len() {
            return Err(invalid("relation_row_unavailable", json!({"column_id": column.id})));
        }
    }
    Ok(())
}

/// Mọi người trong ô Người phải là thành viên của không gian chứa bảng.
pub(super) async fn check_person_writes(
    db: &mut PgConnection,
    table: i64,
    columns: &[ColumnRow],
    writes: &[(i64, Option<Json>)],
) -> Result<(), DbError> {
    for (id, value) in writes {
        let Some(column) = columns.iter().find(|c| c.id == *id && c.kind == ColumnKind::Person) else {
            continue;
        };
        let wanted: Vec<i64> = value.as_ref().and_then(Json::as_array).map(|ids| ids.iter().filter_map(Json::as_i64).collect()).unwrap_or_default();
        if wanted.is_empty() {
            continue;
        }
        let found: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM workspace_members
              WHERE workspace_id = (SELECT workspace_id FROM pages WHERE id = $1) AND user_id = ANY($2)",
        )
        .bind(table)
        .bind(&wanted)
        .fetch_one(&mut *db)
        .await?;
        if found as usize != wanted.len() {
            return Err(invalid("person_not_member", json!({"column_id": column.id})));
        }
    }
    Ok(())
}

fn to_value(json: &Json) -> Value {
    match json {
        Json::Number(n) => n.as_f64().map_or(Value::Empty, Value::Num),
        Json::String(s) => Value::Str(s.clone()),
        Json::Bool(b) => Value::Bool(*b),
        _ => Value::Empty,
    }
}

fn from_value(value: Value) -> Json {
    match value {
        Value::Num(n) => serde_json::Number::from_f64(n).map_or(Json::Null, Json::Number),
        Value::Str(s) => Json::String(s),
        Value::Bool(b) => Json::Bool(b),
        Value::Empty => Json::Null,
    }
}

/// Thêm vào mỗi hàng giá trị của cột quan hệ (kèm tên hàng), tổng hợp và công thức.
///
/// Gọi **trước** khi bỏ các cột bị ẩn, vì công thức vẫn đọc được cột đang ẩn ở chế độ xem.
pub(super) async fn enrich(
    db: &mut PgConnection,
    user: i64,
    columns: &[ColumnRow],
    rows: &mut [Json],
) -> Result<(), DbError> {
    if !columns.iter().any(|c| matches!(c.kind, ColumnKind::Relation | ColumnKind::Rollup | ColumnKind::Formula)) {
        return Ok(());
    }
    // Hàng liên kết nhìn thấy được, theo từng cột quan hệ và từng hàng: cột → hàng → [(mã, tên)].
    let mut related: HashMap<i64, HashMap<i64, Vec<(i64, String)>>> = HashMap::new();
    for column in columns.iter().filter(|c| c.kind == ColumnKind::Relation) {
        let key = column.id.to_string();
        let target = column.config.get("target_table").and_then(Json::as_i64).unwrap_or_default();
        let wanted: Vec<i64> = rows
            .iter()
            .filter_map(|row| row["cells"].get(&key).and_then(Json::as_array))
            .flatten()
            .filter_map(Json::as_i64)
            .collect();
        let titles: HashMap<i64, String> = if wanted.is_empty() {
            HashMap::new()
        } else {
            sqlx::query_as::<_, (i64, String)>(
                "SELECT p.id, p.title FROM db_rows r JOIN pages p ON p.id = r.page_id
                  WHERE r.table_id = $1 AND r.page_id = ANY($2) AND p.deleted_at IS NULL
                    AND effective_role(r.page_id, $3) IS NOT NULL",
            )
            .bind(target)
            .bind(&wanted)
            .bind(user)
            .fetch_all(&mut *db)
            .await?
            .into_iter()
            .collect()
        };
        let per_row = related.entry(column.id).or_default();
        for row in rows.iter() {
            let row_id = row["id"].as_i64().unwrap_or_default();
            let ids: Vec<(i64, String)> = row["cells"]
                .get(&key)
                .and_then(Json::as_array)
                .into_iter()
                .flatten()
                .filter_map(Json::as_i64)
                .filter_map(|id| titles.get(&id).map(|title| (id, title.clone())))
                .collect();
            per_row.insert(row_id, ids);
        }
    }

    // Giá trị cột đích của từng rollup: (cột đích) → (hàng đích → giá trị).
    let mut targets: HashMap<i64, HashMap<i64, Json>> = HashMap::new();
    for column in columns.iter().filter(|c| c.kind == ColumnKind::Rollup) {
        let Some(target) = column.config.get("target").and_then(Json::as_i64) else { continue };
        let relation = column.config.get("relation").and_then(Json::as_i64).unwrap_or_default();
        let ids: Vec<i64> = related
            .get(&relation)
            .into_iter()
            .flat_map(HashMap::values)
            .flatten()
            .map(|(id, _)| *id)
            .collect();
        if ids.is_empty() || targets.contains_key(&target) {
            continue;
        }
        let cells: Vec<(i64, Json)> =
            sqlx::query_as("SELECT row_id, value FROM db_cells WHERE column_id = $1 AND row_id = ANY($2)")
                .bind(target)
                .bind(&ids)
                .fetch_all(&mut *db)
                .await?;
        targets.insert(target, cells.into_iter().collect());
    }

    for row in rows.iter_mut() {
        let row_id = row["id"].as_i64().unwrap_or_default();
        let Some(cells) = row.get_mut("cells").and_then(Json::as_object_mut) else { continue };
        // 1. Quan hệ: thay mảng mã bằng danh sách {id, title} chỉ gồm hàng xem được.
        for column in columns.iter().filter(|c| c.kind == ColumnKind::Relation) {
            let items = related.get(&column.id).and_then(|m| m.get(&row_id)).cloned().unwrap_or_default();
            if cells.contains_key(&column.id.to_string()) || !items.is_empty() {
                cells.insert(
                    column.id.to_string(),
                    Json::Array(items.iter().map(|(id, title)| json!({"id": id, "title": title})).collect()),
                );
            }
        }
        // 2. Tổng hợp.
        for column in columns.iter().filter(|c| c.kind == ColumnKind::Rollup) {
            let relation = column.config.get("relation").and_then(Json::as_i64).unwrap_or_default();
            let function = column.config.get("fn").and_then(Json::as_str).unwrap_or("count");
            let linked = related.get(&relation).and_then(|m| m.get(&row_id)).cloned().unwrap_or_default();
            let value = if function == "count" {
                json!(linked.len())
            } else {
                let target = column.config.get("target").and_then(Json::as_i64).unwrap_or_default();
                let values: Vec<&Json> = linked
                    .iter()
                    .filter_map(|(id, _)| targets.get(&target).and_then(|m| m.get(id)))
                    .collect();
                let numbers: Vec<f64> = values.iter().filter_map(|v| v.as_f64()).collect();
                match function {
                    // `sum()` của dãy rỗng ra -0.0; bắt đầu từ +0.0 để tổng rỗng là 0.
                    "sum" => json!(numbers.iter().fold(0.0, |total, n| total + n)),
                    "avg" if numbers.is_empty() => Json::Null,
                    "avg" => json!(numbers.iter().fold(0.0, |total, n| total + n) / numbers.len() as f64),
                    "min" | "max" if !numbers.is_empty() && numbers.len() == values.len() => {
                        let pick = numbers.iter().copied().fold(
                            if function == "min" { f64::INFINITY } else { f64::NEG_INFINITY },
                            if function == "min" { f64::min } else { f64::max },
                        );
                        json!(pick)
                    }
                    // Ngày đúng dạng YYYY-MM-DD so sánh theo chữ là so sánh theo thời gian.
                    "min" | "max" => {
                        let mut days: Vec<&str> = values.iter().filter_map(|v| v.as_str()).collect();
                        days.sort_unstable();
                        let pick = if function == "min" { days.first() } else { days.last() };
                        pick.map_or(Json::Null, |d| json!(d))
                    }
                    _ => Json::Null,
                }
            };
            cells.insert(column.id.to_string(), value);
        }
        // 3. Công thức: đọc ô theo tên cột. Quan hệ đọc ra là số hàng liên kết.
        let by_name: HashMap<&str, &ColumnRow> = columns.iter().map(|c| (c.name.as_str(), c)).collect();
        let snapshot = cells.clone();
        for column in columns.iter().filter(|c| c.kind == ColumnKind::Formula) {
            let outcome = column
                .config
                .get("expr")
                .and_then(Json::as_str)
                .ok_or_else(|| "công thức trống".to_string())
                .and_then(formula::parse)
                .and_then(|expr| {
                    formula::eval(&expr, &|name| {
                        let source = by_name.get(name)?;
                        let cell = snapshot.get(&source.id.to_string());
                        Some(match (source.kind, cell) {
                            (_, None) => Value::Empty,
                            (ColumnKind::Relation, Some(items)) => Value::Num(items.as_array().map_or(0, Vec::len) as f64),
                            (_, Some(cell)) => to_value(cell),
                        })
                    })
                });
            cells.insert(
                column.id.to_string(),
                match outcome {
                    Ok(value) => from_value(value),
                    Err(reason) => json!({ "error": reason }),
                },
            );
        }
    }
    Ok(())
}
