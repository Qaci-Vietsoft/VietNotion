//! Kho tệp: ảnh và tệp đính kèm nằm ngoài nội dung trang, trong trang chỉ còn tham chiếu.
//! Mở một tham chiếu tệp cũng phải qua đúng quyền xem của trang chứa tệp.

use axum::{
    body::Bytes,
    extract::{Path, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde_json::{json, Value};

use super::{Ctx, Ids, Trash, MAX_ATTACHMENT_BYTES};
use crate::{permissions::PageRole, ApiError, AppState};

/// Giới hạn được nêu trước khi tải lên, để thao tác không thất bại giữa chừng.
pub(crate) async fn limits(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(ids): Path<Ids>,
) -> Result<Json<Value>, ApiError> {
    let mut ctx = Ctx::begin(&state, &headers).await?;
    ctx.open(ids.page()?, PageRole::Viewer, Trash::Live).await?;
    ctx.commit().await?;
    Ok(Json(json!({
        "max_bytes": MAX_ATTACHMENT_BYTES,
        "max_megabytes": MAX_ATTACHMENT_BYTES / (1024 * 1024),
        "message": format!(
            "Tệp tối đa {} MB cho mỗi lần tải lên",
            MAX_ATTACHMENT_BYTES / (1024 * 1024)
        ),
    })))
}

pub(crate) async fn upload(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(ids): Path<Ids>,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    let filename = headers
        .get("x-filename")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("tep-dinh-kem")
        .to_string();
    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("application/octet-stream")
        .to_string();
    if body.is_empty() {
        return Err(ApiError::InvalidInput);
    }
    if body.len() > MAX_ATTACHMENT_BYTES {
        // Từ chối ngay, nêu giới hạn, không lưu gì.
        return Err(ApiError::Rejected(format!(
            "Tệp {} byte vượt giới hạn {} byte ({} MB)",
            body.len(),
            MAX_ATTACHMENT_BYTES,
            MAX_ATTACHMENT_BYTES / (1024 * 1024)
        )));
    }
    let mut ctx = Ctx::begin(&state, &headers).await?;
    let page = ctx.open(ids.page()?, PageRole::Editor, Trash::Live).await?;
    let user = ctx.user;
    let id: String = sqlx::query_scalar(
        "INSERT INTO attachments(page_id, filename, content_type, byte_size, bytes, uploaded_by)
         VALUES ($1, $2, $3, $4, $5, $6) RETURNING id::text",
    )
    .bind(page.id)
    .bind(&filename)
    .bind(&content_type)
    .bind(body.len() as i64)
    .bind(body.as_ref())
    .bind(user)
    .fetch_one(ctx.db())
    .await?;
    ctx.commit().await?;
    Ok(Json(json!({
        "id": id,
        "page_id": page.id,
        "filename": filename,
        "content_type": content_type,
        "byte_size": body.len(),
        "reference": format!("/api/attachments/{id}"),
    })))
}

pub(crate) async fn download(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(ids): Path<Ids>,
) -> Result<Response, ApiError> {
    let attachment = ids.attachment.clone().ok_or(ApiError::NotFound)?;
    let mut ctx = Ctx::begin(&state, &headers).await?;
    let page: i64 = sqlx::query_scalar("SELECT page_id FROM attachments WHERE id = $1::uuid")
        .bind(&attachment)
        .fetch_optional(ctx.db())
        .await
        .map_err(|_| ApiError::NotFound)?
        .ok_or(ApiError::NotFound)?;
    // Không có quyền xem trang thì không có dữ liệu tệp.
    ctx.open(page, PageRole::Viewer, Trash::Live).await?;
    let file: (String, String, Vec<u8>) =
        sqlx::query_as("SELECT filename, content_type, bytes FROM attachments WHERE id = $1::uuid")
            .bind(&attachment)
            .fetch_one(ctx.db())
            .await?;
    ctx.commit().await?;
    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, file.1),
            (
                header::CONTENT_DISPOSITION,
                format!("inline; filename*=UTF-8''{}", urlencode(&file.0)),
            ),
        ],
        file.2,
    )
        .into_response())
}

fn urlencode(value: &str) -> String {
    value
        .bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
                (byte as char).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}
