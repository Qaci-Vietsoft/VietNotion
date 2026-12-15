//! Sao lưu và phục hồi cả không gian (NOT-20.3).
//!
//! Mỗi bản sao lưu là một **mốc thời gian**: cây trang còn sống, mọi khối, và các bảng dữ liệu (cột,
//! chế độ xem, hàng, ô) của không gian lúc đó. Phục hồi **không ghi đè** gì: nó dựng lại toàn bộ bản
//! sao lưu thành một trang mới ("Phục hồi: …") ở cấp ngoài cùng, mọi trang mang mã mới. Nhờ vậy
//! phục hồi nhầm không làm mất dữ liệu đang có, và người dùng tự chọn kéo trang nào về chỗ cũ.
//!
//! Chưa nằm trong bản sao lưu: tệp đính kèm, nhận xét, quyền riêng từng trang, lịch sử phiên bản
//! (trang phục hồi thừa kế quyền từ trang gốc mới, do người phục hồi làm chủ).
//!
//! Chỉ quản trị viên của không gian sao lưu hay phục hồi được.

use std::collections::{HashMap, HashSet};

use axum::{
    extract::{Path, State},
    http::{header, HeaderMap, HeaderValue},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::{PgConnection, PgPool};

use crate::{ApiError, AppState};

const MAX_BACKUPS: i64 = 20;
const MAX_BYTES: i64 = 64 * 1024 * 1024;
const MAX_PAGES: usize = 20_000;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/workspaces/:workspace/backups", get(list).post(create))
        .route("/api/workspaces/:workspace/backups/:backup", delete(remove))
        .route("/api/workspaces/:workspace/backups/:backup/restore", post(restore))
        .route("/api/workspaces/:workspace/backups/:backup/download", get(download))
}

async fn require_admin(db: &mut PgConnection, workspace: i64, user: i64) -> Result<(), ApiError> {
    let role: Option<String> =
        sqlx::query_scalar("SELECT role FROM workspace_members WHERE workspace_id = $1 AND user_id = $2")
            .bind(workspace)
            .bind(user)
            .fetch_optional(db)
            .await?;
    match role.as_deref() {
        Some("admin") => Ok(()),
        Some(_) => Err(ApiError::Forbidden),
        None => Err(ApiError::NotFound),
    }
}

const TS: &str = "to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')";

async fn list(State(state): State<AppState>, headers: HeaderMap, Path(workspace): Path<i64>) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let pool = state.db.as_ref().ok_or(ApiError::Unavailable)?;
    let mut conn = pool.acquire().await?;
    require_admin(&mut conn, workspace, user).await?;
    let rows: Vec<(i64, String, String, i32, i64, String)> = sqlx::query_as(&format!(
        "SELECT b.id, b.label, {ts}, b.page_count, b.size_bytes, u.subject
           FROM workspace_backups b JOIN users u ON u.id = b.created_by
          WHERE b.workspace_id = $1 ORDER BY b.id DESC",
        // `users` cũng có cột created_at: phải nêu rõ bảng, nếu không câu lệnh báo cột mơ hồ.
        ts = TS.replace("created_at", "b.created_at"),
    ))
    .bind(workspace)
    .fetch_all(&mut *conn)
    .await?;
    Ok(Json(json!({"backups": rows.into_iter().map(|(id, label, at, pages, size, by)| json!({
        "id": id, "label": label, "created_at": at, "page_count": pages, "size_bytes": size,
        "created_by": by.strip_prefix("dev:").unwrap_or(&by),
    })).collect::<Vec<_>>(), "limit": MAX_BACKUPS})))
}

#[derive(Deserialize, Default)]
struct Label {
    #[serde(default)]
    label: String,
}

