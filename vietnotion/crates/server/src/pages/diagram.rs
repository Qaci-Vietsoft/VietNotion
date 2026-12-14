//! Khối sơ đồ viết bằng chữ: Mermaid và PlantUML.
//!
//! Nguyên văn sơ đồ luôn nằm trong dữ liệu trang, không bao giờ thay bằng ảnh đã dựng. Việc
//! dựng hình chia làm hai đường rất khác nhau:
//!
//! * **Mermaid** là thư viện JavaScript nên dựng ngay trên máy người dùng. Nội dung sơ đồ
//!   không rời máy để đi dựng hình. Ở đây máy chủ chỉ kiểm cú pháp đủ để nói khối có dựng
//!   được không, và đếm số nút để khối báo trước cho người dùng.
//! * **PlantUML** cần Java nên chạy ở một tiến trình riêng có hạn thời gian ([`super::plantuml`]),
//!   và quản trị viên tắt được cho cả không gian.

use axum::{
    body::Bytes,
    extract::{Path, State},
    http::HeaderMap,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgConnection;

use super::{decode, Ctx, Ids, Trash};
use crate::{permissions::PageRole, ApiError, AppState};

/// Tên bộ dựng hình được hỗ trợ. `plantuml` còn phụ thuộc cấu hình của từng không gian.
pub const ENGINES: &[&str] = &["mermaid", "plantuml"];

/// Các kiểu sơ đồ Mermaid được nhận. Kiểu lạ bị báo lỗi ngay tại khối thay vì để thư viện
/// phía máy khách báo một câu khó hiểu.
const MERMAID_KINDS: &[&str] = &[
    "graph",
    "flowchart",
    "sequenceDiagram",
    "classDiagram",
    "stateDiagram",
    "stateDiagram-v2",
    "erDiagram",
    "journey",
    "gantt",
    "pie",
    "mindmap",
    "timeline",
];

/// Những kiểu mà sơ đồ là một đồ thị nút — nối — nút, nên đếm được số nút.
const FLOW_KINDS: &[&str] = &["graph", "flowchart"];

/// Kết quả kiểm một sơ đồ: dựng được hay không, và nếu là đồ thị thì có mấy nút.
pub struct Checked {
    pub kind: String,
    pub nodes: Vec<String>,
}

/// Bộ dựng hình đi kèm bản phát hành, kèm giấy phép. Nhúng thẳng vào binary để danh sách
/// luôn đi cùng bản phát hành, không phụ thuộc việc ai đó nhớ chép tệp vào gói.
pub const RENDERERS_MANIFEST: &str = include_str!("../../renderers.json");

/// Giấy phép cho phép đóng gói kèm sản phẩm thương mại. Danh sách là danh sách cho phép, nên
/// một giấy phép lạ bị coi là chưa duyệt chứ không mặc nhiên được qua.
pub const BUNDLING_ALLOWED_LICENSES: &[&str] = &[
    "MIT",
    "Apache-2.0",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "ISC",
    "MPL-2.0",
];

/// Đọc danh sách bộ dựng hình đã nhúng.
pub fn renderers() -> Vec<Value> {
    serde_json::from_str::<Value>(RENDERERS_MANIFEST)
        .ok()
        .and_then(|manifest| manifest.get("renderers").cloned())
        .and_then(|list| list.as_array().cloned())
        .unwrap_or_default()
}

/// Tên bộ dựng hình, lấy từ thuộc tính `engine` của khối.
pub fn engine_of(props: &Value) -> &str {
    props
        .get("engine")
        .and_then(Value::as_str)
        .unwrap_or("mermaid")
}

/// `Ok` khi sơ đồ dựng hình được, `Err` kèm lý do bằng tiếng Việt để hiện ngay tại khối.
///
/// Sai cú pháp **không** làm hỏng việc lưu khối: nguyên văn vẫn được giữ, lý do đi vào
/// `props.error` và chỉ khối đó báo lỗi.
pub fn validate(engine: &str, source: &str) -> Result<Checked, String> {
    if !ENGINES.contains(&engine) {
        return Err(format!("Bộ dựng sơ đồ không được hỗ trợ: {engine}"));
    }
    if source.trim().is_empty() {
        return Err("Khối sơ đồ đang trống".into());
    }
    match engine {
        "plantuml" => check_plantuml(source),
        _ => check_mermaid(source),
    }
}

fn check_plantuml(source: &str) -> Result<Checked, String> {
    let body: Vec<&str> = source
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let first = body.first().copied().unwrap_or_default();
    if !first.starts_with("@start") {
        return Err("Sơ đồ PlantUML phải bắt đầu bằng @startuml".into());
    }
    let kind = first
        .trim_start_matches('@')
        .trim_start_matches("start")
        .to_string();
    let closing = format!("@end{kind}");
    if !body.iter().any(|line| *line == closing) {
        return Err(format!("Sơ đồ PlantUML thiếu dòng {closing}"));
    }
    Ok(Checked {
        kind: format!("start{kind}"),
        nodes: Vec::new(),
    })
}

fn check_mermaid(source: &str) -> Result<Checked, String> {
    let mut lines = source
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("%%"));
    let header = lines.next().unwrap_or_default();
    let kind = header
        .split([' ', '\t'])
        .next()
        .unwrap_or_default()
        .trim_end_matches(';')
        .to_string();
    if !MERMAID_KINDS.contains(&kind.as_str()) {
        return Err(format!(
            "Mermaid không biết kiểu sơ đồ \"{kind}\"; hãy bắt đầu bằng graph, flowchart, \
             sequenceDiagram…"
        ));
    }
    balanced(source)?;
    let nodes = if FLOW_KINDS.contains(&kind.as_str()) {
        flow_nodes(lines)
    } else {
        Vec::new()
    };
    Ok(Checked { kind, nodes })
}

