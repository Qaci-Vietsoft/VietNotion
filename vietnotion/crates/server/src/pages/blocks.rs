//! Soạn thảo theo khối: nội dung trang là chuỗi khối có định danh bền vững, mỗi khối có kiểu,
//! thuộc tính riêng và vị trí là một số thực nên chèn giữa hai khối không phải đánh số lại.

use axum::{
    body::Bytes,
    extract::{Path, State},
    http::HeaderMap,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use sqlx::PgConnection;

use super::{canvas, code, decode, diagram, embeds, handwriting, math, Ctx, Ids, Trash};
use crate::{permissions::PageRole, ApiError, AppState};

/// Các kiểu khối đợt MVP. Trùng với ràng buộc `page_blocks_type_known` trong di trú 0004.
pub const BLOCK_TYPES: &[&str] = &[
    "paragraph",
    "heading",
    "bulleted_list",
    "numbered_list",
    "todo",
    "quote",
    "code",
    "divider",
    "image",
    "table",
    "toggle",
    "callout",
    "math",
    "embed",
    "diagram",
    "handwriting",
    "canvas",
];

/// Mức nhấn mạnh của khối callout: màu nền và biểu tượng đi kèm.
const CALLOUT_LEVELS: &[(&str, &str, &str)] = &[
    ("note", "#eef2ff", "thong-tin"),
    ("warning", "#fff7e6", "canh-bao"),
    ("danger", "#fdecec", "nguy-hiem"),
    ("success", "#eaf7ef", "hoan-thanh"),
];

#[derive(Deserialize)]
pub(crate) struct NewBlock {
    #[serde(rename = "type")]
    pub block_type: String,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub props: Value,
    #[serde(default)]
    pub parent_block_id: Option<i64>,
    /// Chèn ngay sau khối này; không có thì thêm vào cuối.
    #[serde(default)]
    pub after: Option<i64>,
    /// Đặt lên đầu danh sách cùng cấp (bỏ qua `after`). Thiếu cờ này thì không có cách nào chèn
    /// một khối lên đầu trang mà giữ được danh tính các khối phía dưới.
    #[serde(default)]
    pub first: bool,
}

#[derive(Deserialize)]
struct BlockPatch {
    #[serde(rename = "type", default)]
    block_type: Option<String>,
    #[serde(default)]
    content: Option<String>,
    #[serde(default)]
    props: Option<Value>,
}

#[derive(Deserialize)]
struct BlockMove {
    #[serde(default)]
    after: Option<i64>,
    /// Chuyển lên đầu danh sách cùng cấp.
    #[serde(default)]
    first: bool,
    #[serde(default)]
    parent_block_id: Option<i64>,
}

type BlockRow = (i64, String, String, Value, Option<i64>, f64);

fn render(row: BlockRow) -> Value {
    json!({
        "id": row.0,
        "type": row.1,
        "content": row.2,
        "props": row.3,
        "parent_block_id": row.4,
        "position": row.5,
    })
}

const SELECT_BLOCK: &str =
    "SELECT id, block_type, content, props, parent_block_id, position FROM page_blocks";

/// Chuẩn hóa thuộc tính theo kiểu khối. Công thức sai cú pháp không bị từ chối: khối vẫn giữ
/// nguyên văn và mang theo thông báo lỗi để hiện ngay tại khối.
pub(crate) fn normalize(block_type: &str, content: &str, props: &Value) -> Result<Value, ApiError> {
    if !BLOCK_TYPES.contains(&block_type) {
        return Err(ApiError::Rejected(format!(
            "Kiểu khối không được hỗ trợ: {block_type}"
        )));
    }
    let mut props: Map<String, Value> = match props {
        Value::Null => Map::new(),
        Value::Object(map) => map.clone(),
        _ => return Err(ApiError::InvalidInput),
    };
    // Dữ liệu tệp không bao giờ nằm trong nội dung trang, chỉ có tham chiếu tới kho tệp.
    if props.contains_key("bytes") || props.contains_key("data") || content.starts_with("data:") {
        return Err(ApiError::Rejected(
            "Dữ liệu tệp phải nằm ở kho tệp, nội dung trang chỉ giữ tham chiếu".into(),
        ));
    }
    match block_type {
        "heading" => {
            let level = props
                .get("level")
                .and_then(Value::as_i64)
                .unwrap_or(1)
                .clamp(1, 6);
            props.insert("level".into(), json!(level));
        }
        "todo" => {
            let checked = props
                .get("checked")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            props.insert("checked".into(), json!(checked));
        }
        "toggle" => {
            let collapsed = props
                .get("collapsed")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            props.insert("collapsed".into(), json!(collapsed));
        }
        "callout" => {
            let level = props
                .get("level")
                .and_then(Value::as_str)
                .unwrap_or("note")
                .to_string();
            let Some((name, background, icon)) =
                CALLOUT_LEVELS.iter().find(|(name, _, _)| *name == level)
            else {
                return Err(ApiError::Rejected(format!(
                    "Mức nhấn mạnh không được hỗ trợ: {level}"
                )));
            };
            props.insert("level".into(), json!(name));
            props.insert("background".into(), json!(background));
            props.insert("icon".into(), json!(icon));
        }
        "code" => {
            let language = props
                .get("language")
                .and_then(Value::as_str)
                .unwrap_or("plain")
                .to_string();
            // Ngôn ngữ lạ vẫn hiện được mã, chỉ là hiện dạng chữ thuần.
            let highlight = code::resolve(&language).map_or("plain", |lang| lang.name);
            props.insert("language".into(), json!(language));
            props.insert("highlight".into(), json!(highlight));
        }
        "math" => {
            props.insert("latex".into(), json!(content));
            match math::validate(content) {
                Ok(()) => {
                    props.remove("error");
                }
                Err(message) => {
                    props.insert("error".into(), json!(message));
                }
            }
        }
        "diagram" => {
            let engine = props
                .get("engine")
                .and_then(Value::as_str)
                .unwrap_or("mermaid")
                .to_string();
            props.insert("engine".into(), json!(engine));
            match diagram::validate(&engine, content) {
                Ok(checked) => {
                    props.remove("error");
                    props.insert("kind".into(), json!(checked.kind));
                    props.insert("nodes".into(), json!(checked.nodes));
                }
                Err(message) => {
                    // Sơ đồ sai cú pháp vẫn được lưu nguyên văn: lý do đi kèm để khối tự báo
                    // lỗi, các khối khác của trang không bị ảnh hưởng.
                    props.insert("error".into(), json!(message));
                    props.remove("kind");
                    props.remove("nodes");
                }
            }
        }
        "handwriting" => handwriting::normalize(&mut props)?,
        "canvas" => canvas::normalize(&mut props)?,
        "embed" => embeds::normalize(&mut props)?,
        "image" if props.get("attachment").and_then(Value::as_str).is_none() => {
            return Err(ApiError::Rejected(
                "Khối ảnh cần tham chiếu tới tệp trong kho tệp".into(),
            ))
        }
        _ => {}
    }
    Ok(Value::Object(props))
}

/// Vị trí cho một khối mới: đầu danh sách cùng cấp (`first`), ngay sau `after`, hoặc cuối.
async fn next_position(
    db: &mut PgConnection,
    page: i64,
    parent: Option<i64>,
    after: Option<i64>,
    first: bool,
) -> Result<f64, ApiError> {
    if first {
        return Ok(sqlx::query_scalar(
            "SELECT coalesce(min(position) - 1, 0) FROM page_blocks
             WHERE page_id = $1 AND parent_block_id IS NOT DISTINCT FROM $2",
        )
        .bind(page)
        .bind(parent)
        .fetch_one(db)
        .await?);
    }
    let Some(after) = after else {
        return Ok(sqlx::query_scalar(
            "SELECT coalesce(max(position) + 1, 0) FROM page_blocks
             WHERE page_id = $1 AND parent_block_id IS NOT DISTINCT FROM $2",
        )
        .bind(page)
        .bind(parent)
        .fetch_one(db)
        .await?);
    };
    let current: f64 =
        sqlx::query_scalar("SELECT position FROM page_blocks WHERE id=$1 AND page_id=$2")
            .bind(after)
            .bind(page)
            .fetch_optional(&mut *db)
            .await?
            .ok_or(ApiError::NotFound)?;
    let following: Option<f64> = sqlx::query_scalar(
        "SELECT min(position) FROM page_blocks
         WHERE page_id = $1 AND parent_block_id IS NOT DISTINCT FROM $2 AND position > $3",
    )
    .bind(page)
    .bind(parent)
    .bind(current)
    .fetch_one(db)
    .await?;
    // Hai người chèn vào cùng chỗ thì được cùng vị trí; thứ tự cuối cùng vẫn như nhau ở mọi máy
    // vì luôn sắp theo (position, id) và không khối nào bị ghi đè.
    Ok(following.map_or(current + 1.0, |next| (current + next) / 2.0))
}

async fn check_block_parent(
    db: &mut PgConnection,
    page: i64,
    parent: Option<i64>,
) -> Result<(), ApiError> {
    let Some(parent) = parent else {
        return Ok(());
    };
    let kind: String =
        sqlx::query_scalar("SELECT block_type FROM page_blocks WHERE id=$1 AND page_id=$2")
            .bind(parent)
            .bind(page)
            .fetch_optional(db)
            .await?
            .ok_or(ApiError::NotFound)?;
    if kind != "toggle" {
        return Err(ApiError::Rejected(
            "Chỉ khối gấp mở mới chứa được khối con".into(),
        ));
    }
    Ok(())
}

async fn check_attachment(db: &mut PgConnection, page: i64, props: &Value) -> Result<(), ApiError> {
    let Some(attachment) = props.get("attachment").and_then(Value::as_str) else {
        return Ok(());
    };
    sqlx::query_scalar::<_, i32>("SELECT 1 FROM attachments WHERE id = $1::uuid AND page_id = $2")
        .bind(attachment)
        .bind(page)
        .fetch_optional(db)
        .await
        .map_err(|_| ApiError::InvalidInput)?
        .ok_or(ApiError::NotFound)?;
    Ok(())
}

pub(crate) async fn list(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(ids): Path<Ids>,
) -> Result<Json<Value>, ApiError> {
    let mut ctx = Ctx::begin(&state, &headers).await?;
    let page = ctx.open(ids.page()?, PageRole::Viewer, Trash::Live).await?;
    let rows: Vec<BlockRow> = sqlx::query_as(&format!(
        "{SELECT_BLOCK} WHERE page_id = $1 ORDER BY position, id"
    ))
    .bind(page.id)
    .fetch_all(ctx.db())
    .await?;
    let plantuml_enabled = diagram::plantuml_enabled(ctx.db(), page.workspace).await?;
    ctx.commit().await?;
    let blocks: Vec<Value> = rows
        .into_iter()
        .map(render)
        .map(|mut block| {
            // Quản trị viên tắt PlantUML thì khối cũ không biến mất: nó được đánh dấu để máy
            // khách hiện nguyên văn chữ thay vì dựng hình.
            if !plantuml_enabled
                && block["type"] == "diagram"
                && diagram::engine_of(&block["props"]) == "plantuml"
            {
                block["props"]["disabled"] = json!(true);
            }
            block
        })
        .collect();
    Ok(Json(json!({"count": blocks.len(), "blocks": blocks})))
}

pub(crate) async fn create(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(ids): Path<Ids>,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    let input: NewBlock = decode(&body)?;
    let mut ctx = Ctx::begin(&state, &headers).await?;
    let page = ctx.open(ids.page()?, PageRole::Editor, Trash::Live).await?;
    let editor = ctx.user;
    let block = insert(&mut ctx, page.id, input).await?;
    ctx.commit().await?;
    content_changed(&state, page.id, editor).await;
    Ok(Json(block))
}

/// Chặn tạo khối PlantUML mới ở một không gian mà quản trị viên đã tắt PlantUML.
///
/// Khối PlantUML **đã có** thì không bị xóa hay từ chối: chúng vẫn nằm trong trang và hiện
/// nguyên văn chữ (xem `disabled` trong [`list`]). Chỉ việc tạo thêm mới bị chặn.
async fn check_diagram_allowed(
    db: &mut PgConnection,
    page: i64,
    block_type: &str,
    props: &Value,
) -> Result<(), ApiError> {
    if block_type != "diagram" || diagram::engine_of(props) != "plantuml" {
        return Ok(());
    }
    let workspace: i64 = sqlx::query_scalar("SELECT workspace_id FROM pages WHERE id = $1")
        .bind(page)
        .fetch_optional(&mut *db)
        .await?
        .ok_or(ApiError::NotFound)?;
    if diagram::plantuml_enabled(db, workspace).await? {
        return Ok(());
    }
    Err(ApiError::Rejected(
        "Quản trị viên đã tắt khối PlantUML cho không gian này".into(),
    ))
}

/// Việc phải làm sau **mọi** lần sửa nội dung một trang đang có, dù sửa bằng đường nào (trình soạn
/// thảo, AI chèn/hoàn tác, đồng bộ ngoại tuyến, API cũ): ghi vào lịch sử phiên bản và làm mới tài
/// liệu thời gian thực. Tìm kiếm tự theo nhờ dấu `pages.updated_at`.
///
/// Lịch sử vốn chỉ được ghi ở đường WebSocket của bản cùng sửa thời gian thực, nên mọi thay
/// đổi lưu qua REST — tức là tất cả những gì trình soạn thảo hiện nay làm — rơi ra ngoài lịch
/// sử. Gọi ở đây để một lần sửa đi vào lịch sử dù nó tới bằng đường nào.
///
/// `record_edit` gom các lần sửa gần nhau vào **một đợt**, nên việc tự lưu bắn nhiều yêu cầu
/// liên tiếp không sinh ra một rừng phiên bản. Lỗi ở đây chỉ được ghi ra log: không ai muốn
/// mất chữ vừa gõ chỉ vì lịch sử không ghi được.
pub(crate) async fn content_changed(state: &AppState, page: i64, user: i64) {
    let Ok(pool) = state.pool_for_workers() else {
        return;
    };
    // Kèm bản chụp đầy đủ (kiểu khối, thuộc tính, cha con) để khôi phục dựng lại được nguyên trang.
    if let Err(error) = crate::collab::versions::record_page_edit(&pool, page, user).await {
        eprintln!("không ghi được đợt sửa của trang {page}: {error:?}");
    }
    // Người đang mở trang qua kênh thời gian thực thấy ngay bản vừa lưu.
    if let Err(error) = crate::collab::mirror::refresh_document(state, &pool, page, user).await {
        eprintln!("không làm mới được tài liệu thời gian thực của trang {page}: {error:?}");
    }
}

pub(crate) async fn insert(ctx: &mut Ctx, page: i64, input: NewBlock) -> Result<Value, ApiError> {
    let props = normalize(&input.block_type, &input.content, &input.props)?;
    check_block_parent(ctx.db(), page, input.parent_block_id).await?;
    check_attachment(ctx.db(), page, &props).await?;
    check_diagram_allowed(ctx.db(), page, &input.block_type, &props).await?;
    let position = next_position(
        ctx.db(),
        page,
        input.parent_block_id,
        input.after,
        input.first,
    )
    .await?;
    let row: BlockRow = sqlx::query_as(
        "INSERT INTO page_blocks(page_id, block_type, content, props, parent_block_id, position)
         VALUES ($1, $2, $3, $4, $5, $6)
         RETURNING id, block_type, content, props, parent_block_id, position",
    )
    .bind(page)
    .bind(&input.block_type)
    .bind(&input.content)
    .bind(&props)
    .bind(input.parent_block_id)
    .bind(position)
    .fetch_one(ctx.db())
    .await?;
    Ok(render(row))
}

/// Sửa khối: định danh không đổi, đổi kiểu thì chữ trong khối được giữ nguyên.
pub(crate) async fn update(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(ids): Path<Ids>,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    let patch: BlockPatch = decode(&body)?;
    let mut ctx = Ctx::begin(&state, &headers).await?;
    let page = ctx.open(ids.page()?, PageRole::Editor, Trash::Live).await?;
    let editor = ctx.user;
    let block = ids.block()?;
    let current: BlockRow = sqlx::query_as(&format!(
        "{SELECT_BLOCK} WHERE id = $1 AND page_id = $2 FOR UPDATE"
    ))
    .bind(block)
    .bind(page.id)
    .fetch_optional(ctx.db())
    .await?
    .ok_or(ApiError::NotFound)?;
    let block_type = patch.block_type.unwrap_or_else(|| current.1.clone());
    let content = patch.content.unwrap_or_else(|| current.2.clone());
    let was_plantuml = current.1 == "diagram" && diagram::engine_of(&current.3) == "plantuml";
    let mut props = match current.3 {
        Value::Object(map) => map,
        _ => Map::new(),
    };
    if let Some(Value::Object(incoming)) = patch.props {
        for (key, value) in incoming {
            props.insert(key, value);
        }
    }
    let props = normalize(&block_type, &content, &Value::Object(props))?;
    check_attachment(ctx.db(), page.id, &props).await?;
    // Đổi một khối sẵn có **thành** PlantUML cũng là tạo mới một khối PlantUML; sửa nội dung
    // một khối PlantUML vốn đã có thì không.
    if !was_plantuml {
        check_diagram_allowed(ctx.db(), page.id, &block_type, &props).await?;
    }
    let row: BlockRow = sqlx::query_as(
        "UPDATE page_blocks SET block_type = $3, content = $4, props = $5
         WHERE id = $1 AND page_id = $2
         RETURNING id, block_type, content, props, parent_block_id, position",
    )
    .bind(block)
    .bind(page.id)
    .bind(&block_type)
    .bind(&content)
    .bind(&props)
    .fetch_one(ctx.db())
    .await?;
    ctx.commit().await?;
    content_changed(&state, page.id, editor).await;
    Ok(Json(render(row)))
}

/// Bỏ một khối khỏi trang. Khối con của khối gấp mở bị bỏ theo, vì chúng không còn chỗ đứng.
pub(crate) async fn remove(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(ids): Path<Ids>,
) -> Result<Json<Value>, ApiError> {
    let mut ctx = Ctx::begin(&state, &headers).await?;
    let page = ctx.open(ids.page()?, PageRole::Editor, Trash::Live).await?;
    let editor = ctx.user;
    let block = ids.block()?;
    let removed = sqlx::query(
        "WITH RECURSIVE down AS (
             SELECT id FROM page_blocks WHERE id = $1 AND page_id = $2
             UNION
             SELECT b.id FROM page_blocks b JOIN down d ON b.parent_block_id = d.id
         )
         DELETE FROM page_blocks WHERE id IN (SELECT id FROM down)",
    )
    .bind(block)
    .bind(page.id)
    .execute(ctx.db())
    .await?;
    if removed.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    ctx.commit().await?;
    content_changed(&state, page.id, editor).await;
    Ok(Json(json!({"removed": removed.rows_affected()})))
}