/// Chụp không gian thành một tài liệu JSON. Mọi phần dựng bằng SQL trong một câu lệnh, nên là một
/// ảnh chụp nhất quán của cùng một thời điểm.
async fn snapshot(db: &mut PgConnection, workspace: i64) -> Result<Value, ApiError> {
    let value: Value = sqlx::query_scalar(
        "WITH live AS (SELECT * FROM pages WHERE workspace_id = $1 AND deleted_at IS NULL)
         SELECT jsonb_build_object(
           'version', 1,
           'pages', COALESCE((SELECT jsonb_agg(jsonb_build_object(
                'id', p.id, 'parent_id', p.parent_id, 'title', p.title, 'is_template', p.is_template,
                'is_database', EXISTS (SELECT 1 FROM db_tables t WHERE t.page_id = p.id)) ORDER BY p.id) FROM live p), '[]'::jsonb),
           'blocks', COALESCE((SELECT jsonb_agg(jsonb_build_object(
                'id', b.id, 'page_id', b.page_id, 'type', b.block_type, 'content', b.content,
                'parent_block_id', b.parent_block_id, 'position', b.position, 'props', b.props) ORDER BY b.id)
              FROM page_blocks b JOIN live p ON p.id = b.page_id), '[]'::jsonb),
           'columns', COALESCE((SELECT jsonb_agg(jsonb_build_object(
                'id', c.id, 'table_id', c.table_id, 'name', c.name, 'kind', c.kind::text, 'required', c.required,
                'position', c.position, 'config', c.config) ORDER BY c.id)
              FROM db_columns c JOIN live p ON p.id = c.table_id), '[]'::jsonb),
           'views', COALESCE((SELECT jsonb_agg(jsonb_build_object(
                'table_id', v.table_id, 'name', v.name, 'kind', v.kind, 'group_by', v.group_by,
                'hidden_columns', to_jsonb(v.hidden_columns), 'column_order', to_jsonb(v.column_order),
                'filter', v.filter, 'sorts', v.sorts, 'date_column', v.date_column, 'end_column', v.end_column) ORDER BY v.id)
              FROM db_views v JOIN live p ON p.id = v.table_id), '[]'::jsonb),
           'rows', COALESCE((SELECT jsonb_agg(jsonb_build_object(
                'page_id', r.page_id, 'table_id', r.table_id, 'position', r.position) ORDER BY r.page_id)
              FROM db_rows r JOIN live p ON p.id = r.page_id), '[]'::jsonb),
           'cells', COALESCE((SELECT jsonb_agg(jsonb_build_object(
                'row_id', d.row_id, 'column_id', d.column_id, 'value', d.value) ORDER BY d.row_id, d.column_id)
              FROM db_cells d JOIN live p ON p.id = d.row_id), '[]'::jsonb))",
    )
    .bind(workspace)
    .fetch_one(db)
    .await?;
    Ok(value)
}

async fn create(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(workspace): Path<i64>,
    body: axum::body::Bytes,
) -> Result<Json<Value>, ApiError> {
    let input: Label = if body.is_empty() { Label::default() } else { serde_json::from_slice(&body).map_err(|_| ApiError::InvalidInput)? };
    let label = input.label.trim();
    if label.chars().count() > 120 {
        return Err(ApiError::InvalidInput);
    }
    let user = state.user(&headers).await?;
    let pool = state.db.as_ref().ok_or(ApiError::Unavailable)?;
    let mut tx = pool.begin().await?;
    require_admin(&mut tx, workspace, user).await?;
    // Khoá theo không gian để hai lần sao lưu đồng thời không vượt giới hạn số bản.
    sqlx::query("SELECT pg_advisory_xact_lock($1)").bind(workspace).execute(&mut *tx).await?;
    let existing: i64 = sqlx::query_scalar("SELECT count(*) FROM workspace_backups WHERE workspace_id = $1")
        .bind(workspace)
        .fetch_one(&mut *tx)
        .await?;
    if existing >= MAX_BACKUPS {
        return Err(ApiError::Rejected(format!("Đã có {MAX_BACKUPS} bản sao lưu; hãy xoá bớt bản cũ trước khi tạo bản mới.")));
    }
    let data = snapshot(&mut tx, workspace).await?;
    let pages = data["pages"].as_array().map_or(0, Vec::len);
    if pages > MAX_PAGES {
        return Err(ApiError::Rejected(format!("Không gian có hơn {MAX_PAGES} trang, vượt giới hạn sao lưu một lần.")));
    }
    let size = data.to_string().len() as i64;
    if size > MAX_BYTES {
        return Err(ApiError::Rejected("Dữ liệu không gian quá lớn để sao lưu một lần.".into()));
    }
    let (id, at): (i64, String) = sqlx::query_as(&format!(
        "INSERT INTO workspace_backups (workspace_id, created_by, label, page_count, size_bytes, data)
         VALUES ($1, $2, $3, $4, $5, $6) RETURNING id, {TS}"
    ))
    .bind(workspace)
    .bind(user)
    .bind(label)
    .bind(pages as i32)
    .bind(size)
    .bind(&data)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({"id": id, "label": label, "created_at": at, "page_count": pages, "size_bytes": size})))
}

