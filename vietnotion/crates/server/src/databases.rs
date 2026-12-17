//! Bảng dữ liệu: cột có kiểu, hàng là trang, và các chế độ xem dùng chung một nguồn dữ liệu.
//!
//! Mọi tuyến đường ở đây đi qua `permissions::authorize` một lần duy nhất trước khi đọc hay
//! ghi, và các truy vấn danh sách nhắc lại `effective_role` ngay trong `WHERE` để tổng số
//! kết quả cũng không tiết lộ hàng ngoài quyền.

pub mod filter;
pub mod automation;
pub mod compute;
pub mod formula;
pub mod kind;
pub mod query;
pub mod sql;

use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{on, MethodFilter},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use sqlx::{PgConnection, PgPool, Postgres, Transaction};

use crate::{
    permissions::{authorize, PageRole},
    ApiError, AppState,
};
use filter::{Column, Columns, Filter};
use kind::ColumnKind;
use query::{Cursor, RowQuery, Sort};

/// Lỗi của khu vực bảng dữ liệu. Ngoài các lỗi chung, có hai dạng mang theo dữ liệu:
/// từ chối vì sai kiểu (phải nêu cột và kiểu mong đợi) và chờ xác nhận (phải nêu sẽ mất gì).
#[derive(Debug)]
pub enum DbError {
    Api(ApiError),
    Invalid(Value),
    Confirm(Value),
}

impl DbError {
    pub fn invalid(detail: Value) -> Self {
        Self::Invalid(detail)
    }

    pub fn confirm(detail: Value) -> Self {
        Self::Confirm(detail)
    }
}

impl From<ApiError> for DbError {
    fn from(error: ApiError) -> Self {
        Self::Api(error)
    }
}

impl From<sqlx::Error> for DbError {
    fn from(error: sqlx::Error) -> Self {
        Self::Api(ApiError::Database(error))
    }
}

