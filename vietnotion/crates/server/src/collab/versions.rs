//! Lịch sử phiên bản theo đợt sửa, khác biệt theo khối và khôi phục không mất lịch sử.

use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::{PgPool, Postgres, Transaction};

use crate::permissions::{authorize, PageRole};
use crate::{ApiError, AppState};

use super::doc::{paragraphs, Event};

/// Nghỉ quá lâu thì đợt sửa coi như kết thúc; mặc định năm phút.
pub const IDLE_SECS: i64 = 300;

/// Một khối trong ảnh chụp phiên bản.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionBlock {
    pub position: i32,
    pub key: String,
    pub content: String,
}

/// Gán danh tính cho các khối mới dựa trên khối của phiên bản trước.
///
/// Khối trùng nội dung giữ nguyên khóa, nên chuyển chỗ không bị ghi thành xóa rồi thêm.
/// Khối còn lại được ghép theo vị trí gần nhất, nên sửa chữ trong một khối được ghi là sửa.
pub fn assign_keys(previous: &[VersionBlock], blocks: &[String], fresh: &str) -> Vec<VersionBlock> {
    fn claim(
        previous: &[VersionBlock],
        taken: &mut [bool],
        position: usize,
        same_content: Option<&str>,
    ) -> Option<String> {
        let chosen = previous
            .iter()
            .enumerate()
            .filter(|(index, candidate)| {
                !taken[*index]
                    && match same_content {
                        Some(text) => candidate.content == text,
                        None => true,
                    }
            })
            .min_by_key(|(_, candidate)| (candidate.position - position as i32).abs())
            .map(|(index, candidate)| (index, candidate.key.clone()))?;
        taken[chosen.0] = true;
        Some(chosen.1)
    }

    let mut taken = vec![false; previous.len()];
    let mut assigned: Vec<Option<String>> = vec![None; blocks.len()];

    for (position, content) in blocks.iter().enumerate() {
        assigned[position] = claim(previous, &mut taken, position, Some(content.as_str()));
    }
    for (position, slot) in assigned.iter_mut().enumerate() {
        if slot.is_none() {
            *slot = claim(previous, &mut taken, position, None);
        }
    }

    blocks
        .iter()
        .enumerate()
        .map(|(position, content)| VersionBlock {
            position: position as i32,
            key: assigned[position]
                .clone()
                .unwrap_or_else(|| format!("{fresh}p{position}")),
            content: content.clone(),
        })
        .collect()
}

/// Một dòng khác biệt giữa hai phiên bản.
#[derive(Debug, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BlockChange {
    Added {
        block_key: String,
        position: i32,
        content: String,
    },
    Removed {
        block_key: String,
        position: i32,
        content: String,
    },
    Modified {
        block_key: String,
        position: i32,
        before: String,
        after: String,
    },
    Moved {
        block_key: String,
        from: i32,
        to: i32,
        content: String,
    },
}

/// Khác biệt theo khối. Khối chỉ đổi chỗ được ghi là chuyển chỗ, không phải xóa rồi thêm.
pub fn diff(before: &[VersionBlock], after: &[VersionBlock]) -> Vec<BlockChange> {
    let find = |blocks: &'_ [VersionBlock], key: &str| -> Option<VersionBlock> {
        blocks.iter().find(|block| block.key == key).cloned()
    };
    let mut changes = Vec::new();
    for block in before {
        if find(after, &block.key).is_none() {
            changes.push(BlockChange::Removed {
                block_key: block.key.clone(),
                position: block.position,
                content: block.content.clone(),
            });
        }
    }
    for block in after {
        match find(before, &block.key) {
            None => changes.push(BlockChange::Added {
                block_key: block.key.clone(),
                position: block.position,
                content: block.content.clone(),
            }),
            Some(old) if old.content != block.content => changes.push(BlockChange::Modified {
                block_key: block.key.clone(),
                position: block.position,
                before: old.content.clone(),
                after: block.content.clone(),
            }),
            Some(old) if old.position != block.position => changes.push(BlockChange::Moved {
                block_key: block.key.clone(),
                from: old.position,
                to: block.position,
                content: block.content.clone(),
            }),
            Some(_) => {}
        }
    }
    changes
}