async fn remove(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((workspace, backup)): Path<(i64, i64)>,
) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let pool = state.db.as_ref().ok_or(ApiError::Unavailable)?;
    let mut tx = pool.begin().await?;
    require_admin(&mut tx, workspace, user).await?;
    let gone = sqlx::query("DELETE FROM workspace_backups WHERE id = $1 AND workspace_id = $2")
        .bind(backup)
        .bind(workspace)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if gone == 0 {
        return Err(ApiError::NotFound);
    }
    tx.commit().await?;
    Ok(Json(json!({"deleted": backup})))
}

async fn download(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((workspace, backup)): Path<(i64, i64)>,
) -> Result<Response, ApiError> {
    let user = state.user(&headers).await?;
    let pool = state.db.as_ref().ok_or(ApiError::Unavailable)?;
    let mut conn = pool.acquire().await?;
    require_admin(&mut conn, workspace, user).await?;
    let data: Option<Value> = sqlx::query_scalar("SELECT data FROM workspace_backups WHERE id = $1 AND workspace_id = $2")
        .bind(backup)
        .bind(workspace)
        .fetch_optional(&mut *conn)
        .await?;
    let data = data.ok_or(ApiError::NotFound)?;
    let mut response = data.to_string().into_response();
    response.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json; charset=utf-8"));
    response.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_str(&format!("attachment; filename=\"sao-luu-{backup}.json\"")).unwrap(),
    );
    Ok(response)
}

/// Đổi mọi trường `"column"` (mã cột) trong bộ lọc / sắp xếp sang mã mới.
fn remap_columns(value: &Value, map: &HashMap<i64, i64>) -> Value {
    match value {
        Value::Object(object) => Value::Object(
            object
                .iter()
                .map(|(key, inner)| {
                    let mapped = match (key.as_str(), inner.as_i64()) {
                        ("column", Some(id)) => json!(map.get(&id).copied().unwrap_or(id)),
                        _ => remap_columns(inner, map),
                    };
                    (key.clone(), mapped)
                })
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(|item| remap_columns(item, map)).collect()),
        other => other.clone(),
    }
}

fn ids(value: &Value) -> Vec<i64> {
    value.as_array().map(|a| a.iter().filter_map(Value::as_i64).collect()).unwrap_or_default()
}

