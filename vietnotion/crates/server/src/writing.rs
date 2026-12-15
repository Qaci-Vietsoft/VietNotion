//! Trợ lý viết, tóm tắt và dịch ngay trong trang, trên phần người dùng chọn.
//!
//! Luồng đi theo đúng đặc tả `ai/in-page-writing`:
//!
//! 1. Người dùng chọn một số khối rồi yêu cầu một việc (viết tiếp / tóm tắt / dịch).
//! 2. Hệ thống chỉ lấy những khối người đó **được quyền xem**, rồi gửi qua
//!    [`llm_gateway::Gateway`] — cửa duy nhất tới mô hình, luôn che định danh trước.
//! 3. Kết quả chỉ nằm ở bản xem trước; trang chưa đổi một byte nào.
//! 4. Người dùng chấp nhận thì kết quả được chèn thành khối, và lần chèn đó hoàn tác được;
//!    từ chối thì trang vẫn y nguyên.

use std::time::Duration;

use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::post,
    Json, Router,
};
use llm_gateway::{Gateway, GatewayError, Task};
use pii_shield::ShieldSession;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::{PgConnection, PgPool, Postgres, Transaction};

use crate::{
    permissions::{authorize, PageRole},
    ApiError, AppState,
};

/// Thời gian chờ mặc định cho một lần gọi mô hình.
pub const DEFAULT_MODEL_TIMEOUT: Duration = Duration::from_secs(20);
/// Mô hình thật chạy trên CPU: một lần gọi có thể mất vài chục giây, cộng thời gian khởi động.
pub const REAL_MODEL_TIMEOUT: Duration = Duration::from_secs(180);

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route("/api/pages/:page/ai/suggestions", post(create_suggestion))
        .route(
            "/api/pages/:page/ai/suggestions/:suggestion/accept",
            post(accept_suggestion),
        )
        .route(
            "/api/pages/:page/ai/suggestions/:suggestion/reject",
            post(reject_suggestion),
        )
        .route("/api/pages/:page/ai/edits/:edit/undo", post(undo_edit))
}

/// Lỗi của luồng viết trong trang. Mọi nhánh đều để nội dung trang y nguyên.
enum WritingError {
    Api(ApiError),
    /// Vùng chọn rỗng hoặc không có khối nào người dùng được xem.
    EmptySelection,
    /// Lớp che định danh lỗi: yêu cầu đã dừng, không byte nào rời hệ thống.
    ShieldFailed(String),
    /// Mô hình quá thời gian chờ.
    Timeout(String),
    /// Mô hình không trả lời được.
    ModelFailed(String),
    /// Bản xem trước không còn ở trạng thái chờ (đã chấp nhận hoặc đã từ chối).
    NotPending,
    /// Lần chèn này đã được hoàn tác trước đó.
    AlreadyUndone,
}

impl From<ApiError> for WritingError {
    fn from(error: ApiError) -> Self {
        Self::Api(error)
    }
}

impl From<sqlx::Error> for WritingError {
    fn from(error: sqlx::Error) -> Self {
        Self::Api(ApiError::Database(error))
    }
}

impl From<GatewayError> for WritingError {
    fn from(error: GatewayError) -> Self {
        let message = error.to_string();
        match error {
            GatewayError::Shield(_) => Self::ShieldFailed(message),
            GatewayError::Timeout(_) => Self::Timeout(message),
            GatewayError::Provider(_) => Self::ModelFailed(message),
        }
    }
}

impl IntoResponse for WritingError {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            Self::Api(error) => return error.into_response(),
            Self::EmptySelection => (
                StatusCode::BAD_REQUEST,
                "Vùng chọn rỗng hoặc không có phần nào bạn được quyền xem".to_string(),
            ),
            Self::ShieldFailed(message) => (StatusCode::INTERNAL_SERVER_ERROR, message),
            Self::Timeout(message) => (StatusCode::GATEWAY_TIMEOUT, message),
            Self::ModelFailed(message) => (StatusCode::BAD_GATEWAY, message),
            Self::NotPending => (
                StatusCode::CONFLICT,
                "Bản xem trước này không còn ở trạng thái chờ".to_string(),
            ),
            Self::AlreadyUndone => (
                StatusCode::CONFLICT,
                "Lần chèn này đã được hoàn tác".to_string(),
            ),
        };
        (status, Json(json!({"error": message}))).into_response()
    }
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Operation {
    Write,
    Summarize,
    Translate,
}

impl Operation {
    fn as_str(self) -> &'static str {
        match self {
            Self::Write => "write",
            Self::Summarize => "summarize",
            Self::Translate => "translate",
        }
    }

    fn task(self, target_language: Option<String>) -> Task {
        match self {
            Self::Write => Task::Write,
            Self::Summarize => Task::Summarize,
            Self::Translate => Task::Translate {
                target_language: target_language.unwrap_or_else(|| "vi".to_string()),
            },
        }
    }
}