impl IntoResponse for DbError {
    fn into_response(self) -> Response {
        match self {
            Self::Api(error) => error.into_response(),
            Self::Invalid(detail) => (StatusCode::BAD_REQUEST, Json(detail)).into_response(),
            Self::Confirm(mut detail) => {
                if let Some(object) = detail.as_object_mut() {
                    object.insert("needs_confirmation".into(), Value::Bool(true));
                }
                (StatusCode::CONFLICT, Json(detail)).into_response()
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Operation {
    CreateTable,
    GetTable,
    CreateColumn,
    UpdateColumn,
    DeleteColumn,
    CreateRow,
    GetRow,
    UpdateRow,
    CreateView,
    GetView,
    UpdateView,
    ViewRows,
    ListAutomations,
    CreateAutomation,
    UpdateAutomation,
    DeleteAutomation,
}

/// Trang nào quyết định quyền cho mỗi thao tác.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Target {
    Parent,
    Table,
    Row,
}

impl Operation {
    fn target(self) -> Target {
        match self {
            Self::CreateTable => Target::Parent,
            Self::GetRow | Self::UpdateRow => Target::Row,
            _ => Target::Table,
        }
    }

    fn required_role(self) -> PageRole {
        match self {
            Self::GetTable | Self::GetRow | Self::GetView | Self::ViewRows => PageRole::Viewer,
            // Luật tự động ghi ô và gửi thông báo thay người khác: chỉ chủ bảng lập và sửa.
            Self::CreateAutomation | Self::UpdateAutomation | Self::DeleteAutomation => PageRole::Owner,
            _ => PageRole::Editor,
        }
    }
}

struct Route {
    method: MethodFilter,
    path: &'static str,
    operation: Operation,
}

const ROUTES: &[Route] = &[
    Route {
        method: MethodFilter::POST,
        path: "/api/pages/:page/database",
        operation: Operation::CreateTable,
    },
    Route {
        method: MethodFilter::GET,
        path: "/api/databases/:table",
        operation: Operation::GetTable,
    },
    Route {
        method: MethodFilter::POST,
        path: "/api/databases/:table/columns",
        operation: Operation::CreateColumn,
    },
    Route {
        method: MethodFilter::PATCH,
        path: "/api/databases/:table/columns/:column",
        operation: Operation::UpdateColumn,
    },
    Route {
        method: MethodFilter::DELETE,
        path: "/api/databases/:table/columns/:column",
        operation: Operation::DeleteColumn,
    },
    Route {
        method: MethodFilter::POST,
        path: "/api/databases/:table/rows",
        operation: Operation::CreateRow,
    },
    Route {
        method: MethodFilter::GET,
        path: "/api/databases/:table/rows/:row",
        operation: Operation::GetRow,
    },
    Route {
        method: MethodFilter::PATCH,
        path: "/api/databases/:table/rows/:row",
        operation: Operation::UpdateRow,
    },
    Route {
        method: MethodFilter::POST,
        path: "/api/databases/:table/views",
        operation: Operation::CreateView,
    },
    Route {
        method: MethodFilter::GET,
        path: "/api/databases/:table/views/:view",
        operation: Operation::GetView,
    },
    Route {
        method: MethodFilter::PATCH,
        path: "/api/databases/:table/views/:view",
        operation: Operation::UpdateView,
    },
    Route {
        method: MethodFilter::GET,
        path: "/api/databases/:table/views/:view/rows",
        operation: Operation::ViewRows,
    },
    Route {
        method: MethodFilter::GET,
        path: "/api/databases/:table/automations",
        operation: Operation::ListAutomations,
    },
    Route {
        method: MethodFilter::POST,
        path: "/api/databases/:table/automations",
        operation: Operation::CreateAutomation,
    },
    Route {
        method: MethodFilter::PATCH,
        path: "/api/databases/:table/automations/:automation",
        operation: Operation::UpdateAutomation,
    },
    Route {
        method: MethodFilter::DELETE,
        path: "/api/databases/:table/automations/:automation",
        operation: Operation::DeleteAutomation,
    },
];

pub fn router() -> Router<AppState> {
    ROUTES.iter().fold(Router::new(), |router, route| {
        let operation = route.operation;
        router.route(
            route.path,
            on(route.method, move |state, headers, path, params, body| {
                dispatch(operation, state, headers, path, params, body)
            }),
        )
    })
}

#[derive(Deserialize)]
struct Ids {
    page: Option<i64>,
    table: Option<i64>,
    column: Option<i64>,
    row: Option<i64>,
    view: Option<i64>,
    automation: Option<i64>,
}

#[derive(Deserialize, Default)]
struct Params {
    #[serde(default)]
    confirm: Option<bool>,
    #[serde(default)]
    limit: Option<i64>,
    #[serde(default)]
    cursor: Option<String>,
}

async fn dispatch(
    operation: Operation,
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(ids): Path<Ids>,
    Query(params): Query<Params>,
    body: Bytes,
) -> Result<Json<Value>, DbError> {
    let user = state.user(&headers).await?;
    let pool: &PgPool = state.db.as_ref().ok_or(ApiError::Unavailable)?;
    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE")
        .execute(&mut *tx)
        .await?;

    // Một lần kiểm quyền duy nhất, trước khi đọc hay ghi bất cứ thứ gì.
    let gate = match operation.target() {
        Target::Parent => ids.page.ok_or(ApiError::NotFound)?,
        Target::Table => ids.table.ok_or(ApiError::NotFound)?,
        Target::Row => {
            let table = ids.table.ok_or(ApiError::NotFound)?;
            let row = ids.row.ok_or(ApiError::NotFound)?;
            belongs_to_table(&mut tx, table, row).await?;
            row
        }
    };
    // Xem một hàng thì nhận cả hàng trong thùng rác (trả kèm `trashed` để giao diện mời khôi phục);
    // mọi thao tác khác chỉ trên hàng, bảng đang sống.
    if matches!(operation, Operation::GetRow) {
        crate::permissions::authorize_including_trash(&mut tx, gate, user, operation.required_role()).await?;
    } else {
        authorize(&mut tx, gate, user, operation.required_role()).await?;
    }

    let data = run(operation, &mut tx, user, &ids, &params, &body).await?;
    tx.commit().await?;
    Ok(Json(data))
}

async fn belongs_to_table(
    tx: &mut Transaction<'_, Postgres>,
    table: i64,
    row: i64,
) -> Result<(), DbError> {
    let found: Option<i64> =
        sqlx::query_scalar("SELECT page_id FROM db_rows WHERE page_id = $1 AND table_id = $2")
            .bind(row)
            .bind(table)
            .fetch_optional(&mut **tx)
            .await?;
    found.map(|_| ()).ok_or(ApiError::NotFound.into())
}

async fn run(
    operation: Operation,
    tx: &mut Transaction<'_, Postgres>,
    user: i64,
    ids: &Ids,
    params: &Params,
    body: &[u8],
) -> Result<Value, DbError> {
    let db = &mut **tx;
    match operation {
        Operation::CreateTable => create_table(db, ids.page.unwrap_or_default(), body).await,
        Operation::GetTable => describe_table(db, table_of(ids)?).await,
        Operation::CreateColumn => create_column(db, table_of(ids)?, user, body).await,
        Operation::UpdateColumn => update_column(db, table_of(ids)?, column_of(ids)?, user, body).await,
        Operation::DeleteColumn => delete_column(db, table_of(ids)?, column_of(ids)?, params).await,
        Operation::CreateRow => create_row(db, table_of(ids)?, user, body).await,
        Operation::GetRow => read_row(db, table_of(ids)?, row_of(ids)?, user).await,
        Operation::UpdateRow => update_row(db, table_of(ids)?, row_of(ids)?, user, body).await,
        Operation::CreateView => create_view(db, table_of(ids)?, body).await,
        Operation::GetView => {
            let view = load_view(db, table_of(ids)?, view_of(ids)?).await?;
            Ok(view.describe())
        }
        Operation::UpdateView => update_view(db, table_of(ids)?, view_of(ids)?, body).await,
        Operation::ViewRows => view_rows(db, table_of(ids)?, view_of(ids)?, user, params).await,
        Operation::ListAutomations => automation::list(db, table_of(ids)?).await,
        Operation::CreateAutomation => {
            let table = table_of(ids)?;
            let columns = load_columns(&mut *db, table).await?;
            automation::create(db, table, user, &columns, decode(body)?).await
        }
        Operation::UpdateAutomation => {
            let table = table_of(ids)?;
            let columns = load_columns(&mut *db, table).await?;
            automation::update(db, table, ids.automation.ok_or(ApiError::NotFound)?, &columns, decode(body)?).await
        }
        Operation::DeleteAutomation => automation::delete(db, table_of(ids)?, ids.automation.ok_or(ApiError::NotFound)?).await,
    }
}

fn table_of(ids: &Ids) -> Result<i64, DbError> {
    ids.table.ok_or(ApiError::NotFound.into())
}

fn column_of(ids: &Ids) -> Result<i64, DbError> {
    ids.column.ok_or(ApiError::NotFound.into())
}

fn row_of(ids: &Ids) -> Result<i64, DbError> {
    ids.row.ok_or(ApiError::NotFound.into())
}

fn view_of(ids: &Ids) -> Result<i64, DbError> {
    ids.view.ok_or(ApiError::NotFound.into())
}

fn decode<T: serde::de::DeserializeOwned + Default>(body: &[u8]) -> Result<T, DbError> {
    if body.is_empty() {
        return Ok(T::default());
    }
    serde_json::from_slice(body).map_err(|error| {
        DbError::invalid(json!({"error": "bad_body", "detail": error.to_string()}))
    })
}

// ---------------------------------------------------------------------------- cột

#[derive(Clone, Debug)]
struct ColumnRow {
    id: i64,
    name: String,
    kind: ColumnKind,
    required: bool,
    /// Cấu hình riêng của quan hệ, tổng hợp và công thức; `{}` ở các kiểu khác.
    config: Value,
}

impl ColumnRow {
    fn describe(&self) -> Value {
        let mut out = json!({"id": self.id, "name": self.name, "kind": self.kind.as_str(), "required": self.required});
        if self.kind.computed() || self.kind == ColumnKind::Relation {
            out["config"] = self.config.clone();
        }
        out
    }
}

async fn load_columns(db: &mut PgConnection, table: i64) -> Result<Vec<ColumnRow>, DbError> {
    let rows: Vec<(i64, String, String, bool, Value)> = sqlx::query_as(
        "SELECT id, name, kind::text, required, config FROM db_columns WHERE table_id = $1
         ORDER BY position, id",
    )
    .bind(table)
    .fetch_all(db)
    .await?;
    rows.into_iter()
        .map(|(id, name, kind, required, config)| {
            let kind = ColumnKind::parse(&kind)
                .ok_or_else(|| ApiError::Database(sqlx::Error::Protocol("kiểu cột lạ".into())))?;
            Ok(ColumnRow {
                id,
                name,
                kind,
                required,
                config,
            })
        })
        .collect()
}

fn index(columns: &[ColumnRow]) -> Columns {
    columns
        .iter()
        .map(|column| {
            (
                column.id,
                Column {
                    id: column.id,
                    kind: column.kind,
                },
            )
        })
        .collect()
}

#[derive(Deserialize, Default)]
struct TableInput {
    #[serde(default)]
    columns: Vec<ColumnInput>,
}

#[derive(Deserialize, Default)]
struct ColumnInput {
    #[serde(default)]
    name: String,
    #[serde(default)]
    kind: Option<ColumnKind>,
    #[serde(default)]
    required: bool,
    /// Cấu hình của cột quan hệ / tổng hợp / công thức (xem `compute::validate_config`).
    #[serde(default)]
    config: Value,
    /// Chèn cột ngay trước / ngay sau cột này; không có thì thêm vào cuối.
    #[serde(default)]
    before: Option<i64>,
    #[serde(default)]
    after: Option<i64>,
}

/// Thứ tự cột sau khi đặt `moving` (hoặc một chỗ trống `None` cho cột sắp thêm) ngay trước
/// `before` hoặc ngay sau `after`. Trả về danh sách id theo thứ tự mới, chỗ trống là `None`.
async fn column_order_with(
    db: &mut PgConnection,
    table: i64,
    moving: Option<i64>,
    before: Option<i64>,
    after: Option<i64>,
) -> Result<Option<Vec<Option<i64>>>, DbError> {
    let (anchor, below) = match (before, after) {
        (None, None) => return Ok(None),
        (Some(_), Some(_)) => return Err(DbError::invalid(json!({"error": "before_or_after"}))),
        (Some(column), None) => (column, false),
        (None, Some(column)) => (column, true),
    };
    if Some(anchor) == moving {
        return Err(DbError::invalid(json!({"error": "anchor_is_column"})));
    }
    let mut order: Vec<Option<i64>> = load_columns(&mut *db, table)
        .await?
        .into_iter()
        .map(|column| Some(column.id))
        .filter(|id| *id != moving || moving.is_none())
        .collect();
    let at = order
        .iter()
        .position(|id| *id == Some(anchor))
        .ok_or_else(|| DbError::invalid(json!({"error": "unknown_column", "column_id": anchor})))?;
    order.insert(if below { at + 1 } else { at }, moving);
    Ok(Some(order))
}

async fn write_column_order(db: &mut PgConnection, order: &[Option<i64>]) -> Result<(), DbError> {
    for (position, id) in order.iter().enumerate() {
        if let Some(id) = id {
            sqlx::query("UPDATE db_columns SET position = $2 WHERE id = $1")
                .bind(id)
                .bind(position as i32)
                .execute(&mut *db)
                .await?;
        }
    }
    Ok(())
}

async fn create_table(db: &mut PgConnection, page: i64, body: &[u8]) -> Result<Value, DbError> {
    let input: TableInput = decode(body)?;
    let created: Option<i64> =
        sqlx::query_scalar("INSERT INTO db_tables(page_id) VALUES ($1) RETURNING page_id")
            .bind(page)
            .fetch_optional(&mut *db)
            .await
            .map_err(|error| match error {
                // 23505: khóa chính trùng, nghĩa là trang này đã là một bảng dữ liệu.
                sqlx::Error::Database(ref inner) if inner.code().as_deref() == Some("23505") => {
                    DbError::invalid(json!({"error": "already_a_database", "page_id": page}))
                }
                other => other.into(),
            })?;
    created.ok_or(ApiError::NotFound)?;
    for column in &input.columns {
        // Quan hệ, tổng hợp và công thức cần cấu hình đã kiểm tra: thêm bằng đường thêm cột.
        if column.kind.is_some_and(|kind| kind.computed() || kind == ColumnKind::Relation) {
            return Err(DbError::invalid(json!({"error": "computed_column_needs_add_column"})));
        }
        insert_column(&mut *db, page, column, &json!({})).await?;
    }
    // Mọi chế độ xem đọc cùng một nguồn dữ liệu, nên bảng mới chỉ cần một chế độ xem mặc định.
    sqlx::query("INSERT INTO db_views(table_id, name, kind) VALUES ($1, 'Bảng', 'table')")
        .bind(page)
        .execute(&mut *db)
        .await?;
    describe_table(db, page).await
}

async fn insert_column(
    db: &mut PgConnection,
    table: i64,
    input: &ColumnInput,
    config: &Value,
) -> Result<i64, DbError> {
    let name = input.name.trim();
    let kind = input
        .kind
        .ok_or_else(|| DbError::invalid(json!({"error": "unknown_column_kind"})))?;
    if name.is_empty() || name.chars().count() > 128 {
        return Err(DbError::invalid(json!({"error": "bad_column_name"})));
    }
    sqlx::query_scalar(
        "INSERT INTO db_columns(table_id, name, kind, required, position, config)
         SELECT $1, $2, $3::db_column_kind, $4,
                COALESCE((SELECT max(position) + 1 FROM db_columns WHERE table_id = $1), 0), $5
         RETURNING id",
    )
    .bind(table)
    .bind(name)
    .bind(kind.as_str())
    .bind(input.required)
    .bind(config)
    .fetch_one(db)
    .await
    .map_err(|error| match error {
        sqlx::Error::Database(ref inner) if inner.code().as_deref() == Some("23505") => {
            DbError::invalid(json!({"error": "duplicate_column_name", "name": name}))
        }
        other => other.into(),
    })
}

async fn describe_table(db: &mut PgConnection, table: i64) -> Result<Value, DbError> {
    let exists: Option<i64> =
        sqlx::query_scalar("SELECT page_id FROM db_tables WHERE page_id = $1")
            .bind(table)
            .fetch_optional(&mut *db)
            .await?;
    exists.ok_or(ApiError::NotFound)?;
    let columns = load_columns(&mut *db, table).await?;
    let views = load_views(&mut *db, table).await?;
    Ok(json!({
        "table": table,
        "columns": columns.iter().map(ColumnRow::describe).collect::<Vec<_>>(),
        "views": views.iter().map(ViewRow::describe).collect::<Vec<_>>(),
    }))
}

async fn create_column(
    db: &mut PgConnection,
    table: i64,
    user: i64,
    body: &[u8],
) -> Result<Value, DbError> {
    let input: ColumnInput = decode(body)?;
    let kind = input
        .kind
        .ok_or_else(|| DbError::invalid(json!({"error": "unknown_column_kind"})))?;
    let existing = load_columns(&mut *db, table).await?;
    let config = compute::validate_config(&mut *db, table, user, kind, &input.config, &existing).await?;
    let order = column_order_with(&mut *db, table, None, input.before, input.after).await?;
    let id = insert_column(&mut *db, table, &input, &config).await?;
    if let Some(mut order) = order {
        if let Some(slot) = order.iter_mut().find(|id| id.is_none()) {
            *slot = Some(id);
        }
        write_column_order(&mut *db, &order).await?;
    }
    let columns = load_columns(db, table).await?;
    let column = columns
        .iter()
        .find(|column| column.id == id)
        .ok_or(ApiError::NotFound)?;
    Ok(column.describe())
}

#[derive(Deserialize, Default)]
struct ColumnChange {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    kind: Option<ColumnKind>,
    #[serde(default)]
    confirm: bool,
    /// Đổi cấu hình (ví dụ sửa công thức); chỉ cột quan hệ / tổng hợp / công thức có.
    #[serde(default)]
    config: Option<Value>,
    /// Dời cột tới ngay trước / ngay sau cột này.
    #[serde(default)]
    before: Option<i64>,
    #[serde(default)]
    after: Option<i64>,
}

async fn update_column(
    db: &mut PgConnection,
    table: i64,
    column: i64,
    user: i64,
    body: &[u8],
) -> Result<Value, DbError> {
    let change: ColumnChange = decode(body)?;
    let all = load_columns(&mut *db, table).await?;
    let current = all
        .iter()
        .find(|existing| existing.id == column)
        .cloned()
        .ok_or(ApiError::NotFound)?;
    let special = |kind: ColumnKind| kind.computed() || kind == ColumnKind::Relation;
    // Quan hệ, người và cột tính có dữ liệu / ý nghĩa riêng: không đổi sang hoặc từ kiểu khác.
    if let Some(kind) = change.kind.filter(|kind| *kind != current.kind) {
        if kind.fixed() || current.kind.fixed() {
            return Err(DbError::invalid(json!({
                "error": "kind_change_unsupported",
                "from": current.kind.as_str(),
                "to": kind.as_str(),
            })));
        }
    }
    if let Some(config) = &change.config {
        if !special(current.kind) {
            return Err(DbError::invalid(json!({"error": "column_has_no_config"})));
        }
        let others: Vec<ColumnRow> = all.iter().filter(|c| c.id != column).cloned().collect();
        let config = compute::validate_config(&mut *db, table, user, current.kind, config, &others).await?;
        sqlx::query("UPDATE db_columns SET config = $2 WHERE id = $1")
            .bind(column)
            .bind(&config)
            .execute(&mut *db)
            .await?;
    }

    if let Some(kind) = change.kind.filter(|kind| *kind != current.kind) {
        let cells: Vec<(i64, Value)> = sqlx::query_as(
            "SELECT row_id, value FROM db_cells WHERE column_id = $1 ORDER BY row_id",
        )
        .bind(column)
        .fetch_all(&mut *db)
        .await?;
        let lossy: Vec<&(i64, Value)> = cells
            .iter()
            .filter(|(_, value)| kind.convert(value).is_none())
            .collect();
        // Liệt kê trước, chỉ đổi sau khi người dùng xác nhận. Hủy xác nhận thì không đổi gì.
        if !change.confirm {
            return Err(DbError::confirm(json!({
                "change": "kind",
                "column_id": column,
                "column": current.name,
                "from": current.kind.as_str(),
                "to": kind.as_str(),
                "lossy_count": lossy.len(),
                "lossy": lossy.iter().map(|(row, value)| json!({"row_id": row, "value": value}))
                    .collect::<Vec<_>>(),
            })));
        }
        for (row, value) in &cells {
            match kind.convert(value) {
                Some(converted) => {
                    sqlx::query(
                        "UPDATE db_cells SET value = $3 WHERE row_id = $1 AND column_id = $2",
                    )
                    .bind(row)
                    .bind(column)
                    .bind(&converted)
                    .execute(&mut *db)
                    .await?;
                }
                None => {
                    sqlx::query("DELETE FROM db_cells WHERE row_id = $1 AND column_id = $2")
                        .bind(row)
                        .bind(column)
                        .execute(&mut *db)
                        .await?;
                }
            }
        }
        sqlx::query("UPDATE db_columns SET kind = $2::db_column_kind WHERE id = $1")
            .bind(column)
            .bind(kind.as_str())
            .execute(&mut *db)
            .await?;
    }

    if let Some(name) = change.name {
        let name = name.trim().to_string();
        if name.is_empty() || name.chars().count() > 128 {
            return Err(DbError::invalid(json!({"error": "bad_column_name"})));
        }
        sqlx::query("UPDATE db_columns SET name = $2 WHERE id = $1")
            .bind(column)
            .bind(&name)
            .execute(&mut *db)
            .await?;
    }

    if let Some(order) =
        column_order_with(&mut *db, table, Some(column), change.before, change.after).await?
    {
        write_column_order(&mut *db, &order).await?;
    }

    let columns = load_columns(db, table).await?;
    Ok(columns
        .iter()
        .find(|existing| existing.id == column)
        .ok_or(ApiError::NotFound)?
        .describe())
}

async fn delete_column(
    db: &mut PgConnection,
    table: i64,
    column: i64,
    params: &Params,
) -> Result<Value, DbError> {
    let current = load_columns(&mut *db, table)
        .await?
        .into_iter()
        .find(|existing| existing.id == column)
        .ok_or(ApiError::NotFound)?;
    // Mọi ô đang có giá trị, kể cả của hàng đang ở thùng rác: xóa cột mất cả những
    // giá trị đó, nên lời báo trước phải tính chúng vào.
    let filled: i64 = sqlx::query_scalar("SELECT count(*) FROM db_cells WHERE column_id = $1")
        .bind(column)
        .fetch_one(&mut *db)
        .await?;
    if filled > 0 && params.confirm != Some(true) {
        return Err(DbError::confirm(json!({
            "change": "delete_column",
            "column_id": column,
            "column": current.name,
            "filled_count": filled,
        })));
    }
    sqlx::query("DELETE FROM db_columns WHERE id = $1")
        .bind(column)
        .execute(&mut *db)
        .await?;
    Ok(json!({"deleted": column, "lost_values": filled}))
}

// ---------------------------------------------------------------------------- hàng

#[derive(Deserialize, Default)]
struct RowInput {
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    cells: Map<String, Value>,
    /// Chế độ xem đang dùng, để biết trường xếp nhóm nào `group` nói tới.
    #[serde(default)]
    view: Option<i64>,
    #[serde(default)]
    group: Option<Value>,
    /// Đặt hàng ngay trước hàng này (chèn phía trên, hoặc dời tới đó).
    #[serde(default)]
    before: Option<i64>,
    /// Đặt hàng ngay sau hàng này (chèn phía dưới, hoặc dời tới đó).
    #[serde(default)]
    after: Option<i64>,
}

/// Vị trí mới cho một hàng đặt trước `before` hoặc sau `after`; `None` khi không yêu cầu.
///
/// Vị trí là số thực: chèn giữa hai hàng lấy trung điểm. Khi hai hàng kề nhau đã sát tới mức
/// số thực không chia đôi được nữa thì đánh số lại cả bảng một lần rồi tính lại.
async fn row_position(
    db: &mut PgConnection,
    table: i64,
    moving: Option<i64>,
    before: Option<i64>,
    after: Option<i64>,
) -> Result<Option<f64>, DbError> {
    let (anchor, below) = match (before, after) {
        (None, None) => return Ok(None),
        (Some(_), Some(_)) => return Err(DbError::invalid(json!({"error": "before_or_after"}))),
        (Some(row), None) => (row, false),
        (None, Some(row)) => (row, true),
    };
    if Some(anchor) == moving {
        return Err(DbError::invalid(json!({"error": "anchor_is_row"})));
    }
    for _ in 0..2 {
        let at: Option<f64> =
            sqlx::query_scalar("SELECT position FROM db_rows WHERE table_id = $1 AND page_id = $2")
                .bind(table)
                .bind(anchor)
                .fetch_optional(&mut *db)
                .await?;
        let at =
            at.ok_or_else(|| DbError::invalid(json!({"error": "unknown_row", "row_id": anchor})))?;
        let neighbour: Option<f64> = sqlx::query_scalar(if below {
            "SELECT min(position) FROM db_rows
              WHERE table_id = $1 AND position > $2 AND page_id IS DISTINCT FROM $3"
        } else {
            "SELECT max(position) FROM db_rows
              WHERE table_id = $1 AND position < $2 AND page_id IS DISTINCT FROM $3"
        })
        .bind(table)
        .bind(at)
        .bind(moving)
        .fetch_one(&mut *db)
        .await?;
        let position = match neighbour {
            Some(other) => (at + other) / 2.0,
            None if below => at + 1.0,
            None => at - 1.0,
        };
        if position != at && neighbour != Some(position) {
            return Ok(Some(position));
        }
        // Hết chỗ chia đôi: đánh số lại 1, 2, 3… theo thứ tự hiện tại rồi tính lại.
        sqlx::query(
            "UPDATE db_rows r SET position = o.n FROM (
                 SELECT page_id, row_number() OVER (ORDER BY position, page_id) AS n
                 FROM db_rows WHERE table_id = $1) o
             WHERE r.page_id = o.page_id",
        )
        .bind(table)
        .execute(&mut *db)
        .await?;
    }
    Err(DbError::invalid(json!({"error": "cannot_place_row"})))
}

/// Giá trị đã kiểm kiểu, sẵn sàng ghi. `None` nghĩa là ô trống.
type Writes = Vec<(i64, Option<Value>)>;

/// Kiểm toàn bộ giá trị trước khi ghi, nên một giá trị sai kiểu làm cả yêu cầu không ghi gì.
fn checked_writes(columns: &[ColumnRow], cells: &Map<String, Value>) -> Result<Writes, DbError> {
    let mut writes = Writes::new();
    for (key, value) in cells {
        let id: i64 = key
            .parse()
            .map_err(|_| DbError::invalid(json!({"error": "unknown_column", "column": key})))?;
        let column = columns
            .iter()
            .find(|column| column.id == id)
            .ok_or_else(|| DbError::invalid(json!({"error": "unknown_column", "column_id": id})))?;
        if value.is_null() {
            if column.required {
                return Err(DbError::invalid(json!({
                    "error": "required_column",
                    "column_id": column.id,
                    "column": column.name,
                })));
            }
            writes.push((id, None));
            continue;
        }
        if !column.kind.accepts(value) {
            return Err(DbError::invalid(json!({
                "error": "wrong_type",
                "column_id": column.id,
                "column": column.name,
                "expected": column.kind.as_str(),
                "got": ColumnKind::describe(value),
            })));
        }
        writes.push((id, Some(value.clone())));
    }
    Ok(writes)
}

async fn apply_writes(db: &mut PgConnection, row: i64, writes: &Writes) -> Result<(), DbError> {
    for (column, value) in writes {
        match value {
            Some(value) => {
                sqlx::query(
                    "INSERT INTO db_cells(row_id, column_id, value) VALUES ($1, $2, $3)
                     ON CONFLICT (row_id, column_id) DO UPDATE SET value = EXCLUDED.value",
                )
                .bind(row)
                .bind(column)
                .bind(value)
                .execute(&mut *db)
                .await?;
            }
            // Ô trống là không có hàng trong `db_cells`, khác với giá trị `false`.
            None => {
                sqlx::query("DELETE FROM db_cells WHERE row_id = $1 AND column_id = $2")
                    .bind(row)
                    .bind(column)
                    .execute(&mut *db)
                    .await?;
            }
        }
    }
    Ok(())
}

/// Giá trị `group` của một yêu cầu kéo thả, dịch về cột xếp nhóm của chế độ xem.
async fn group_write(
    db: &mut PgConnection,
    table: i64,
    columns: &[ColumnRow],
    view: Option<i64>,
    group: Option<&Value>,
) -> Result<Writes, DbError> {
    let Some(group) = group else {
        return Ok(Writes::new());
    };
    let view = view.ok_or_else(|| DbError::invalid(json!({"error": "group_needs_view"})))?;
    let view = load_view(db, table, view).await?;
    let column = view
        .group_by
        .ok_or_else(|| DbError::invalid(json!({"error": "view_has_no_group_field"})))?;
    let mut cells = Map::new();
    // Nhóm kanban theo người mang mã một người: ghi vào ô thành mảng một phần tử.
    let wanted = match (columns.iter().find(|c| c.id == column), group) {
        (Some(c), Value::Number(_)) if c.kind == ColumnKind::Person => json!([group]),
        _ => group.clone(),
    };
    cells.insert(column.to_string(), wanted);
    checked_writes(columns, &cells)
}

async fn create_row(
    db: &mut PgConnection,
    table: i64,
    user: i64,
    body: &[u8],
) -> Result<Value, DbError> {
    let input: RowInput = decode(body)?;
    let columns = load_columns(&mut *db, table).await?;
    let mut writes = checked_writes(&columns, &input.cells)?;
    writes.extend(group_write(&mut *db, table, &columns, input.view, input.group.as_ref()).await?);
    compute::check_relation_writes(&mut *db, user, &columns, &writes).await?;
    compute::check_person_writes(&mut *db, table, &columns, &writes).await?;
    let position = row_position(&mut *db, table, None, input.before, input.after).await?;
    let title = input.title.unwrap_or_default();
    if title.chars().count() > 512 {
        return Err(DbError::invalid(json!({"error": "title_too_long"})));
    }
    // Hàng là một trang con thật sự: thừa kế quyền của trang bảng và mở ra được như trang.
    let row: i64 = sqlx::query_scalar(
        "WITH created AS (
             INSERT INTO pages (workspace_id, parent_id, title, created_by)
             SELECT workspace_id, id, $2, $3 FROM pages WHERE id = $1
             RETURNING id
         ), inserted AS (
             INSERT INTO db_rows (page_id, table_id, position)
             SELECT id, $1, COALESCE($4::float8,
                 (SELECT COALESCE(max(position), 0) + 1 FROM db_rows WHERE table_id = $1))
             FROM created RETURNING page_id
         ), first_block AS (
             INSERT INTO page_blocks (page_id, content) SELECT page_id, '' FROM inserted
             RETURNING page_id
         )
         SELECT page_id FROM inserted",
    )
    .bind(table)
    .bind(&title)
    .bind(user)
    .bind(position)
    .fetch_optional(&mut *db)
    .await?
    .ok_or(ApiError::NotFound)?;
    apply_writes(&mut *db, row, &writes).await?;
    let after = cells_of(&mut *db, row).await?;
    let follow = automation::run(&mut *db, table, row, user, &columns, true, &Map::new(), &after).await?;
    apply_writes(&mut *db, row, &follow).await?;
    notify_assignments(&mut *db, row, user, &columns, &Map::new()).await?;
    read_row(db, table, row, user).await
}

/// Báo cho từng người vừa được thêm vào một ô Người (so với `before`), trừ người tự giao cho mình.
/// Việc xếp vào hộp thư đi nằm trong giao dịch ghi hàng: hàng ghi được thì thông báo chắc chắn có.
async fn notify_assignments(
    db: &mut PgConnection,
    row: i64,
    actor: i64,
    columns: &[ColumnRow],
    before: &Map<String, Value>,
) -> Result<(), DbError> {
    let people: Vec<&ColumnRow> = columns.iter().filter(|c| c.kind == ColumnKind::Person).collect();
    if people.is_empty() {
        return Ok(());
    }
    let after = cells_of(&mut *db, row).await?;
    let ids = |cells: &Map<String, Value>, column: i64| -> Vec<i64> {
        cells
            .get(&column.to_string())
            .and_then(Value::as_array)
            .map(|list| list.iter().filter_map(Value::as_i64).collect())
            .unwrap_or_default()
    };
    for column in people {
        let old = ids(before, column.id);
        for user in ids(&after, column.id).into_iter().filter(|u| *u != actor && !old.contains(u)) {
            sqlx::query(
                "INSERT INTO notification_outbox (event_key, recipient_id, page_id, comment_id, actor_id, message)
                 SELECT 'assign:' || $1 || ':' || $2 || ':' || $3 || ':'
                            || floor(extract(epoch from clock_timestamp()) * 1000000)::text,
                        $3, $1, NULL, $4,
                        'Bạn được giao việc “' || COALESCE(NULLIF(p.title, ''), 'Không tên') || '” (' || $5 || ')'
                   FROM pages p WHERE p.id = $1",
            )
            .bind(row)
            .bind(column.id)
            .bind(user)
            .bind(actor)
            .bind(&column.name)
            .execute(&mut *db)
            .await?;
        }
    }
    Ok(())
}

/// Các ô của một hàng (khoá là mã cột dạng chuỗi) — để so trước / sau cho luật tự động.
async fn cells_of(db: &mut PgConnection, row: i64) -> Result<Map<String, Value>, DbError> {
    let value: Value = sqlx::query_scalar(
        "SELECT COALESCE(jsonb_object_agg(column_id::text, value), '{}'::jsonb) FROM db_cells WHERE row_id = $1",
    )
    .bind(row)
    .fetch_one(db)
    .await?;
    Ok(value.as_object().cloned().unwrap_or_default())
}

async fn read_row(db: &mut PgConnection, table: i64, row: i64, user: i64) -> Result<Value, DbError> {
    let mut value: Value = sqlx::query_scalar(
        "SELECT jsonb_build_object(
             'id', r.page_id, 'title', p.title, 'table', r.table_id,
             'trashed', p.deleted_at IS NOT NULL,
             'cells', COALESCE((SELECT jsonb_object_agg(c.column_id::text, c.value)
                 FROM db_cells c WHERE c.row_id = r.page_id), '{}'::jsonb))
         FROM db_rows r JOIN pages p ON p.id = r.page_id
         WHERE r.page_id = $1 AND r.table_id = $2",
    )
    .bind(row)
    .bind(table)
    .fetch_optional(&mut *db)
    .await?
    .ok_or(ApiError::NotFound)?;
    let columns = load_columns(&mut *db, table).await?;
    compute::enrich(&mut *db, user, &columns, std::slice::from_mut(&mut value)).await?;
    Ok(value)
}