/// Dựng lại một bản sao lưu thành cây trang mới. Trả về mã trang gốc mới và số trang đã dựng.
async fn rebuild(db: &mut PgConnection, workspace: i64, user: i64, label: &str, data: &Value) -> Result<(i64, usize), ApiError> {
    let pages = data["pages"].as_array().ok_or(ApiError::InvalidInput)?;
    if pages.len() > MAX_PAGES {
        return Err(ApiError::InvalidInput);
    }
    let root: i64 = sqlx::query_scalar(
        "INSERT INTO pages(workspace_id, parent_id, title, created_by) VALUES ($1, NULL, $2, $3) RETURNING id",
    )
    .bind(workspace)
    .bind(label)
    .bind(user)
    .fetch_one(&mut *db)
    .await?;
    // Bản sao lưu có thể chứa trang riêng của người khác lúc sao lưu: cây dựng lại chỉ người
    // khôi phục thấy (trang riêng tư), cho tới khi họ xem rồi tự chia sẻ.
    sqlx::query("UPDATE pages SET member_role = NULL WHERE id = $1")
        .bind(root)
        .execute(&mut *db)
        .await?;

    // 1. Trang: cha trước con. Trang cấp ngoài cùng (hoặc có cha không còn trong bản sao lưu) nằm dưới trang gốc mới.
    let known: HashSet<i64> = pages.iter().filter_map(|p| p["id"].as_i64()).collect();
    let mut pending: Vec<&Value> = pages.iter().collect();
    let mut page_map: HashMap<i64, i64> = HashMap::new();
    while !pending.is_empty() {
        let before = pending.len();
        let mut next = Vec::new();
        for page in pending {
            let old = page["id"].as_i64().ok_or(ApiError::InvalidInput)?;
            let parent = page["parent_id"].as_i64().filter(|p| known.contains(p));
            let new_parent = match parent {
                None => Some(root),
                Some(parent) => page_map.get(&parent).copied(),
            };
            let Some(new_parent) = new_parent else {
                next.push(page);
                continue;
            };
            let new: i64 = sqlx::query_scalar(
                "INSERT INTO pages(workspace_id, parent_id, title, created_by, is_template)
                 VALUES ($1, $2, $3, $4, $5) RETURNING id",
            )
            .bind(workspace)
            .bind(new_parent)
            .bind(page["title"].as_str().unwrap_or(""))
            .bind(user)
            .bind(page["is_template"].as_bool().unwrap_or(false))
            .fetch_one(&mut *db)
            .await?;
            page_map.insert(old, new);
        }
        // Bản sao lưu có vòng cha–con (không thể xảy ra với dữ liệu thật) thì dừng, không lặp vô hạn.
        if next.len() == before {
            return Err(ApiError::Rejected("Bản sao lưu có cây trang không hợp lệ.".into()));
        }
        pending = next;
    }

    // 2. Khối: chèn không cha trước, rồi gắn cha (khối con có thể có mã nhỏ hơn khối cha).
    let mut block_map: HashMap<i64, i64> = HashMap::new();
    let blocks = data["blocks"].as_array().cloned().unwrap_or_default();
    for block in &blocks {
        let (Some(old), Some(page)) = (block["id"].as_i64(), block["page_id"].as_i64().and_then(|p| page_map.get(&p))) else {
            continue;
        };
        let new: i64 = sqlx::query_scalar(
            "INSERT INTO page_blocks (page_id, content, block_type, position, props) VALUES ($1, $2, $3, $4, $5) RETURNING id",
        )
        .bind(page)
        .bind(block["content"].as_str().unwrap_or(""))
        .bind(block["type"].as_str().unwrap_or("paragraph"))
        .bind(block["position"].as_f64().unwrap_or(0.0))
        .bind(&block["props"])
        .fetch_one(&mut *db)
        .await?;
        block_map.insert(old, new);
    }
    for block in &blocks {
        if let (Some(old), Some(parent)) = (block["id"].as_i64(), block["parent_block_id"].as_i64()) {
            if let (Some(new), Some(new_parent)) = (block_map.get(&old), block_map.get(&parent)) {
                sqlx::query("UPDATE page_blocks SET parent_block_id = $2 WHERE id = $1")
                    .bind(new)
                    .bind(new_parent)
                    .execute(&mut *db)
                    .await?;
            }
        }
    }

    // 3. Bảng dữ liệu: bảng, cột (cấu hình sửa sau khi đã có mã cột mới), chế độ xem, hàng, ô.
    for page in pages.iter().filter(|p| p["is_database"].as_bool() == Some(true)) {
        if let Some(new) = page["id"].as_i64().and_then(|old| page_map.get(&old)) {
            sqlx::query("INSERT INTO db_tables (page_id) VALUES ($1)").bind(new).execute(&mut *db).await?;
        }
    }
    let mut column_map: HashMap<i64, i64> = HashMap::new();
    let columns = data["columns"].as_array().cloned().unwrap_or_default();
    for column in &columns {
        let (Some(old), Some(table)) = (column["id"].as_i64(), column["table_id"].as_i64().and_then(|t| page_map.get(&t))) else {
            continue;
        };
        let new: i64 = sqlx::query_scalar(
            "INSERT INTO db_columns (table_id, name, kind, required, position)
             VALUES ($1, $2, $3::db_column_kind, $4, $5) RETURNING id",
        )
        .bind(table)
        .bind(column["name"].as_str().unwrap_or(""))
        .bind(column["kind"].as_str().unwrap_or("text"))
        .bind(column["required"].as_bool().unwrap_or(false))
        .bind(column["position"].as_i64().unwrap_or(0) as i32)
        .fetch_one(&mut *db)
        .await?;
        column_map.insert(old, new);
    }
    for column in &columns {
        let Some(new) = column["id"].as_i64().and_then(|old| column_map.get(&old)) else { continue };
        let mut config = column["config"].clone();
        if let Some(object) = config.as_object_mut() {
            for (key, map) in [("target_table", &page_map), ("relation", &column_map), ("target", &column_map)] {
                if let Some(mapped) = object.get(key).and_then(Value::as_i64).and_then(|id| map.get(&id)) {
                    object.insert(key.to_string(), json!(mapped));
                }
            }
        }
        if config.as_object().is_some_and(|o| !o.is_empty()) {
            sqlx::query("UPDATE db_columns SET config = $2 WHERE id = $1").bind(new).bind(&config).execute(&mut *db).await?;
        }
    }
    for view in data["views"].as_array().cloned().unwrap_or_default() {
        let Some(table) = view["table_id"].as_i64().and_then(|t| page_map.get(&t)) else { continue };
        let col = |key: &str| view[key].as_i64().and_then(|id| column_map.get(&id).copied());
        let list = |key: &str| ids(&view[key]).into_iter().filter_map(|id| column_map.get(&id).copied()).collect::<Vec<i64>>();
        let filter = if view["filter"].is_null() { None } else { Some(remap_columns(&view["filter"], &column_map)) };
        sqlx::query(
            "INSERT INTO db_views (table_id, name, kind, group_by, hidden_columns, column_order, filter, sorts, date_column, end_column)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
        )
        .bind(table)
        .bind(view["name"].as_str().unwrap_or("Bảng"))
        .bind(view["kind"].as_str().unwrap_or("table"))
        .bind(col("group_by"))
        .bind(list("hidden_columns"))
        .bind(list("column_order"))
        .bind(filter)
        .bind(remap_columns(&view["sorts"], &column_map))
        .bind(col("date_column"))
        .bind(col("end_column"))
        .execute(&mut *db)
        .await?;
    }
    for row in data["rows"].as_array().cloned().unwrap_or_default() {
        let (Some(new), Some(table)) = (
            row["page_id"].as_i64().and_then(|p| page_map.get(&p)),
            row["table_id"].as_i64().and_then(|t| page_map.get(&t)),
        ) else {
            continue;
        };
        sqlx::query("INSERT INTO db_rows (page_id, table_id, position) VALUES ($1, $2, $3)")
            .bind(new)
            .bind(table)
            .bind(row["position"].as_f64())
            .execute(&mut *db)
            .await?;
    }
    let relation_columns: HashSet<i64> = columns
        .iter()
        .filter(|c| c["kind"] == "relation")
        .filter_map(|c| c["id"].as_i64())
        .collect();
    for cell in data["cells"].as_array().cloned().unwrap_or_default() {
        let (Some(old_column), Some(row)) = (cell["column_id"].as_i64(), cell["row_id"].as_i64().and_then(|r| page_map.get(&r))) else {
            continue;
        };
        let Some(column) = column_map.get(&old_column) else { continue };
        // Ô quan hệ lưu mã hàng: đổi sang mã hàng mới, bỏ hàng không có trong bản sao lưu.
        let value = if relation_columns.contains(&old_column) {
            json!(ids(&cell["value"]).into_iter().filter_map(|id| page_map.get(&id).copied()).collect::<Vec<i64>>())
        } else {
            cell["value"].clone()
        };
        sqlx::query("INSERT INTO db_cells (row_id, column_id, value) VALUES ($1, $2, $3)")
            .bind(row)
            .bind(column)
            .bind(&value)
            .execute(&mut *db)
            .await?;
    }
    Ok((root, page_map.len()))
}