#[derive(Deserialize)]
struct SuggestionRequest {
    operation: Operation,
    /// Các khối người dùng đã chọn, theo thứ tự nào cũng được.
    block_ids: Vec<i64>,
    target_language: Option<String>,
}

/// Một yêu cầu đã xác thực, đã mở giao dịch và đã có cửa gọi mô hình.
struct Request<'a> {
    pool: &'a PgPool,
    gateway: &'a Gateway,
    user: i64,
}

impl<'a> Request<'a> {
    async fn open(state: &'a AppState, headers: &HeaderMap) -> Result<Self, WritingError> {
        let user = state.user(headers).await?;
        let pool = state.db.as_ref().ok_or(ApiError::Unavailable)?;
        let gateway = state.ai.as_deref().ok_or(ApiError::Unavailable)?;
        Ok(Self {
            pool,
            gateway,
            user,
        })
    }

    /// Mở giao dịch cùng mức tách biệt mà các đường đọc ghi khác đang dùng.
    async fn begin(&self) -> Result<Transaction<'_, Postgres>, WritingError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE")
            .execute(&mut *tx)
            .await?;
        Ok(tx)
    }
}

/// Một khối trong vùng chọn, kèm kết luận quyền xem.
struct SelectedBlock {
    id: i64,
    content: String,
    visible: bool,
}

/// Lấy các khối được chọn trong phạm vi trang và cây con của nó, kèm kết luận quyền xem
/// lấy từ đúng hàm kiểm quyền dùng chung (`effective_role`).
async fn selected_blocks(
    db: &mut PgConnection,
    page: i64,
    user: i64,
    requested: &[i64],
) -> Result<Vec<SelectedBlock>, WritingError> {
    let rows: Vec<(i64, String, bool)> = sqlx::query_as(
        "WITH RECURSIVE tree AS (
             SELECT id FROM pages WHERE id = $1
             UNION
             SELECT p.id FROM pages p JOIN tree t ON p.parent_id = t.id
         )
         SELECT b.id, b.content, effective_role(b.page_id, $2) IS NOT NULL
         FROM page_blocks b JOIN tree ON tree.id = b.page_id
         WHERE b.id = ANY($3) ORDER BY b.id",
    )
    .bind(page)
    .bind(user)
    .bind(requested)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, content, visible)| SelectedBlock {
            id,
            content,
            visible,
        })
        .collect())
}

async fn create_suggestion(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(page): Path<i64>,
    Json(input): Json<SuggestionRequest>,
) -> Result<Json<Value>, WritingError> {
    let request = Request::open(&state, &headers).await?;

    // Xem trước chỉ cần quyền xem; chỉ bước chấp nhận mới cần quyền sửa.
    let mut tx = request.begin().await?;
    authorize(&mut tx, page, request.user, PageRole::Viewer).await?;
    let blocks = selected_blocks(&mut tx, page, request.user, &input.block_ids).await?;
    tx.commit().await?;

    let (visible, hidden): (Vec<_>, Vec<_>) = blocks.iter().partition(|b| b.visible);
    let sent_ids: Vec<i64> = visible.iter().map(|b| b.id).collect();
    // Mọi khối không gửi đi đều được nói rõ: khối bị giới hạn quyền, và khối không thuộc
    // cây trang này.
    let mut skipped_ids: Vec<i64> = hidden.iter().map(|b| b.id).collect();
    skipped_ids.extend(
        input
            .block_ids
            .iter()
            .copied()
            .filter(|id| !blocks.iter().any(|b| b.id == *id)),
    );
    skipped_ids.sort_unstable();
    skipped_ids.dedup();

    if sent_ids.is_empty() {
        return Err(WritingError::EmptySelection);
    }

    let selection = visible
        .iter()
        .map(|b| b.content.as_str())
        .collect::<Vec<_>>()
        .join("\n");

    // Bảng ánh xạ chỗ giữ sống trong `session`: chỉ ở bộ nhớ, và bị xoá khi hàm này kết
    // thúc. Nó không bao giờ được ghi vào cơ sở dữ liệu hay nhật ký.
    let mut session = ShieldSession::new();
    let task = input.operation.task(input.target_language);
    let completion = request
        .gateway
        .send(&mut session, task, &selection)
        .await
        .map_err(WritingError::from)?;
    session.end();

    let mut tx = request.begin().await?;
    authorize(&mut tx, page, request.user, PageRole::Viewer).await?;
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO ai_suggestions
             (page_id, requested_by, operation, prompt_sent, preview, source_block_ids)
         VALUES ($1, $2, $3::ai_writing_operation, $4, $5, $6) RETURNING id",
    )
    .bind(page)
    .bind(request.user)
    .bind(input.operation.as_str())
    .bind(&completion.prompt_sent)
    .bind(&completion.text)
    .bind(&sent_ids)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(Json(json!({
        "id": id,
        "operation": input.operation.as_str(),
        "status": "pending",
        "preview": completion.text,
        "prompt_sent": completion.prompt_sent,
        "blocks_sent": sent_ids,
        "blocks_skipped": skipped_ids,
    })))
}