async fn update_row(
    db: &mut PgConnection,
    table: i64,
    row: i64,
    user: i64,
    body: &[u8],
) -> Result<Value, DbError> {
    let input: RowInput = decode(body)?;
    let columns = load_columns(&mut *db, table).await?;
    let mut writes = checked_writes(&columns, &input.cells)?;
    writes.extend(group_write(&mut *db, table, &columns, input.view, input.group.as_ref()).await?);
    compute::check_relation_writes(&mut *db, user, &columns, &writes).await?;
    compute::check_person_writes(&mut *db, table, &columns, &writes).await?;
    let before = cells_of(&mut *db, row).await?;
    if let Some(title) = &input.title {
        sqlx::query("UPDATE pages SET title = $2, updated_at = now() WHERE id = $1")
            .bind(row)
            .bind(title)
            .execute(&mut *db)
            .await?;
    }
    apply_writes(&mut *db, row, &writes).await?;
    let after = cells_of(&mut *db, row).await?;
    let follow = automation::run(&mut *db, table, row, user, &columns, false, &before, &after).await?;
    apply_writes(&mut *db, row, &follow).await?;
    notify_assignments(&mut *db, row, user, &columns, &before).await?;
    if let Some(position) =
        row_position(&mut *db, table, Some(row), input.before, input.after).await?
    {
        sqlx::query("UPDATE db_rows SET position = $2 WHERE page_id = $1")
            .bind(row)
            .bind(position)
            .execute(&mut *db)
            .await?;
    }
    read_row(db, table, row, user).await
}