/// Ngoặc trong nhãn nút phải đóng đủ, nếu không thư viện phía máy khách sẽ dừng giữa chừng.
/// Bỏ qua phần nằm trong dấu nháy, vì nhãn có quyền chứa ngoặc lẻ.
fn balanced(source: &str) -> Result<(), String> {
    let mut stack: Vec<char> = Vec::new();
    let mut quote: Option<char> = None;
    for current in source.chars() {
        if let Some(open) = quote {
            if current == open {
                quote = None;
            }
            continue;
        }
        match current {
            '"' => quote = Some('"'),
            '[' | '{' | '(' => stack.push(current),
            ']' | '}' | ')' => {
                let expected = match current {
                    ']' => '[',
                    '}' => '{',
                    _ => '(',
                };
                if stack.pop() != Some(expected) {
                    return Err(format!("Dấu {current} không có {expected} tương ứng"));
                }
            }
            _ => {}
        }
    }
    if quote.is_some() {
        return Err("Còn một dấu nháy kép chưa được đóng".into());
    }
    match stack.pop() {
        Some(open) => Err(format!("Dấu {open} chưa được đóng")),
        None => Ok(()),
    }
}

/// Ký tự dựng nên một toán tử nối: `-->`, `---`, `-.->`, `==>`, `~~~`…
fn is_link_char(c: char) -> bool {
    matches!(c, '-' | '=' | '>' | '<' | '.' | '~')
}

/// Ba toán tử **mở** một nối có nhãn: `A -- nhãn --> B`. Chữ ngay sau chúng là nhãn của
/// đường nối chứ không phải tên nút; mọi toán tử nối khác đều đóng một đường nối, nên chữ
/// ngay sau nó là một nút.
const LABEL_OPENERS: &[&str] = &["--", "==", "-."];

/// Tên các nút trong một sơ đồ luồng, theo thứ tự gặp và không lặp.
///
/// Đi dọc từng dòng và chia thành ba loại: nhãn trong ngoặc (`A[Bắt đầu]`), toán tử nối, và
/// chữ ở giữa. Chữ đứng sau một toán tử đóng là một nút; chữ đứng sau một toán tử mở là nhãn
/// của đường nối. Nhờ vậy `B -- Có --> C` cho đúng hai nút `B` và `C`, không nhận nhầm chữ
/// "Có" làm nút thứ ba.
fn flow_nodes<'a>(lines: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut nodes: Vec<String> = Vec::new();
    for line in lines {
        let line = line.trim_end_matches(';').trim();
        // `subgraph`, `end`, `style`, `classDef`, `click`… không khai báo nút.
        let first_word = line.split([' ', '\t']).next().unwrap_or_default();
        if matches!(
            first_word,
            "subgraph"
                | "end"
                | "style"
                | "classDef"
                | "class"
                | "click"
                | "linkStyle"
                | "direction"
        ) {
            continue;
        }
        let chars: Vec<char> = line.chars().collect();
        let mut index = 0;
        // Đầu dòng là chỗ của một nút.
        let mut expecting_node = true;
        let mut pending = String::new();
        while index < chars.len() {
            let current = chars[index];
            // Nhãn trong ngoặc có quyền chứa cả `-` lẫn `>`, nên nuốt trọn theo cặp ngoặc.
            if matches!(current, '[' | '{' | '(') {
                let mut depth = 0usize;
                while index < chars.len() {
                    match chars[index] {
                        '[' | '{' | '(' => depth += 1,
                        ']' | '}' | ')' => {
                            depth -= 1;
                            if depth == 0 {
                                index += 1;
                                break;
                            }
                        }
                        _ => {}
                    }
                    index += 1;
                }
                continue;
            }
            // Nhãn dạng `-->|chữ|B` nằm giữa hai dấu sổ đứng.
            if current == '|' {
                index += 1;
                while index < chars.len() && chars[index] != '|' {
                    index += 1;
                }
                index += 1;
                continue;
            }
            if is_link_char(current) {
                take_node(&mut pending, expecting_node, &mut nodes);
                let start = index;
                while index < chars.len() && is_link_char(chars[index]) {
                    index += 1;
                }
                let operator: String = chars[start..index].iter().collect();
                expecting_node = !LABEL_OPENERS.contains(&operator.as_str());
                continue;
            }
            pending.push(current);
            index += 1;
        }
        take_node(&mut pending, expecting_node, &mut nodes);
    }
    nodes
}