/// Khoá bản xem trước đang chờ của chính người gọi.
async fn lock_pending(
    db: &mut PgConnection,
    page: i64,
    suggestion: i64,
    user: i64,
) -> Result<String, WritingError> {
    let row: Option<(String, String)> = sqlx::query_as(
        "SELECT status::text, preview FROM ai_suggestions
         WHERE id = $1 AND page_id = $2 AND requested_by = $3 FOR UPDATE",
    )
    .bind(suggestion)
    .bind(page)
    .bind(user)
    .fetch_optional(db)
    .await?;
    match row {
        None => Err(ApiError::NotFound.into()),
        Some((status, _)) if status != "pending" => Err(WritingError::NotPending),
        Some((_, preview)) => Ok(preview),
    }
}

async fn accept_suggestion(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((page, suggestion)): Path<(i64, i64)>,
) -> Result<Json<Value>, WritingError> {
    let request = Request::open(&state, &headers).await?;
    let mut tx = request.begin().await?;
    // Ghi vào trang cần quyền sửa, lấy từ cùng hàm kiểm quyền dùng chung.
    authorize(&mut tx, page, request.user, PageRole::Editor).await?;
    let preview = lock_pending(&mut tx, page, suggestion, request.user).await?;

    let lines: Vec<String> = preview.lines().map(str::to_string).collect();
    let inserted: Vec<i64> = sqlx::query_scalar(
        // Chữ AI viết nối vào **cuối** trang (trước đây vị trí mặc định 0 đưa nó lên đầu trang).
        "INSERT INTO page_blocks (page_id, content, position)
         SELECT $1, line, (SELECT coalesce(max(position), 0) FROM page_blocks WHERE page_id = $1) + ord
           FROM unnest($2::text[]) WITH ORDINALITY AS t(line, ord) ORDER BY ord
         RETURNING id",
    )
    .bind(page)
    .bind(&lines)
    .fetch_all(&mut *tx)
    .await?;

    let edit: i64 = sqlx::query_scalar(
        "INSERT INTO ai_page_edits (suggestion_id, page_id, inserted_block_ids, created_by)
         VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind(suggestion)
    .bind(page)
    .bind(&inserted)
    .bind(request.user)
    .fetch_one(&mut *tx)
    .await?;

    sqlx::query("UPDATE ai_suggestions SET status = 'accepted' WHERE id = $1")
        .bind(suggestion)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    crate::pages::blocks::content_changed(&state, page, request.user).await;

    Ok(Json(json!({
        "status": "accepted",
        "edit_id": edit,
        "inserted_block_ids": inserted,
    })))
}

async fn reject_suggestion(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((page, suggestion)): Path<(i64, i64)>,
) -> Result<Json<Value>, WritingError> {
    let request = Request::open(&state, &headers).await?;
    let mut tx = request.begin().await?;
    authorize(&mut tx, page, request.user, PageRole::Viewer).await?;
    lock_pending(&mut tx, page, suggestion, request.user).await?;
    // Từ chối không chạm vào `page_blocks`: trang giữ nguyên từng byte.
    sqlx::query("UPDATE ai_suggestions SET status = 'rejected' WHERE id = $1")
        .bind(suggestion)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    Ok(Json(json!({"status": "rejected"})))
}

async fn undo_edit(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((page, edit)): Path<(i64, i64)>,
) -> Result<Json<Value>, WritingError> {
    let request = Request::open(&state, &headers).await?;
    let mut tx = request.begin().await?;
    authorize(&mut tx, page, request.user, PageRole::Editor).await?;

    let row: Option<(Vec<i64>, bool)> = sqlx::query_as(
        "SELECT inserted_block_ids, undone FROM ai_page_edits
         WHERE id = $1 AND page_id = $2 FOR UPDATE",
    )
    .bind(edit)
    .bind(page)
    .fetch_optional(&mut *tx)
    .await?;
    let blocks = match row {
        None => return Err(ApiError::NotFound.into()),
        Some((_, true)) => return Err(WritingError::AlreadyUndone),
        Some((blocks, false)) => blocks,
    };

    sqlx::query("DELETE FROM page_blocks WHERE page_id = $1 AND id = ANY($2)")
        .bind(page)
        .bind(&blocks)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE ai_page_edits SET undone = true WHERE id = $1")
        .bind(edit)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    crate::pages::blocks::content_changed(&state, page, request.user).await;

    Ok(Json(
        json!({"status": "undone", "removed_block_ids": blocks}),
    ))
}