async fn load_blocks(
    db: &mut Transaction<'_, Postgres>,
    version: i64,
) -> Result<Vec<VersionBlock>, ApiError> {
    let rows: Vec<(i32, String, String)> = sqlx::query_as(
        "SELECT position, block_key, content FROM page_version_blocks
         WHERE version_id = $1 ORDER BY position",
    )
    .bind(version)
    .fetch_all(&mut **db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(position, key, content)| VersionBlock {
            position,
            key,
            content,
        })
        .collect())
}

/// Ghi lại ảnh chụp nội dung vào phiên bản `version`, gán khóa khối theo phiên bản trước nó.
async fn write_snapshot(
    db: &mut Transaction<'_, Postgres>,
    page: i64,
    version: i64,
    blocks: &[String],
) -> Result<(), ApiError> {
    let earlier: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM page_versions WHERE page_id = $1 AND id < $2 ORDER BY id DESC LIMIT 1",
    )
    .bind(page)
    .bind(version)
    .fetch_optional(&mut **db)
    .await?;
    let previous = match earlier {
        Some(earlier) => load_blocks(db, earlier).await?,
        None => Vec::new(),
    };
    let assigned = assign_keys(&previous, blocks, &format!("v{version}"));

    sqlx::query("DELETE FROM page_version_blocks WHERE version_id = $1")
        .bind(version)
        .execute(&mut **db)
        .await?;
    for block in &assigned {
        sqlx::query(
            "INSERT INTO page_version_blocks (version_id, position, block_key, content)
             VALUES ($1, $2, $3, $4)",
        )
        .bind(version)
        .bind(block.position)
        .bind(&block.key)
        .bind(&block.content)
        .execute(&mut **db)
        .await?;
    }
    Ok(())
}

/// Bản chụp trang từ `page_blocks` — đúng nội dung trình soạn thảo đọc: chữ từng khối theo thứ
/// tự (cho so sánh phiên bản) và bản đầy đủ từng khối (kiểu, thuộc tính, cha con, vị trí) để
/// khôi phục dựng lại được nguyên trang.
pub async fn snapshot_page(pool: &PgPool, page: i64) -> Result<(Vec<String>, Value), ApiError> {
    let rows: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object('id', id, 'parent', parent_block_id, 'type', block_type,
                                   'content', content, 'props', props, 'position', position)
           FROM page_blocks WHERE page_id = $1 ORDER BY position, id",
    )
    .bind(page)
    .fetch_all(pool)
    .await?;
    let texts = rows
        .iter()
        .map(|row| row["content"].as_str().unwrap_or_default().to_string())
        .collect();
    Ok((texts, Value::Array(rows)))
}

/// Ghi lần sửa (đã lưu vào `page_blocks`) vào lịch sử, kèm bản chụp đầy đủ của trang.
pub async fn record_page_edit(pool: &PgPool, page: i64, user: i64) -> Result<i64, ApiError> {
    let (texts, full) = snapshot_page(pool, page).await?;
    let version = record_edit(pool, page, user, &texts, 0, IDLE_SECS).await?;
    sqlx::query("UPDATE page_versions SET blocks_json = $2 WHERE id = $1")
        .bind(version)
        .bind(&full)
        .execute(pool)
        .await?;
    Ok(version)
}