/// Lấy định danh ở đầu đoạn chữ đang gom, nếu đoạn đó đứng ở chỗ của một nút.
fn take_node(pending: &mut String, expecting_node: bool, nodes: &mut Vec<String>) {
    let segment = std::mem::take(pending);
    if !expecting_node {
        return;
    }
    let name: String = segment
        .trim()
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    if !name.is_empty() && !nodes.contains(&name) {
        nodes.push(name);
    }
}

// ---------------------------------------------------------------------------------------
// Đường HTTP: cấu hình của không gian, danh sách bộ dựng hình, và dựng PlantUML.
// ---------------------------------------------------------------------------------------

/// PlantUML có đang bật cho không gian này không.
///
/// Không có hàng cấu hình nghĩa là đang bật: không gian mới dùng được ngay, chỉ khi quản trị
/// viên tắt mới sinh ra một hàng.
pub(crate) async fn plantuml_enabled(
    db: &mut PgConnection,
    workspace: i64,
) -> Result<bool, ApiError> {
    Ok(sqlx::query_scalar::<_, bool>(
        "SELECT plantuml_enabled FROM workspace_diagram_settings WHERE workspace_id = $1",
    )
    .bind(workspace)
    .fetch_optional(db)
    .await?
    .unwrap_or(true))
}

/// Những bộ dựng hình người dùng chèn được ở không gian này, theo đúng thứ tự hiện trong
/// danh sách lệnh gạch chéo. Máy khách lấy danh sách này chứ không tự đoán, nên khi quản trị
/// viên tắt PlantUML thì lệnh chèn cũng biến mất khỏi danh sách.
fn available_engines(plantuml_enabled: bool) -> Vec<&'static str> {
    ENGINES
        .iter()
        .copied()
        .filter(|engine| *engine != "plantuml" || plantuml_enabled)
        .collect()
}

/// `GET /api/workspaces/:workspace/diagram-settings`
pub(crate) async fn settings(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(ids): Path<Ids>,
) -> Result<Json<Value>, ApiError> {
    let workspace = ids.workspace.ok_or(ApiError::NotFound)?;
    let mut ctx = Ctx::begin(&state, &headers).await?;
    ctx.member_of(workspace).await?;
    let user = ctx.user;
    let enabled = plantuml_enabled(ctx.db(), workspace).await?;
    let is_admin = admin_of(ctx.db(), workspace, user).await?;
    ctx.commit().await?;
    Ok(Json(json!({
        "plantuml_enabled": enabled,
        "engines": available_engines(enabled),
        "can_configure": is_admin,
        "plantuml_configured": state.plantuml().is_some(),
    })))
}

#[derive(Deserialize)]
struct SettingsPatch {
    plantuml_enabled: bool,
}

/// `PUT /api/workspaces/:workspace/diagram-settings` — chỉ quản trị viên của không gian.
pub(crate) async fn configure(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(ids): Path<Ids>,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    let workspace = ids.workspace.ok_or(ApiError::NotFound)?;
    let input: SettingsPatch = decode(&body)?;
    let mut ctx = Ctx::begin(&state, &headers).await?;
    ctx.member_of(workspace).await?;
    let user = ctx.user;
    if !admin_of(ctx.db(), workspace, user).await? {
        return Err(ApiError::Forbidden);
    }
    sqlx::query(
        "INSERT INTO workspace_diagram_settings (workspace_id, plantuml_enabled, updated_by)
         VALUES ($1, $2, $3)
         ON CONFLICT (workspace_id) DO UPDATE
            SET plantuml_enabled = excluded.plantuml_enabled,
                updated_by = excluded.updated_by,
                updated_at = now()",
    )
    .bind(workspace)
    .bind(input.plantuml_enabled)
    .bind(user)
    .execute(ctx.db())
    .await?;
    ctx.commit().await?;
    Ok(Json(json!({
        "plantuml_enabled": input.plantuml_enabled,
        "engines": available_engines(input.plantuml_enabled),
    })))
}