async fn restore(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((workspace, backup)): Path<(i64, i64)>,
) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let pool: &PgPool = state.db.as_ref().ok_or(ApiError::Unavailable)?;
    let mut tx = pool.begin().await?;
    require_admin(&mut tx, workspace, user).await?;
    let row: Option<(Value, String)> = sqlx::query_as(&format!(
        "SELECT data, {TS} FROM workspace_backups WHERE id = $1 AND workspace_id = $2"
    ))
    .bind(backup)
    .bind(workspace)
    .fetch_optional(&mut *tx)
    .await?;
    let (data, at) = row.ok_or(ApiError::NotFound)?;
    let label = format!("Phục hồi: bản sao lưu {}", at.replace('T', " ").trim_end_matches('Z'));
    let (root, pages) = rebuild(&mut tx, workspace, user, &label, &data).await?;
    tx.commit().await?;
    Ok(Json(json!({"root_page": root, "pages_restored": pages})))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn column_ids_in_filters_and_sorts_are_remapped_everywhere() {
        let map = HashMap::from([(5, 50), (6, 60)]);
        let filter = json!({"all": [{"column": 5, "op": "eq", "value": 1}, {"not": {"column": 6, "op": "eq", "value": 2}}]});
        let out = remap_columns(&filter, &map);
        assert_eq!(out["all"][0]["column"], 50);
        assert_eq!(out["all"][1]["not"]["column"], 60);
        // Giá trị so sánh trùng số với một mã cột thì KHÔNG bị đổi: chỉ khoá "column" được đổi.
        assert_eq!(out["all"][0]["value"], 1);
        assert_eq!(remap_columns(&json!([{"column": 5, "descending": true}]), &map)[0]["column"], 50);
    }
}