// ---------------------------------------------------------------------------- chế độ xem

#[derive(Clone, Debug)]
struct ViewRow {
    id: i64,
    name: String,
    kind: String,
    group_by: Option<i64>,
    hidden_columns: Vec<i64>,
    column_order: Vec<i64>,
    filter: Option<Filter>,
    sorts: Vec<Sort>,
    /// Cột ngày đặt hàng lên lịch / dòng thời gian.
    date_column: Option<i64>,
    /// Cột ngày kết thúc của dòng thời gian (không bắt buộc).
    end_column: Option<i64>,
}

impl ViewRow {
    fn describe(&self) -> Value {
        json!({
            "id": self.id,
            "name": self.name,
            "kind": self.kind,
            "group_by": self.group_by,
            "hidden_columns": self.hidden_columns,
            "column_order": self.column_order,
            "filter": self.filter,
            "sorts": self.sorts,
            "date_column": self.date_column,
            "end_column": self.end_column,
        })
    }
}

type RawView = (
    i64,
    String,
    String,
    Option<i64>,
    Vec<i64>,
    Vec<i64>,
    Option<Value>,
    Value,
    Option<i64>,
    Option<i64>,
);

fn parse_view(raw: RawView) -> Result<ViewRow, DbError> {
    let (id, name, kind, group_by, hidden_columns, column_order, filter, sorts, date_column, end_column) =
        raw;
    let filter = match filter {
        Some(Value::Null) | None => None,
        Some(value) => Some(serde_json::from_value(value).map_err(|_| {
            ApiError::Database(sqlx::Error::Protocol("bộ lọc đã lưu không đọc được".into()))
        })?),
    };
    let sorts = serde_json::from_value(sorts).map_err(|_| {
        ApiError::Database(sqlx::Error::Protocol(
            "thứ tự sắp xếp đã lưu không đọc được".into(),
        ))
    })?;
    Ok(ViewRow {
        id,
        name,
        kind,
        group_by,
        hidden_columns,
        column_order,
        filter,
        sorts,
        date_column,
        end_column,
    })
}