/// Chuyển khối sang vị trí khác: chỉ vị trí đổi, định danh khối giữ nguyên.
pub(crate) async fn move_block(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(ids): Path<Ids>,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    let input: BlockMove = decode(&body)?;
    let mut ctx = Ctx::begin(&state, &headers).await?;
    let page = ctx.open(ids.page()?, PageRole::Editor, Trash::Live).await?;
    let editor = ctx.user;
    let block = ids.block()?;
    if input.parent_block_id == Some(block) {
        return Err(ApiError::Rejected("Khối không chứa được chính nó".into()));
    }
    check_block_parent(ctx.db(), page.id, input.parent_block_id).await?;
    let position = next_position(
        ctx.db(),
        page.id,
        input.parent_block_id,
        input.after,
        input.first,
    )
    .await?;
    let row: BlockRow = sqlx::query_as(
        "UPDATE page_blocks SET parent_block_id = $3, position = $4
         WHERE id = $1 AND page_id = $2
         RETURNING id, block_type, content, props, parent_block_id, position",
    )
    .bind(block)
    .bind(page.id)
    .bind(input.parent_block_id)
    .bind(position)
    .fetch_optional(ctx.db())
    .await?
    .ok_or(ApiError::NotFound)?;
    ctx.commit().await?;
    content_changed(&state, page.id, editor).await;
    Ok(Json(render(row)))
}

/// Nguyên văn một khối trong một lần gọi, dùng cho thao tác sao chép cả khối mã.
pub(crate) async fn raw(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(ids): Path<Ids>,
) -> Result<Json<Value>, ApiError> {
    let mut ctx = Ctx::begin(&state, &headers).await?;
    let page = ctx.open(ids.page()?, PageRole::Viewer, Trash::Live).await?;
    let block = ids.block()?;
    let row: (String, String, Value) = sqlx::query_as(
        "SELECT block_type, content, props FROM page_blocks WHERE id=$1 AND page_id=$2",
    )
    .bind(block)
    .bind(page.id)
    .fetch_optional(ctx.db())
    .await?
    .ok_or(ApiError::NotFound)?;
    ctx.commit().await?;
    let lines = row.1.lines().count();
    Ok(Json(json!({
        "id": block,
        "type": row.0,
        "text": row.1,
        "lines": lines,
        "props": row.2,
    })))
}
