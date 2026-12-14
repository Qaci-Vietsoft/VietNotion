//! Tự động hóa bảng dữ liệu (NOT-07.3): khi một hàng được tạo hoặc một ô đổi giá trị thì tự động
//! giao việc (đặt giá trị một ô) và/hoặc gửi thông báo.
//!
//! Điều giữ nguyên:
//!
//! * **Cùng giao dịch với việc ghi hàng.** Hàng và hệ quả của nó cùng được ghi hoặc cùng không.
//! * **Không đệ quy.** Việc luật tự đặt ô không kích hoạt luật khác, nên không có vòng lặp vô hạn và
//!   một luật không "kéo" cả bảng chạy theo.
//! * **Hành động hỏng không làm hỏng việc ghi của người dùng**: hành động bị bỏ qua và lý do ghi vào
//!   `last_error` để người quản lý luật thấy.
//! * **Thông báo vẫn qua kiểm quyền**: hộp thư đi kiểm lại người nhận có xem được trang hàng lúc gửi.
//! * Giới hạn: tối đa 20 luật mỗi bảng, 5 hành động mỗi luật.

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use sqlx::PgConnection;

use super::{kind::ColumnKind, ColumnRow, DbError};
use crate::ApiError;

pub const MAX_PER_TABLE: i64 = 20;
pub const MAX_ACTIONS: usize = 5;
pub const MAX_MESSAGE: usize = 280;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Trigger {
    /// Một hàng mới được tạo.
    RowCreated,
    /// Một ô đổi giá trị. `to` / `from` (nếu có) giới hạn giá trị mới / cũ; không có thì mọi thay đổi.
    CellChanged {
        column: i64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<Value>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<Value>,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    /// Đặt giá trị một ô (giao việc: đặt cột "Người làm" thành một cái tên). Với cột Ngày, `"{today}"`
    /// là ngày hôm nay.
    SetCell { column: i64, value: Value },
    /// Gửi thông báo cho một người cố định, hoặc cho người có tên nằm trong một cột của hàng.
    Notify {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        user: Option<i64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        person_column: Option<i64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        message: Option<String>,
    },
}

fn bad(error: &str, extra: Value) -> DbError {
    let mut detail = json!({ "error": error });
    if let (Some(target), Some(extra)) = (detail.as_object_mut(), extra.as_object()) {
        target.extend(extra.clone());
    }
    DbError::invalid(detail)
}

/// Kiểm một luật với các cột hiện có: cột phải tồn tại, ghi được, và giá trị đúng kiểu.
pub(super) fn validate(columns: &[ColumnRow], trigger: &Trigger, actions: &[Action]) -> Result<(), DbError> {
    let find = |id: i64| columns.iter().find(|c| c.id == id).ok_or_else(|| bad("unknown_column", json!({"column_id": id})));
    if let Trigger::CellChanged { column, to, from } = trigger {
        let column = find(*column)?;
        // Quan hệ và cột tính không có giá trị đơn để so sánh.
        if !column.kind.filterable() {
            return Err(bad("trigger_column_unsuitable", json!({"column_id": column.id, "column_kind": column.kind.as_str()})));
        }
        for value in [to, from].into_iter().flatten() {
            if !column.kind.accepts(value) {
                return Err(bad("trigger_value_wrong_type", json!({"column_id": column.id, "expected": column.kind.as_str()})));
            }
        }
    }
    if actions.is_empty() || actions.len() > MAX_ACTIONS {
        return Err(bad("bad_action_count", json!({"max": MAX_ACTIONS})));
    }
    for action in actions {
        match action {
            Action::SetCell { column, value } => {
                let column = find(*column)?;
                if !column.kind.filterable() {
                    return Err(bad("action_column_unsuitable", json!({"column_id": column.id})));
                }
                let today = column.kind == ColumnKind::Date && value == &json!("{today}");
                if !today && !column.kind.accepts(value) {
                    return Err(bad("action_value_wrong_type", json!({"column_id": column.id, "expected": column.kind.as_str()})));
                }
            }
            Action::Notify { user, person_column, message } => {
                if user.is_some() == person_column.is_some() {
                    return Err(bad("notify_needs_exactly_one_recipient", json!({})));
                }
                if let Some(id) = person_column {
                    let column = find(*id)?;
                    if !matches!(column.kind, ColumnKind::Text | ColumnKind::Select) {
                        return Err(bad("person_column_must_be_text", json!({"column_id": column.id})));
                    }
                }
                if message.as_deref().is_some_and(|m| m.chars().count() > MAX_MESSAGE) {
                    return Err(bad("message_too_long", json!({"max": MAX_MESSAGE})));
                }
            }
        }
    }
    Ok(())
}

#[derive(Deserialize, Default)]
pub struct Input {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub trigger: Option<Trigger>,
    #[serde(default)]
    pub actions: Option<Vec<Action>>,
}

type Row = (i64, String, bool, Value, Value, Option<String>, i32, Option<String>);

const SELECT: &str = "SELECT id, name, enabled, trigger, actions,
        to_char(last_run_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'), run_count, last_error
   FROM db_automations";

fn describe((id, name, enabled, trigger, actions, last_run, runs, error): Row) -> Value {
    json!({"id": id, "name": name, "enabled": enabled, "trigger": trigger, "actions": actions,
           "last_run_at": last_run, "run_count": runs, "last_error": error})
}

pub async fn list(db: &mut PgConnection, table: i64) -> Result<Value, DbError> {
    let rows: Vec<Row> = sqlx::query_as(&format!("{SELECT} WHERE table_id = $1 ORDER BY id"))
        .bind(table)
        .fetch_all(db)
        .await?;
    Ok(json!({"automations": rows.into_iter().map(describe).collect::<Vec<_>>(), "limit": MAX_PER_TABLE}))
}

fn name_of(raw: Option<&str>) -> Result<String, DbError> {
    let name = raw.unwrap_or("").trim();
    if name.is_empty() || name.chars().count() > 120 {
        return Err(bad("bad_automation_name", json!({})));
    }
    Ok(name.to_string())
}

pub(super) async fn create(db: &mut PgConnection, table: i64, user: i64, columns: &[ColumnRow], input: Input) -> Result<Value, DbError> {
    let name = name_of(input.name.as_deref())?;
    let trigger = input.trigger.ok_or_else(|| bad("trigger_required", json!({})))?;
    let actions = input.actions.ok_or_else(|| bad("bad_action_count", json!({"max": MAX_ACTIONS})))?;
    validate(columns, &trigger, &actions)?;
    sqlx::query("SELECT pg_advisory_xact_lock($1)").bind(table).execute(&mut *db).await?;
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM db_automations WHERE table_id = $1").bind(table).fetch_one(&mut *db).await?;
    if count >= MAX_PER_TABLE {
        return Err(bad("too_many_automations", json!({"limit": MAX_PER_TABLE})));
    }
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO db_automations (table_id, name, trigger, actions, created_by) VALUES ($1, $2, $3, $4, $5) RETURNING id",
    )
    .bind(table)
    .bind(&name)
    .bind(json!(trigger))
    .bind(json!(actions))
    .bind(user)
    .fetch_one(&mut *db)
    .await?;
    get(db, table, id).await
}

async fn get(db: &mut PgConnection, table: i64, id: i64) -> Result<Value, DbError> {
    let row: Option<Row> = sqlx::query_as(&format!("{SELECT} WHERE table_id = $1 AND id = $2")).bind(table).bind(id).fetch_optional(db).await?;
    Ok(describe(row.ok_or(ApiError::NotFound)?))
}

pub(super) async fn update(db: &mut PgConnection, table: i64, id: i64, columns: &[ColumnRow], input: Input) -> Result<Value, DbError> {
    let current: Option<(String, bool, Value, Value)> =
        sqlx::query_as("SELECT name, enabled, trigger, actions FROM db_automations WHERE table_id = $1 AND id = $2 FOR UPDATE")
            .bind(table)
            .bind(id)
            .fetch_optional(&mut *db)
            .await?;
    let (name, enabled, trigger, actions) = current.ok_or(ApiError::NotFound)?;
    let name = match input.name.as_deref() { Some(_) => name_of(input.name.as_deref())?, None => name };
    let trigger = match input.trigger { Some(t) => t, None => serde_json::from_value(trigger).map_err(|_| ApiError::InvalidInput)? };
    let actions = match input.actions { Some(a) => a, None => serde_json::from_value(actions).map_err(|_| ApiError::InvalidInput)? };
    let enabled = input.enabled.unwrap_or(enabled);
    // Luật đang tắt có thể trỏ cột đã xoá; chỉ kiểm khi bật.
    if enabled {
        validate(columns, &trigger, &actions)?;
    }
    sqlx::query("UPDATE db_automations SET name = $3, enabled = $4, trigger = $5, actions = $6, last_error = NULL WHERE table_id = $1 AND id = $2")
        .bind(table)
        .bind(id)
        .bind(&name)
        .bind(enabled)
        .bind(json!(trigger))
        .bind(json!(actions))
        .execute(&mut *db)
        .await?;
    get(db, table, id).await
}

pub async fn delete(db: &mut PgConnection, table: i64, id: i64) -> Result<Value, DbError> {
    let gone = sqlx::query("DELETE FROM db_automations WHERE table_id = $1 AND id = $2").bind(table).bind(id).execute(db).await?.rows_affected();
    if gone == 0 {
        return Err(ApiError::NotFound.into());
    }
    Ok(json!({"deleted": id}))
}

// ---------------------------------------------------------------------------- chạy luật

/// Luật nào khớp lần ghi này? `before`/`after` là các ô (khoá là mã cột dạng chuỗi) trước và sau.
pub fn matches(trigger: &Trigger, created: bool, before: &Map<String, Value>, after: &Map<String, Value>) -> bool {
    match trigger {
        Trigger::RowCreated => created,
        Trigger::CellChanged { column, to, from } => {
            let key = column.to_string();
            let (old, new) = (before.get(&key), after.get(&key));
            if old == new {
                return false;
            }
            to.as_ref().is_none_or(|want| new == Some(want)) && from.as_ref().is_none_or(|want| old == Some(want))
        }
    }
}

/// Thay `{tiêu đề}` và `{Tên cột}` trong lời nhắn bằng giá trị của hàng.
pub(super) fn render(message: &str, title: &str, columns: &[ColumnRow], cells: &Map<String, Value>) -> String {
    let mut out = message.replace("{tiêu đề}", title).replace("{title}", title);
    for column in columns {
        let token = format!("{{{}}}", column.name);
        if out.contains(&token) {
            let text = match cells.get(&column.id.to_string()) {
                Some(Value::String(s)) => s.clone(),
                Some(Value::Null) | None => String::new(),
                Some(other) => other.to_string(),
            };
            out = out.replace(&token, &text);
        }
    }
    out.chars().take(MAX_MESSAGE).collect()
}

fn fold(text: &str) -> String {
    vn_text::fold_diacritics(text).to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Chạy các luật khớp sau một lần ghi hàng. `writes` là danh sách ô luật muốn đặt; trả về để gọi
/// ghi nốt (cùng giao dịch). Thông báo được xếp vào hộp thư đi ngay tại đây.
#[allow(clippy::too_many_arguments)]
pub(super) async fn run(
    db: &mut PgConnection,
    table: i64,
    row: i64,
    actor: i64,
    columns: &[ColumnRow],
    created: bool,
    before: &Map<String, Value>,
    after: &Map<String, Value>,
) -> Result<Vec<(i64, Option<Value>)>, DbError> {
    let rules: Vec<(i64, Value, Value)> =
        sqlx::query_as("SELECT id, trigger, actions FROM db_automations WHERE table_id = $1 AND enabled ORDER BY id")
            .bind(table)
            .fetch_all(&mut *db)
            .await?;
    if rules.is_empty() {
        return Ok(Vec::new());
    }
    let title: String = sqlx::query_scalar("SELECT title FROM pages WHERE id = $1").bind(row).fetch_one(&mut *db).await?;
    let mut writes: Vec<(i64, Option<Value>)> = Vec::new();
    // Ô sau khi các luật trước đã đặt: để lời nhắn nói đúng giá trị mới nhất.
    let mut now = after.clone();
    for (id, trigger, actions) in rules {
        let (Ok(trigger), Ok(actions)) = (serde_json::from_value::<Trigger>(trigger), serde_json::from_value::<Vec<Action>>(actions)) else {
            continue;
        };
        if !matches(&trigger, created, before, after) {
            continue;
        }
        let mut problem: Option<String> = None;
        for action in &actions {
            match action {
                Action::SetCell { column, value } => {
                    let Some(col) = columns.iter().find(|c| c.id == *column).filter(|c| c.kind.filterable()) else {
                        problem = Some(format!("cột {column} không còn"));
                        continue;
                    };
                    let value = if col.kind == ColumnKind::Date && value == &json!("{today}") {
                        let today: String = sqlx::query_scalar("SELECT current_date::text").fetch_one(&mut *db).await?;
                        json!(today)
                    } else {
                        value.clone()
                    };
                    if !col.kind.accepts(&value) {
                        problem = Some(format!("giá trị không hợp cột “{}”", col.name));
                        continue;
                    }
                    now.insert(column.to_string(), value.clone());
                    writes.push((*column, Some(value)));
                }
                Action::Notify { user, person_column, message } => {
                    let recipient = match (user, person_column) {
                        (Some(user), _) => Some(*user),
                        (None, Some(column)) => {
                            let name = now.get(&column.to_string()).and_then(Value::as_str).map(fold).unwrap_or_default();
                            if name.is_empty() {
                                None
                            } else {
                                let members: Vec<(i64, String)> = sqlx::query_as(
                                    "SELECT u.id, u.subject FROM workspace_members m JOIN users u ON u.id = m.user_id
                                      WHERE m.workspace_id = (SELECT workspace_id FROM pages WHERE id = $1)",
                                )
                                .bind(table)
                                .fetch_all(&mut *db)
                                .await?;
                                members.into_iter().find(|(_, s)| fold(s.strip_prefix("dev:").unwrap_or(s)) == name).map(|(id, _)| id)
                            }
                        }
                        _ => None,
                    };
                    let Some(recipient) = recipient else {
                        problem = Some("không tìm thấy người nhận thông báo".into());
                        continue;
                    };
                    // Không tự báo cho người vừa làm thay đổi.
                    if recipient == actor {
                        continue;
                    }
                    let text = render(message.as_deref().unwrap_or("Hàng “{tiêu đề}” vừa được cập nhật"), &title, columns, &now);
                    sqlx::query(
                        "INSERT INTO notification_outbox (event_key, recipient_id, page_id, comment_id, actor_id, message)
                         VALUES ('automation:' || $1 || ':' || $2 || ':' || $3 || ':' || floor(extract(epoch from clock_timestamp()) * 1000000)::text,
                                 $3, $2, NULL, $4, $5)",
                    )
                    .bind(id)
                    .bind(row)
                    .bind(recipient)
                    .bind(actor)
                    .bind(&text)
                    .execute(&mut *db)
                    .await?;
                }
            }
        }
        sqlx::query("UPDATE db_automations SET run_count = run_count + 1, last_run_at = now(), last_error = $2 WHERE id = $1")
            .bind(id)
            .bind(problem)
            .execute(&mut *db)
            .await?;
    }
    Ok(writes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cells(pairs: &[(&str, Value)]) -> Map<String, Value> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()
    }

    #[test]
    fn a_cell_trigger_fires_only_on_a_real_change_to_the_wanted_value() {
        let t = Trigger::CellChanged { column: 5, to: Some(json!("Xong")), from: None };
        assert!(matches(&t, false, &cells(&[("5", json!("Đang làm"))]), &cells(&[("5", json!("Xong"))])));
        // Ghi lại đúng giá trị cũ không phải thay đổi.
        assert!(!matches(&t, false, &cells(&[("5", json!("Xong"))]), &cells(&[("5", json!("Xong"))])));
        // Đổi sang giá trị khác thì không khớp.
        assert!(!matches(&t, false, &cells(&[("5", json!("Mới"))]), &cells(&[("5", json!("Đang làm"))])));
        // Ô trống → có giá trị là một thay đổi.
        assert!(matches(&t, false, &cells(&[]), &cells(&[("5", json!("Xong"))])));
    }

    #[test]
    fn from_and_any_change_and_row_created() {
        let from = Trigger::CellChanged { column: 5, to: None, from: Some(json!("Mới")) };
        assert!(matches(&from, false, &cells(&[("5", json!("Mới"))]), &cells(&[("5", json!("Xong"))])));
        assert!(!matches(&from, false, &cells(&[("5", json!("Khác"))]), &cells(&[("5", json!("Xong"))])));
        let any = Trigger::CellChanged { column: 5, to: None, from: None };
        assert!(matches(&any, false, &cells(&[("5", json!(1))]), &cells(&[("5", json!(2))])));
        assert!(matches(&Trigger::RowCreated, true, &cells(&[]), &cells(&[])));
        assert!(!matches(&Trigger::RowCreated, false, &cells(&[]), &cells(&[])));
    }

    #[test]
    fn messages_fill_in_the_title_and_column_values() {
        let columns = vec![ColumnRow { id: 5, name: "Trạng thái".into(), kind: ColumnKind::Select, required: false, config: json!({}) }];
        let out = render("Việc “{tiêu đề}” sang {Trạng thái}", "Soạn đề cương", &columns, &cells(&[("5", json!("Xong"))]));
        assert_eq!(out, "Việc “Soạn đề cương” sang Xong");
    }

    #[test]
    fn rules_are_checked_against_the_columns_they_use() {
        let columns = vec![
            ColumnRow { id: 1, name: "Trạng thái".into(), kind: ColumnKind::Select, required: false, config: json!({}) },
            ColumnRow { id: 2, name: "Người làm".into(), kind: ColumnKind::Text, required: false, config: json!({}) },
            ColumnRow { id: 3, name: "Thành tiền".into(), kind: ColumnKind::Formula, required: false, config: json!({}) },
            ColumnRow { id: 4, name: "Hạn".into(), kind: ColumnKind::Date, required: false, config: json!({}) },
        ];
        let good = Trigger::CellChanged { column: 1, to: Some(json!("Xong")), from: None };
        let set = |column, value| Action::SetCell { column, value };
        assert!(validate(&columns, &good, &[set(2, json!("Bình")), set(4, json!("{today}"))]).is_ok());
        // Cột tính không là đích của hành động, cũng không là cột kích hoạt.
        assert!(validate(&columns, &good, &[set(3, json!(1))]).is_err());
        assert!(validate(&columns, &Trigger::CellChanged { column: 3, to: None, from: None }, &[set(2, json!("x"))]).is_err());
        // Giá trị sai kiểu, cột không có, thiếu hành động, hay thông báo không rõ người nhận đều bị từ chối.
        assert!(validate(&columns, &good, &[set(4, json!("hôm qua"))]).is_err());
        assert!(validate(&columns, &good, &[set(99, json!("x"))]).is_err());
        assert!(validate(&columns, &good, &[]).is_err());
        assert!(validate(&columns, &good, &[Action::Notify { user: None, person_column: None, message: None }]).is_err());
        assert!(validate(&columns, &good, &[Action::Notify { user: Some(1), person_column: Some(2), message: None }]).is_err());
        assert!(validate(&columns, &good, &[Action::Notify { user: None, person_column: Some(2), message: None }]).is_ok());
    }
}