/// Thay toàn bộ khối của trang bằng `blocks` (dạng của [`snapshot_page`]): cha trước con, giữ
/// kiểu, thuộc tính và vị trí. Nhận xét neo vào khối cũ còn nguyên, chỉ mất chỗ neo.
async fn rewrite_blocks(
    db: &mut Transaction<'_, Postgres>,
    page: i64,
    blocks: &[Value],
) -> Result<(), ApiError> {
    sqlx::query("DELETE FROM page_blocks WHERE page_id = $1")
        .bind(page)
        .execute(&mut **db)
        .await?;
    let mut created: std::collections::HashMap<i64, i64> = std::collections::HashMap::new();
    let mut pending: Vec<Value> = blocks.to_vec();
    while !pending.is_empty() {
        let before = pending.len();
        let mut later = Vec::new();
        for block in pending {
            let new_parent = match block["parent"].as_i64() {
                None => None,
                Some(old) => match created.get(&old) {
                    Some(&id) => Some(id),
                    None => {
                        later.push(block);
                        continue;
                    }
                },
            };
            let id: i64 = sqlx::query_scalar(
                "INSERT INTO page_blocks (page_id, content, block_type, parent_block_id, position, props)
                 VALUES ($1, $2, $3, $4, $5, $6) RETURNING id",
            )
            .bind(page)
            .bind(block["content"].as_str().unwrap_or_default())
            .bind(block["type"].as_str().unwrap_or("paragraph"))
            .bind(new_parent)
            .bind(block["position"].as_f64().unwrap_or(0.0))
            .bind(if block["props"].is_object() { block["props"].clone() } else { json!({}) })
            .fetch_one(&mut **db)
            .await?;
            if let Some(old) = block["id"].as_i64() {
                created.insert(old, id);
            }
        }
        // Cha không có trong bản chụp (bản chụp hỏng): đưa con ra cấp ngoài cùng thay vì lặp mãi.
        if later.len() == before {
            for block in &mut later {
                block["parent"] = Value::Null;
            }
        }
        pending = later;
    }
    Ok(())
}

/// Ghi nhận một lần sửa vào đợt đang mở của trang và cập nhật phiên bản của đợt đó.
///
/// `at_offset_secs` lệch so với `now()` của cơ sở dữ liệu, để bài kiểm dựng được các mốc
/// thời gian xa nhau mà không phải chờ thật.
pub async fn record_edit(
    pool: &PgPool,
    page: i64,
    user: i64,
    blocks: &[String],
    at_offset_secs: i64,
    idle_secs: i64,
) -> Result<i64, ApiError> {
    let mut tx = pool.begin().await?;
    // Hai người gõ cùng lúc có thể cùng thấy "chưa có đợt nào mở" và cùng mở một đợt mới;
    // chỉ mục duy nhất sẽ bác một bên và lần sửa đó rơi khỏi lịch sử. Khóa theo trang (và theo
    // lược đồ, để các bài kiểm song song không chặn nhau) buộc hai bên vào cùng một đợt.
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext(current_schema()), $1::int)")
        .bind(page as i32)
        .execute(&mut *tx)
        .await?;
    let open: Option<(i64, bool)> = sqlx::query_as(
        "SELECT id, last_edit_at <= now() + make_interval(secs => $2) - make_interval(secs => $3)
         FROM page_edit_sessions WHERE page_id = $1 AND NOT closed FOR UPDATE",
    )
    .bind(page)
    .bind(at_offset_secs as f64)
    .bind(idle_secs as f64)
    .fetch_optional(&mut *tx)
    .await?;

    let session = match open {
        Some((session, false)) => {
            sqlx::query(
                "UPDATE page_edit_sessions SET last_edit_at = now() + make_interval(secs => $2)
                 WHERE id = $1",
            )
            .bind(session)
            .bind(at_offset_secs as f64)
            .execute(&mut *tx)
            .await?;
            session
        }
        other => {
            if let Some((stale, _)) = other {
                sqlx::query("UPDATE page_edit_sessions SET closed = true WHERE id = $1")
                    .bind(stale)
                    .execute(&mut *tx)
                    .await?;
            }
            sqlx::query_scalar(
                "INSERT INTO page_edit_sessions (page_id, started_at, last_edit_at)
                 VALUES ($1, now() + make_interval(secs => $2), now() + make_interval(secs => $2))
                 RETURNING id",
            )
            .bind(page)
            .bind(at_offset_secs as f64)
            .fetch_one(&mut *tx)
            .await?
        }
    };

    sqlx::query(
        "INSERT INTO page_edit_session_authors (session_id, user_id) VALUES ($1, $2)
         ON CONFLICT DO NOTHING",
    )
    .bind(session)
    .bind(user)
    .execute(&mut *tx)
    .await?;

    // Một đợt sửa chỉ có một phiên bản; mỗi lần gõ chỉ cập nhật ảnh chụp của phiên bản đó.
    let version: i64 = sqlx::query_scalar(
        "WITH created AS (
             INSERT INTO page_versions (page_id, session_id) VALUES ($1, $2)
             ON CONFLICT (session_id) DO NOTHING RETURNING id
         )
         SELECT id FROM created
         UNION ALL SELECT id FROM page_versions WHERE session_id = $2
         LIMIT 1",
    )
    .bind(page)
    .bind(session)
    .fetch_one(&mut *tx)
    .await?;

    sqlx::query(
        "INSERT INTO page_version_authors (version_id, user_id) VALUES ($1, $2)
         ON CONFLICT DO NOTHING",
    )
    .bind(version)
    .bind(user)
    .execute(&mut *tx)
    .await?;
    write_snapshot(&mut tx, page, version, blocks).await?;
    tx.commit().await?;
    Ok(version)
}