const VIEW_SELECT: &str = "SELECT id, name, kind, group_by, hidden_columns, column_order,
     filter, sorts, date_column, end_column FROM db_views";

async fn load_views(db: &mut PgConnection, table: i64) -> Result<Vec<ViewRow>, DbError> {
    let raw: Vec<RawView> =
        sqlx::query_as(&format!("{VIEW_SELECT} WHERE table_id = $1 ORDER BY id"))
            .bind(table)
            .fetch_all(db)
            .await?;
    raw.into_iter().map(parse_view).collect()
}

async fn load_view(db: &mut PgConnection, table: i64, view: i64) -> Result<ViewRow, DbError> {
    let raw: Option<RawView> =
        sqlx::query_as(&format!("{VIEW_SELECT} WHERE table_id = $1 AND id = $2"))
            .bind(table)
            .bind(view)
            .fetch_optional(db)
            .await?;
    parse_view(raw.ok_or(ApiError::NotFound)?)
}

#[derive(Deserialize, Default)]
struct ViewInput {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    kind: Option<String>,
    #[serde(default, deserialize_with = "present")]
    group_by: Option<Option<i64>>,
    #[serde(default)]
    hidden_columns: Option<Vec<i64>>,
    #[serde(default)]
    column_order: Option<Vec<i64>>,
    #[serde(default, deserialize_with = "present")]
    filter: Option<Option<Filter>>,
    #[serde(default)]
    sorts: Option<Vec<Sort>>,
    #[serde(default, deserialize_with = "present")]
    date_column: Option<Option<i64>>,
    #[serde(default, deserialize_with = "present")]
    end_column: Option<Option<i64>>,
}