async fn admin_of(db: &mut PgConnection, workspace: i64, user: i64) -> Result<bool, ApiError> {
    Ok(sqlx::query_scalar::<_, i32>(
        "SELECT 1 FROM workspace_members
         WHERE workspace_id = $1 AND user_id = $2 AND role = 'admin'",
    )
    .bind(workspace)
    .bind(user)
    .fetch_optional(db)
    .await?
    .is_some())
}

/// `GET /api/renderers` — danh sách bộ dựng hình kèm giấy phép, đi cùng bản phát hành.
pub(crate) async fn renderer_list() -> Json<Value> {
    Json(json!({
        "renderers": renderers(),
        "bundling_allowed_licenses": BUNDLING_ALLOWED_LICENSES,
    }))
}

#[derive(Deserialize)]
struct RenderRequest {
    source: String,
}

/// `POST /api/pages/:page/diagrams/render` — dựng một sơ đồ PlantUML thành SVG.
///
/// Mermaid không đi qua đây: nó dựng ngay trên máy người dùng, nên nội dung sơ đồ Mermaid
/// không bao giờ được gửi lên máy chủ để dựng hình.
pub(crate) async fn render(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(ids): Path<Ids>,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    let input: RenderRequest = decode(&body)?;
    let mut ctx = Ctx::begin(&state, &headers).await?;
    let page = ctx.open(ids.page()?, PageRole::Viewer, Trash::Live).await?;
    let enabled = plantuml_enabled(ctx.db(), page.workspace).await?;
    ctx.commit().await?;
    if !enabled {
        return Err(ApiError::Rejected(
            "Quản trị viên đã tắt khối PlantUML cho không gian này".into(),
        ));
    }
    if let Err(reason) = validate("plantuml", &input.source) {
        return Ok(Json(json!({"error": reason})));
    }
    let Some(renderer) = state.plantuml() else {
        return Ok(Json(json!({
            "error": super::plantuml::RenderError::NotConfigured.message()
        })));
    };
    match renderer.render(&input.source).await {
        Ok(svg) => Ok(Json(json!({"svg": svg}))),
        // Quá hạn hay PlantUML báo lỗi đều là chuyện của riêng khối đó: trả 200 kèm lý do để
        // khối hiện nguyên văn chữ, chứ không làm hỏng cả yêu cầu của trang.
        Err(error) => Ok(Json(json!({"error": error.message()}))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_four_node_flowchart_is_read_as_four_nodes() {
        let source = "graph TD\n  A[Bắt đầu] --> B{Hợp lệ?}\n  B -- Có --> C[Lưu]\n  B -- Không --> D[Báo lỗi]";
        let checked = validate("mermaid", source).unwrap();
        assert_eq!(checked.kind, "graph");
        assert_eq!(checked.nodes, vec!["A", "B", "C", "D"]);
    }

    #[test]
    fn unbalanced_labels_and_unknown_kinds_report_a_reason() {
        assert!(validate("mermaid", "graph TD\n A[Chưa đóng --> B").is_err());
        assert!(validate("mermaid", "so_do TD\n A --> B").is_err());
        assert!(validate("mermaid", "   ").is_err());
        assert!(validate("mermaid", "sequenceDiagram\n A->>B: chào").is_ok());
    }

    #[test]
    fn plantuml_needs_a_matching_start_and_end() {
        assert!(validate("plantuml", "@startuml\nAlice -> Bob\n@enduml").is_ok());
        assert!(validate("plantuml", "Alice -> Bob").is_err());
        assert!(validate("plantuml", "@startuml\nAlice -> Bob").is_err());
    }

    #[test]
    fn every_bundled_renderer_has_a_license_cleared_for_bundling() {
        let renderers = renderers();
        assert!(
            !renderers.is_empty(),
            "danh sách bộ dựng hình không được rỗng"
        );
        for renderer in renderers {
            let name = renderer["name"].as_str().expect("bộ dựng hình phải có tên");
            let license = renderer["license"]
                .as_str()
                .unwrap_or_else(|| panic!("{name} phải ghi giấy phép"));
            if renderer["bundled"].as_bool().unwrap_or(false) {
                assert!(
                    BUNDLING_ALLOWED_LICENSES.contains(&license),
                    "{name} đóng gói kèm sản phẩm nhưng giấy phép {license} chưa được duyệt"
                );
            }
        }
    }
}