/// Đóng mọi đợt sửa đã nghỉ quá lâu. Phiên bản của đợt đã được ghi sẵn nên chỉ cần chốt đợt.
pub async fn close_idle_sessions(
    pool: &PgPool,
    page: i64,
    at_offset_secs: i64,
    idle_secs: i64,
) -> Result<u64, ApiError> {
    Ok(sqlx::query(
        "UPDATE page_edit_sessions SET closed = true
         WHERE NOT closed AND page_id = $1
           AND last_edit_at <= now() + make_interval(secs => $2) - make_interval(secs => $3)",
    )
    .bind(page)
    .bind(at_offset_secs as f64)
    .bind(idle_secs as f64)
    .execute(pool)
    .await?
    .rows_affected())
}

#[derive(Deserialize)]
pub(super) struct DiffQuery {
    from: i64,
    to: i64,
}

/// `GET /api/pages/:page/collab/versions`
pub(super) async fn list(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(page): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let pool = state.pool()?;
    let mut tx = pool.begin().await?;
    authorize(&mut tx, page, user, PageRole::Viewer).await?;
    let versions: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
             'id', v.id,
             'created_at', v.created_at,
             'session_id', v.session_id,
             'restored_from', v.restored_from,
             'authors', ARRAY(SELECT a.user_id FROM page_version_authors a
                              WHERE a.version_id = v.id ORDER BY a.user_id),
             'blocks', ARRAY(SELECT b.content FROM page_version_blocks b
                             WHERE b.version_id = v.id ORDER BY b.position))
         FROM page_versions v WHERE v.page_id = $1 ORDER BY v.id",
    )
    .bind(page)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({"versions": versions})))
}

/// `GET /api/pages/:page/collab/versions/diff?from=&to=`
pub(super) async fn compare(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(page): Path<i64>,
    Query(range): Query<DiffQuery>,
) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let pool = state.pool()?;
    let mut tx = pool.begin().await?;
    authorize(&mut tx, page, user, PageRole::Viewer).await?;
    for version in [range.from, range.to] {
        let owner: Option<i64> =
            sqlx::query_scalar("SELECT page_id FROM page_versions WHERE id = $1")
                .bind(version)
                .fetch_optional(&mut *tx)
                .await?;
        if owner != Some(page) {
            return Err(ApiError::NotFound);
        }
    }
    let before = load_blocks(&mut tx, range.from).await?;
    let after = load_blocks(&mut tx, range.to).await?;
    tx.commit().await?;
    Ok(Json(json!({"changes": diff(&before, &after)})))
}