/// Phân biệt "không gửi trường" (`None`) với "gửi `null`" (`Some(None)`).
///
/// Chỉ `#[serde(default)]` thì `null` cũng thành `None`, nên không có cách nào **xoá** bộ lọc hay
/// bỏ nhóm: gửi `"filter": null` bị hiểu là "giữ nguyên". Có hàm này thì trường vắng mặt vẫn rơi
/// vào `default` (`None`), còn trường có mặt — kể cả `null` — luôn thành `Some(...)`.
fn present<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}

const VIEW_KINDS: &[&str] = &["table", "kanban", "list", "calendar", "gallery", "timeline"];

/// Kiểm một cấu hình chế độ xem đã hợp nhất. Kanban không hiện được khi chưa có trường
/// xếp nhóm dùng được, nên yêu cầu bị từ chối kèm danh sách cột chọn được.
#[allow(clippy::too_many_arguments)]
fn check_view(
    kind: &str,
    date_column: Option<i64>,
    end_column: Option<i64>,
    group_by: Option<i64>,
    hidden: &[i64],
    order: &[i64],
    sorts: &[Sort],
    filter: Option<&Filter>,
    columns: &[ColumnRow],
) -> Result<(), DbError> {
    if !VIEW_KINDS.contains(&kind) {
        return Err(DbError::invalid(
            json!({"error": "unknown_view_kind", "kind": kind, "supported": VIEW_KINDS}),
        ));
    }
    let suitable = || {
        columns
            .iter()
            .filter(|column| column.kind.groupable())
            .map(ColumnRow::describe)
            .collect::<Vec<_>>()
    };
    if let Some(group_by) = group_by {
        let column = columns
            .iter()
            .find(|column| column.id == group_by)
            .ok_or_else(|| {
                DbError::invalid(json!({"error": "unknown_column", "column_id": group_by}))
            })?;
        if !column.kind.groupable() {
            return Err(DbError::invalid(json!({
                "error": "group_field_unsuitable",
                "column_id": group_by,
                "column_kind": column.kind.as_str(),
                "suitable_columns": suitable(),
            })));
        }
    } else if kind == "kanban" {
        return Err(DbError::invalid(json!({
            "error": "group_field_required",
            "kind": "kanban",
            "suitable_columns": suitable(),
        })));
    }
    // Lịch và dòng thời gian đặt hàng theo một cột ngày; không có cột ngày thì không có gì để vẽ.
    let dates = || {
        columns
            .iter()
            .filter(|column| column.kind == ColumnKind::Date)
            .map(ColumnRow::describe)
            .collect::<Vec<_>>()
    };
    let date_ok = |id: i64| {
        columns
            .iter()
            .any(|column| column.id == id && column.kind == ColumnKind::Date)
    };
    if matches!(kind, "calendar" | "timeline") {
        match date_column {
            None => {
                return Err(DbError::invalid(json!({
                    "error": "date_field_required", "kind": kind, "suitable_columns": dates(),
                })))
            }
            Some(id) if !date_ok(id) => {
                return Err(DbError::invalid(json!({
                    "error": "date_field_unsuitable", "column_id": id, "suitable_columns": dates(),
                })))
            }
            _ => {}
        }
    }
    if let Some(id) = end_column {
        if kind != "timeline" || !date_ok(id) {
            return Err(DbError::invalid(json!({
                "error": "end_field_unsuitable", "column_id": id, "suitable_columns": dates(),
            })));
        }
    }
    for id in hidden
        .iter()
        .chain(order)
        .chain(sorts.iter().map(|s| &s.column))
    {
        if !columns.iter().any(|column| column.id == *id) {
            return Err(DbError::invalid(
                json!({"error": "unknown_column", "column_id": id}),
            ));
        }
    }
    for id in filter.map(Filter::column_ids).unwrap_or_default() {
        if columns.iter().any(|c| c.id == id && !c.kind.filterable()) {
            return Err(DbError::invalid(
                json!({"error": "column_not_filterable", "column_id": id}),
            ));
        }
    }
    for sort in sorts {
        if columns.iter().any(|c| c.id == sort.column && !c.kind.sortable()) {
            return Err(DbError::invalid(
                json!({"error": "column_not_sortable", "column_id": sort.column}),
            ));
        }
    }
    if sorts.len() > query::MAX_SORTS {
        return Err(DbError::invalid(
            json!({"error": "too_many_sorts", "limit": query::MAX_SORTS}),
        ));
    }
    Ok(())
}

async fn create_view(db: &mut PgConnection, table: i64, body: &[u8]) -> Result<Value, DbError> {
    let input: ViewInput = decode(body)?;
    let columns = load_columns(&mut *db, table).await?;
    let kind = input.kind.unwrap_or_else(|| "table".to_string());
    let group_by = input.group_by.flatten();
    let hidden = input.hidden_columns.unwrap_or_default();
    let order = input.column_order.unwrap_or_default();
    let sorts = input.sorts.unwrap_or_default();
    let filter = input.filter.flatten();
    let date_column = input.date_column.flatten();
    let end_column = input.end_column.flatten();
    check_view(&kind, date_column, end_column, group_by, &hidden, &order, &sorts, filter.as_ref(), &columns)?;
    let name = input.name.unwrap_or_else(|| kind.clone());
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO db_views(table_id, name, kind, group_by, hidden_columns, column_order,
             filter, sorts, date_column, end_column)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) RETURNING id",
    )
    .bind(table)
    .bind(&name)
    .bind(&kind)
    .bind(group_by)
    .bind(&hidden)
    .bind(&order)
    .bind(filter.as_ref().map(|filter| json!(filter)))
    .bind(json!(sorts))
    .bind(date_column)
    .bind(end_column)
    .fetch_one(&mut *db)
    .await?;
    Ok(load_view(db, table, id).await?.describe())
}