/// `POST /api/pages/:page/collab/versions/:version/restore`
pub(super) async fn restore(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((page, version)): Path<(i64, i64)>,
) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let pool = state.pool()?;
    let document = state.collab.open(pool, page).await?;

    let mut tx = pool.begin().await?;
    authorize(&mut tx, page, user, PageRole::Editor).await?;
    let owner: Option<i64> = sqlx::query_scalar("SELECT page_id FROM page_versions WHERE id = $1")
        .bind(version)
        .fetch_optional(&mut *tx)
        .await?;
    if owner != Some(page) {
        return Err(ApiError::NotFound);
    }
    let target = load_blocks(&mut tx, version).await?;
    let rich: Option<Value> = sqlx::query_scalar("SELECT blocks_json FROM page_versions WHERE id = $1")
        .bind(version)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;

    // Nội dung trước khi khôi phục phải nằm trong lịch sử trước đã, rồi mới được ghi đè. Lấy từ
    // `page_blocks` — thứ trình soạn thảo đang hiện — chứ không từ tài liệu thời gian thực.
    record_page_edit(pool, page, user).await?;
    close_idle_sessions(pool, page, IDLE_SECS + 1, IDLE_SECS).await?;

    // Dựng lại `page_blocks` — chỗ trình soạn thảo, tìm kiếm, Copilot, xuất tệp cùng đọc. Phiên
    // bản có bản chụp đầy đủ thì giữ nguyên kiểu khối; phiên bản cũ chỉ có chữ thì thành đoạn văn.
    let restored: Vec<Value> = match rich {
        Some(Value::Array(blocks)) => blocks,
        _ => target
            .iter()
            .enumerate()
            .map(|(index, block)| {
                json!({"id": null, "parent": null, "type": "paragraph",
                       "content": block.content, "props": {}, "position": index as f64 + 1.0})
            })
            .collect(),
    };
    let mut tx = pool.begin().await?;
    rewrite_blocks(&mut tx, page, &restored).await?;
    tx.commit().await?;

    let content = target
        .iter()
        .map(|block| block.content.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let update = document.replace_content(&content);
    super::doc::persist(pool, page, &document.state()).await?;
    document.publish(Event::Update {
        update: std::sync::Arc::new(update),
        author: user,
        from: u64::MAX,
    });

    // Khôi phục tạo phiên bản mới; không phiên bản nào bị xóa.
    let mut tx = pool.begin().await?;
    let created: i64 = sqlx::query_scalar(
        "INSERT INTO page_versions (page_id, restored_from) VALUES ($1, $2) RETURNING id",
    )
    .bind(page)
    .bind(version)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query("INSERT INTO page_version_authors (version_id, user_id) VALUES ($1, $2)")
        .bind(created)
        .bind(user)
        .execute(&mut *tx)
        .await?;
    write_snapshot(&mut tx, page, created, &paragraphs(&content)).await?;
    tx.commit().await?;
    let (_, full) = snapshot_page(pool, page).await?;
    sqlx::query("UPDATE page_versions SET blocks_json = $2 WHERE id = $1")
        .bind(created)
        .bind(&full)
        .execute(pool)
        .await?;

    Ok(Json(
        json!({"version": created, "restored_from": version, "blocks": paragraphs(&content)}),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blocks(items: &[(&str, &str)]) -> Vec<VersionBlock> {
        items
            .iter()
            .enumerate()
            .map(|(position, (key, content))| VersionBlock {
                position: position as i32,
                key: key.to_string(),
                content: content.to_string(),
            })
            .collect()
    }

    #[test]
    fn reordering_keeps_block_identity() {
        let previous = blocks(&[("a", "một"), ("b", "hai"), ("c", "ba")]);
        let assigned = assign_keys(&previous, &["hai".into(), "một".into(), "ba".into()], "v2");
        assert_eq!(
            assigned.iter().map(|b| b.key.as_str()).collect::<Vec<_>>(),
            vec!["b", "a", "c"]
        );
    }

    #[test]
    fn editing_in_place_keeps_block_identity() {
        let previous = blocks(&[("a", "một"), ("b", "hai")]);
        let assigned = assign_keys(&previous, &["một".into(), "hai sửa".into()], "v2");
        assert_eq!(assigned[1].key, "b");
    }
}