async fn update_view(
    db: &mut PgConnection,
    table: i64,
    view: i64,
    body: &[u8],
) -> Result<Value, DbError> {
    let input: ViewInput = decode(body)?;
    let columns = load_columns(&mut *db, table).await?;
    let current = load_view(&mut *db, table, view).await?;
    let kind = input.kind.unwrap_or_else(|| current.kind.clone());
    let group_by = match input.group_by {
        Some(value) => value,
        None => current.group_by,
    };
    let hidden = input.hidden_columns.unwrap_or(current.hidden_columns);
    let order = input.column_order.unwrap_or(current.column_order);
    let sorts = input.sorts.unwrap_or(current.sorts);
    let filter = match input.filter {
        Some(value) => value,
        None => current.filter,
    };
    let date_column = match input.date_column {
        Some(value) => value,
        None => current.date_column,
    };
    let end_column = match input.end_column {
        Some(value) => value,
        None => current.end_column,
    };
    check_view(&kind, date_column, end_column, group_by, &hidden, &order, &sorts, filter.as_ref(), &columns)?;
    let name = input.name.unwrap_or(current.name);
    sqlx::query(
        "UPDATE db_views SET name = $2, kind = $3, group_by = $4, hidden_columns = $5,
             column_order = $6, filter = $7, sorts = $8, date_column = $9, end_column = $10
         WHERE id = $1",
    )
    .bind(view)
    .bind(&name)
    .bind(&kind)
    .bind(group_by)
    .bind(&hidden)
    .bind(&order)
    .bind(filter.as_ref().map(|filter| json!(filter)))
    .bind(json!(sorts))
    .bind(date_column)
    .bind(end_column)
    .execute(&mut *db)
    .await?;
    Ok(load_view(db, table, view).await?.describe())
}

async fn view_rows(
    db: &mut PgConnection,
    table: i64,
    view: i64,
    user: i64,
    params: &Params,
) -> Result<Value, DbError> {
    let columns = load_columns(&mut *db, table).await?;
    let view = load_view(&mut *db, table, view).await?;
    let known = index(&columns);
    let cursor = params.cursor.as_deref().map(Cursor::decode).transpose()?;
    let request = RowQuery {
        table,
        user,
        columns: &known,
        filter: view.filter.as_ref(),
        sorts: &view.sorts,
        limit: params.limit.unwrap_or(50),
        cursor: cursor.as_ref(),
    };
    let count = request.count(&mut *db).await?;
    let (mut rows, next) = request.page(&mut *db).await?;
    compute::enrich(&mut *db, user, &columns, &mut rows).await?;
    let hidden: Vec<String> = view
        .hidden_columns
        .iter()
        .map(|id| id.to_string())
        .collect();
    for row in &mut rows {
        if let Some(cells) = row.get_mut("cells").and_then(Value::as_object_mut) {
            for id in &hidden {
                cells.remove(id);
            }
        }
    }
    let groups = match view.group_by {
        Some(id) => {
            let column = known
                .get(&id)
                .copied()
                .ok_or_else(|| DbError::invalid(json!({"error": "unknown_column"})))?;
            Some(request.groups(&mut *db, column).await?)
        }
        None => None,
    };
    let visible: Vec<Value> = columns
        .iter()
        .filter(|column| !view.hidden_columns.contains(&column.id))
        .map(ColumnRow::describe)
        .collect();
    Ok(json!({
        "view": view.describe(),
        "visible_columns": visible,
        "count": count,
        "rows": rows,
        "next_cursor": next,
        "groups": groups,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::Body,
        http::{Method, Request},
    };
    use tower::ServiceExt;

    #[tokio::test]
    async fn every_database_route_refuses_an_unauthenticated_request() {
        let app = crate::app(AppState::new(None));
        for route in ROUTES {
            let method = match route.method {
                MethodFilter::GET => Method::GET,
                MethodFilter::POST => Method::POST,
                MethodFilter::PATCH => Method::PATCH,
                MethodFilter::DELETE => Method::DELETE,
                _ => panic!("Chưa kiểm phương thức cho {}", route.path),
            };
            let uri = route
                .path
                .split('/')
                .map(|part| if part.starts_with(':') { "1" } else { part })
                .collect::<Vec<_>>()
                .join("/");
            let request = Request::builder()
                .method(method)
                .uri(uri)
                .body(Body::empty())
                .unwrap();
            let response = app.clone().oneshot(request).await.unwrap();
            assert_eq!(
                response.status(),
                StatusCode::SERVICE_UNAVAILABLE,
                "{}",
                route.path
            );
        }
    }

    fn date_columns() -> Vec<ColumnRow> {
        vec![
            ColumnRow { id: 1, name: "Tên".into(), kind: ColumnKind::Text, required: false, config: json!({}) },
            ColumnRow { id: 2, name: "Bắt đầu".into(), kind: ColumnKind::Date, required: false, config: json!({}) },
            ColumnRow { id: 3, name: "Kết thúc".into(), kind: ColumnKind::Date, required: false, config: json!({}) },
        ]
    }

    #[test]
    fn calendar_and_timeline_need_a_date_column() {
        let columns = date_columns();
        for kind in ["calendar", "timeline"] {
            let none = check_view(kind, None, None, None, &[], &[], &[], None, &columns).unwrap_err();
            assert!(format!("{none:?}").contains("date_field_required"), "{kind}");
            let text = check_view(kind, Some(1), None, None, &[], &[], &[], None, &columns).unwrap_err();
            assert!(format!("{text:?}").contains("date_field_unsuitable"), "{kind}");
            assert!(check_view(kind, Some(2), None, None, &[], &[], &[], None, &columns).is_ok());
        }
        // Thư viện thì không cần cột nào.
        assert!(check_view("gallery", None, None, None, &[], &[], &[], None, &columns).is_ok());
    }

    #[test]
    fn only_a_timeline_takes_an_end_date_and_it_must_be_a_date_column() {
        let columns = date_columns();
        assert!(check_view("timeline", Some(2), Some(3), None, &[], &[], &[], None, &columns).is_ok());
        assert!(check_view("calendar", Some(2), Some(3), None, &[], &[], &[], None, &columns).is_err());
        assert!(check_view("timeline", Some(2), Some(1), None, &[], &[], &[], None, &columns).is_err());
    }

    #[test]
    fn a_kanban_view_without_a_group_field_names_the_columns_it_could_use() {
        let columns = vec![
            ColumnRow {
                id: 1,
                name: "Trạng thái".into(),
                kind: ColumnKind::Select,
                required: false,
                config: json!({}),
            },
            ColumnRow {
                id: 2,
                name: "Điểm".into(),
                kind: ColumnKind::Number,
                required: false,
                config: json!({}),
            },
        ];
        let error = check_view("kanban", None, None, None, &[], &[], &[], None, &columns).unwrap_err();
        let DbError::Invalid(detail) = error else {
            panic!("phải là từ chối vì thiếu trường xếp nhóm");
        };
        assert_eq!(detail["error"], "group_field_required");
        assert_eq!(detail["suitable_columns"].as_array().unwrap().len(), 1);
    }
}
