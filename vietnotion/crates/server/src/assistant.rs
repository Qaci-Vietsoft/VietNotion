//! Khung chat AI: hỏi đáp trên nội dung VietNotion, trong phạm vi người dùng cho phép.
//!
//! Ba phạm vi, mỗi phạm vi rộng hơn phạm vi trước và giao diện phải xin phép người dùng trước
//! khi mở rộng — cùng tinh thần với cách Claude xin quyền trước khi đọc ra ngoài thư mục:
//!
//! * `page` — chỉ trang đang mở;
//! * `workspace` — mọi trang trong không gian đang mở mà người hỏi được xem;
//! * `all` — mọi không gian người hỏi là thành viên.
//!
//! Hai bất biến, cùng mọi đường khác của hệ thống:
//!
//! 1. **Quyền trước, đọc sau.** Trang nằm ngoài quyền xem của người hỏi không bao giờ vào
//!    ngữ cảnh — không phải lọc câu trả lời sau, mà không đọc ngay từ đầu. Cả ba phạm vi đi qua
//!    đúng hàm kiểm quyền chung (`effective_role`), phạm vi rộng dùng lại tầng truy xuất của ô
//!    tìm kiếm nên hai đường luôn thấy cùng một tập trang.
//! 2. **Không chữ nào tới mô hình mà chưa che định danh.** Câu hỏi và ngữ cảnh đi cùng một
//!    khối văn bản qua [`Gateway::send`]; phần đã gửi được trả về để người dùng xem tận mắt.
//!
//! Hội thoại không lưu: không có bảng, không ghi nhật ký nội dung.

use axum::{extract::State, http::HeaderMap, routing::{get, post}, Json, Router};
use llm_gateway::{Gateway, Task};
use std::collections::BTreeSet;

use pii_shield::{PiiKind, ShieldSession};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::{PgConnection, Postgres, Transaction};

use crate::{
    permissions::{authorize, PageRole},
    search_data::retrieval::retrieve,
    ApiError, AppState, ModelHandle,
};

/// Ngữ cảnh tối đa cho mỗi trang, và số trang tối đa đưa vào một câu hỏi.
const PAGE_CHARS: usize = 1_500;
const MAX_SOURCES: usize = 6;

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route("/api/ai/chat", post(chat))
        .route("/api/ai/status", get(status))
        .route("/api/ai/warmup", post(warm_up))
}

/// Trạng thái Copilot cho giao diện: mô hình nào, đã nạp sẵn chưa. Không gửi văn bản nào.
///
/// Với công cụ AI dòng lệnh (`cli`), "sẵn sàng" nghĩa là công cụ đã đăng nhập trên máy chủ; `signed_in`
/// là `null` khi công cụ không cho biết (Gemini CLI), lúc đó lỗi đăng nhập hiện ra ở câu trả lời.
async fn status(State(state): State<AppState>, headers: HeaderMap) -> Result<Json<Value>, ApiError> {
    state.user(&headers).await?;
    match state.model() {
        None => {
            let kind = if state.ai.is_some() { "fake" } else { "none" };
            Ok(Json(json!({"kind": kind, "ready": state.ai.is_some()})))
        }
        Some(ModelHandle::Local(model)) => {
            let ready = model.status().await.unwrap_or(false);
            Ok(Json(json!({"kind": "model", "model": model.model(), "ready": ready})))
        }
        Some(ModelHandle::Cli(model)) => {
            let signed_in = model.status().await;
            Ok(Json(json!({
                "kind": "model",
                "model": model.model(),
                "ready": signed_in.unwrap_or(true),
                "cli": model.tool().program(),
                "signed_in": signed_in,
                "login": model.tool().login_command(),
            })))
        }
    }
}

/// Đánh thức máy mô hình (có thể đang tắt): trả về ngay, lời gọi chạy nền. Công cụ dòng lệnh không
/// cần đánh thức.
async fn warm_up(State(state): State<AppState>, headers: HeaderMap) -> Result<Json<Value>, ApiError> {
    state.user(&headers).await?;
    let local = matches!(state.model(), Some(ModelHandle::Local(_)));
    if local {
        let state = state.clone();
        tokio::spawn(async move {
            if let Some(ModelHandle::Local(model)) = state.model() {
                let _ = model.status().await;
            }
        });
    }
    Ok(Json(json!({"started": local})))
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
enum Scope {
    Page,
    Workspace,
    All,
}

impl Scope {
    fn as_str(self) -> &'static str {
        match self {
            Scope::Page => "page",
            Scope::Workspace => "workspace",
            Scope::All => "all",
        }
    }

    /// Phạm vi kế tiếp để đề nghị khi phạm vi hiện tại không có thông tin.
    fn wider(self) -> Option<Scope> {
        match self {
            Scope::Page => Some(Scope::Workspace),
            Scope::Workspace => Some(Scope::All),
            Scope::All => None,
        }
    }
}

#[derive(Deserialize)]
struct ChatInput {
    question: String,
    scope: Scope,
    page: Option<i64>,
    workspace: Option<i64>,
}

/// Một trang được đưa vào ngữ cảnh.
struct Source {
    page: i64,
    title: String,
    workspace: i64,
    workspace_name: String,
    text: String,
    /// Từng khối của trang (id khối; `None` cho dòng ô của hàng bảng dữ liệu), theo thứ tự.
    blocks: Vec<(Option<i64>, String)>,
    /// Điểm của tầng truy xuất (BM25); `None` ở phạm vi một trang, nơi không xếp hạng.
    score: Option<f64>,
}

/// Số đoạn tối đa hiện cho mỗi trang.
const PASSAGES_PER_PAGE: usize = 3;

/// Từ quá phổ biến để coi là khớp (hư từ, từ để hỏi). Chỉ dùng để chấm và tô đoạn, không ảnh
/// hưởng tầng truy xuất.
const STOPWORDS: &[&str] = &[
    "la", "va", "cua", "co", "khong", "cho", "trong", "thi", "nhung", "cac", "gi", "nao", "bao",
    "nhieu", "khi", "duoc", "de", "voi", "mot", "nhu", "the", "nay", "do", "o", "tai", "ve", "ai",
    "sao", "may", "hay", "hoac", "neu", "da", "dang", "se", "can", "phai",
];

/// Các đoạn khớp câu hỏi của từng trang, theo thứ tự trang của tầng truy xuất.
///
/// Mỗi đoạn là một khối nguyên vẹn kèm vị trí (đơn vị UTF-16, đúng cách JavaScript đếm) của
/// các từ khớp câu hỏi để giao diện tô đậm. Chấm điểm đoạn: cặp âm tiết liền nhau khớp tính 2,
/// âm tiết lẻ khớp (bỏ hư từ) tính 1 — cùng cách so với ô tìm kiếm.
fn passages(question: &str, sources: &[Source]) -> Vec<Value> {
    let asked = syllables(question);
    let pairs: Vec<(String, String)> = asked
        .windows(2)
        .map(|pair| (pair[0].clone(), pair[1].clone()))
        .collect();
    let words: Vec<&String> = asked
        .iter()
        .filter(|word| word.chars().count() >= 2 && !STOPWORDS.contains(&word.as_str()))
        .collect();
    // (điểm xếp hạng, thứ tự gốc của tầng truy xuất, kết quả) — xếp lại ở cuối.
    let mut out: Vec<(f64, usize, Value)> = Vec::new();
    for (position, source) in sources.iter().enumerate() {
        let title = syllables(&source.title);
        let mut scored: Vec<(usize, usize, &Option<i64>, &String)> = Vec::new();
        for (order, (block, text)) in source.blocks.iter().enumerate() {
            let have = syllables(text);
            // Đoạn cộng tên trang phải phủ quá nửa số từ có nghĩa của câu hỏi. Gõ không dấu
            // thì một âm tiết trùng rất nhiều chữ ("ly" trong "lý do", "nghi" trong "đề nghị"),
            // nên chỉ đếm vài từ trùng lẻ tẻ sẽ coi nhầm một đoạn không liên quan là tìm thấy.
            // Đúng một nửa cũng chưa đủ: "Quy trình nghỉ phép thế nào?" có bốn từ có nghĩa, một
            // tiêu đề "Quy trình" bất kỳ phủ được hai từ chung chung mà thiếu hẳn chủ đề "nghỉ phép".
            let covered = words
                .iter()
                .filter(|word| have.contains(word) || title.contains(word))
                .count();
            if covered * 2 <= words.len() && covered < words.len() {
                continue;
            }
            let pair_hits = have
                .windows(2)
                .filter(|w| pairs.iter().any(|(a, b)| &w[0] == a && &w[1] == b))
                .count();
            let word_hits = have.iter().filter(|w| words.contains(w)).count();
            let score = pair_hits * 2 + word_hits;
            // Một âm tiết lẻ trùng chưa đủ khi câu hỏi có nhiều âm tiết (như "trình" trong
            // "Lộ trình" và "Quy trình"); câu hỏi một từ thì một từ trùng là đủ.
            if pair_hits > 0
                || (pairs.is_empty() && word_hits > 0)
                || (words.len() <= 2 && word_hits > 0)
            {
                scored.push((score, order, block, text));
            }
        }
        if scored.is_empty() {
            // Không đoạn nào khớp nhưng tiêu đề khớp: vẫn đưa trang ra, kèm đoạn đầu trang.
            let title_hit = title
                .windows(2)
                .any(|w| pairs.iter().any(|(a, b)| &w[0] == a && &w[1] == b))
                || (pairs.is_empty() && title.iter().any(|w| words.contains(&w)));
            match source.blocks.first() {
                Some((block, text)) if title_hit => scored.push((0, 0, block, text)),
                _ => continue,
            }
        }
        scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        let rank = page_rank(&title, &pairs, &words, &scored);
        scored.truncate(PASSAGES_PER_PAGE);
        // Hiện theo thứ tự trong trang, không theo điểm: đọc liền mạch hơn.
        scored.sort_by_key(|item| item.1);
        out.push((rank, position, json!({
            "page_id": source.page,
            "title": source.title,
            "workspace_id": source.workspace,
            "workspace": source.workspace_name,
            "score": source.score,
            "passages": scored.iter().map(|(score, _, block, text)| json!({
                "block_id": block,
                "text": text,
                "score": score,
                "marks": marks(text, &words),
            })).collect::<Vec<_>>(),
        })));
    }
    // Trang đúng chủ đề lên trước: điểm xếp hạng giảm dần, bằng nhau thì giữ thứ tự của tầng truy xuất.
    out.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    out.into_iter().map(|(_, _, value)| value).collect()
}

/// Điểm xếp hạng một trang theo mức "đúng chủ đề", không chỉ "có chữ trùng".
///
/// Tên trang khớp câu hỏi là dấu hiệu mạnh nhất (trang nói về đúng điều đang hỏi); rồi tới đoạn
/// khớp nhất và số đoạn khớp — một trang có nhiều đoạn khớp hơn một trang chỉ có một dòng trùng.
/// Dòng ô của bảng dữ liệu (không có mã khối) chỉ tính nửa điểm: một hàng khớp ngẫu nhiên trong
/// một bảng dài không đáng đứng trên trang viết riêng về chủ đề đó.
fn page_rank(
    title: &[String],
    pairs: &[(String, String)],
    words: &[&String],
    scored: &[(usize, usize, &Option<i64>, &String)],
) -> f64 {
    let title_pairs = title
        .windows(2)
        .filter(|w| pairs.iter().any(|(a, b)| &w[0] == a && &w[1] == b))
        .count();
    let title_words = title.iter().filter(|w| words.contains(w)).count();
    let weighted = |(score, _, block, _): &(usize, usize, &Option<i64>, &String)| {
        let base = *score as f64;
        if block.is_none() { base * 0.5 } else { base }
    };
    let best = scored.iter().map(weighted).fold(0.0, f64::max);
    let breadth = scored.iter().filter(|item| item.2.is_some()).count().min(PASSAGES_PER_PAGE) as f64;
    title_pairs as f64 * 6.0 + title_words as f64 * 3.0 + best + breadth
}

/// Đoạn khớp nhất của một trang với `query` — cho ô tìm kiếm mở thẳng tới đúng chỗ. Cùng cách chấm với
/// Hỏi VietNotion (cặp âm tiết khớp 2 điểm, âm tiết lẻ 1 điểm, bỏ hư từ), nên hai nơi dẫn tới cùng một
/// đoạn. `None` khi không đoạn nào đủ khớp (trang chỉ khớp nhờ tên): giao diện khi đó chỉ mở trang.
pub(crate) async fn best_passage(db: &mut PgConnection, page: i64, query: &str) -> Option<Value> {
    let source = load(db, page).await.ok()?;
    let results = passages(query, std::slice::from_ref(&source));
    let best = results
        .first()?
        .get("passages")?
        .as_array()?
        .iter()
        // Điểm bằng nhau thì lấy đoạn đứng trước (đọc từ trên xuống).
        .fold(None::<&Value>, |best, item| match best {
            Some(current) if current["score"].as_u64() >= item["score"].as_u64() => Some(current),
            _ => Some(item),
        })?
        .clone();
    // Khối tiêu đề trang (`block_id` rỗng) là dòng ô của bảng, không có khối để cuộn tới.
    best["block_id"].as_i64()?;
    // Điểm 0 là đoạn đầu trang đưa kèm vì tên trang khớp (Hỏi VietNotion cần), không phải đoạn khớp thật.
    (best["score"].as_u64()? > 0).then_some(best)
}

/// Vị trí `[đầu, cuối)` (đơn vị UTF-16) của các từ trong `text` trùng một từ của câu hỏi.
fn marks(text: &str, words: &[&String]) -> Vec<[usize; 2]> {
    let mut found = Vec::new();
    let mut start: Option<(usize, String)> = None;
    let mut offset = 0;
    let close = |from: usize, word: &str, to: usize, found: &mut Vec<[usize; 2]>| {
        let folded = vn_text::fold_diacritics(word).to_lowercase();
        if words.iter().any(|w| **w == folded) {
            found.push([from, to]);
        }
    };
    for c in text.chars() {
        if c.is_alphanumeric() {
            match start.as_mut() {
                Some((_, word)) => word.push(c),
                None => start = Some((offset, c.to_string())),
            }
        } else if let Some((from, word)) = start.take() {
            close(from, &word, offset, &mut found);
        }
        offset += c.len_utf16();
    }
    if let Some((from, word)) = start.take() {
        close(from, &word, offset, &mut found);
    }
    found
}

async fn chat(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<ChatInput>,
) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let question = input.question.trim().to_string();
    if question.is_empty() || question.chars().count() > 2_000 {
        return Err(ApiError::InvalidInput);
    }
    let gateway = state.gateway_for(&headers)?;
    let gateway: &Gateway = &gateway;
    let pool = state.db.as_ref().ok_or(ApiError::Unavailable)?;

    let sources = {
        let mut tx = pool.begin().await?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE")
            .execute(&mut *tx)
            .await?;
        let sources = gather(&state, &mut tx, user, &input, &question).await?;
        tx.commit().await?;
        sources
    };

    // Không trang nào trong phạm vi: không gọi mô hình — không có gì để gửi.
    if sources.is_empty() {
        return reply(
            gateway,
            &input,
            llm_gateway::NOT_FOUND.to_string(),
            &sources,
            String::new(),
            false,
            &question,
            BTreeSet::new(),
        )
        .map(Json);
    }

    // Không đoạn nào khớp câu hỏi: trả "không tìm thấy" ngay, không đưa tài liệu không liên quan cho
    // mô hình (mô hình nhỏ dễ ghép ý từ nguồn lạc đề thành câu trả lời sai).
    if passages(&question, &sources).is_empty() {
        return reply(
            gateway,
            &input,
            llm_gateway::NOT_FOUND.to_string(),
            &sources,
            String::new(),
            false,
            &question,
            BTreeSet::new(),
        )
        .map(Json);
    }

    let mut text = format!("Câu hỏi: {question}\n");
    for (index, source) in sources.iter().enumerate() {
        text.push_str(&format!(
            "\n[{}] {}\n{}\n",
            index + 1,
            source.title,
            source.text
        ));
    }

    // Bảng chỗ giữ chỉ sống trong `session`, bị xoá ngay sau khi khôi phục câu trả lời.
    let mut session = ShieldSession::new();
    // Rào chắn đầu ra: tên người khôi phục đầy đủ, số định danh chỉ hiện dạng che một phần.
    let completion = gateway
        .send_guarded(&mut session, Task::Answer, &text)
        .await
        .map_err(|error| ApiError::Rejected(error.to_string()))?;
    session.end();

    // "Tìm thấy" nghĩa là có đoạn khớp để hiện — cùng một tiêu chí với phần hiện ra, để giao
    // diện không bao giờ vừa báo tìm thấy vừa trống, hay vừa có đoạn vừa xin đọc rộng ra.
    let found = !passages(&question, &sources).is_empty();
    reply(
        gateway,
        &input,
        completion.text,
        &sources,
        completion.prompt_sent,
        found,
        &question,
        completion.withheld,
    )
    .map(Json)
}

/// Câu trả lời gửi về giao diện, sau rào chắn đầu ra.
///
/// Mọi chữ hiện ra (câu trả lời, tên trang, đoạn trích) được quét lại bằng đủ các lớp nhận dạng
/// và che một phần số định danh nhạy cảm — kể cả định danh không đi qua chỗ giữ (mô hình tự viết,
/// hay nằm sẵn trong đoạn trích). Người có quyền mở trang nguồn vẫn đọc được bản đầy đủ ở đó;
/// Copilot không đọc to số định danh ra (Nghị định 13/2023/NĐ-CP, OWASP LLM02).
#[allow(clippy::too_many_arguments)]
fn reply(
    gateway: &Gateway,
    input: &ChatInput,
    answer: String,
    sources: &[Source],
    sent: String,
    found: bool,
    question: &str,
    mut withheld: BTreeSet<PiiKind>,
) -> Result<Value, ApiError> {
    let mut body = json!({
        // Đoạn tìm được, theo trang: giao diện hiện cái này thay cho câu trả lời của mô hình.
        "results": passages(question, sources),
        "answer": answer,
        "scope": input.scope.as_str(),
        "found": found,
        // Phạm vi rộng hơn để giao diện xin phép, chỉ khi phạm vi này chưa có câu trả lời.
        "suggest_scope": if found { None } else { input.scope.wider().map(Scope::as_str) },
        "sources": sources.iter().enumerate().map(|(index, source)| json!({
            "n": index + 1,
            "page_id": source.page,
            "title": source.title,
            "workspace_id": source.workspace,
            "workspace": source.workspace_name,
        })).collect::<Vec<_>>(),
        "prompt_sent": sent,
    });
    let mut guard = |text: &mut Value| -> Result<(), ApiError> {
        let Some(raw) = text.as_str() else {
            return Ok(());
        };
        let redaction = gateway
            .redact_shown(raw)
            .map_err(|error| ApiError::Rejected(error.to_string()))?;
        withheld.extend(redaction.withheld);
        *text = Value::String(redaction.text);
        Ok(())
    };
    guard(&mut body["answer"])?;
    for result in body["results"].as_array_mut().into_iter().flatten() {
        guard(&mut result["title"])?;
        for passage in result["passages"].as_array_mut().into_iter().flatten() {
            guard(&mut passage["text"])?;
        }
    }
    for source in body["sources"].as_array_mut().into_iter().flatten() {
        guard(&mut source["title"])?;
    }
    let asked = pii_shield::requested_kinds(question);
    let names = |kinds: &BTreeSet<PiiKind>| {
        kinds.iter().map(|kind| kind.display_name()).collect::<Vec<_>>()
    };
    body["guardrail"] = json!({
        // Loại định danh đã bị che một phần trong phần hiện ra.
        "withheld": names(&withheld),
        // Loại định danh câu hỏi đòi xem (rail đầu vào).
        "asked": names(&asked),
    });
    Ok(body)
}

/// Gom các trang trong phạm vi, sau khi đã kiểm quyền.
async fn gather(
    state: &AppState,
    tx: &mut Transaction<'_, Postgres>,
    user: i64,
    input: &ChatInput,
    question: &str,
) -> Result<Vec<Source>, ApiError> {
    match input.scope {
        Scope::Page => {
            let page = input.page.ok_or(ApiError::InvalidInput)?;
            authorize(tx, page, user, PageRole::Viewer).await?;
            Ok(vec![load(tx, page).await?])
        }
        Scope::Workspace => {
            let workspace = input.workspace.ok_or(ApiError::InvalidInput)?;
            member(tx, workspace, user).await?;
            from_workspaces(state, tx, user, &[workspace], question).await
        }
        Scope::All => {
            let workspaces: Vec<i64> = sqlx::query_scalar(
                "SELECT workspace_id FROM workspace_members WHERE user_id = $1 ORDER BY workspace_id",
            )
            .bind(user)
            .fetch_all(&mut **tx)
            .await?;
            from_workspaces(state, tx, user, &workspaces, question).await
        }
    }
}

/// Truy xuất trong từng không gian bằng đúng tầng của ô tìm kiếm, rồi trộn theo điểm.
async fn from_workspaces(
    state: &AppState,
    tx: &mut Transaction<'_, Postgres>,
    user: i64,
    workspaces: &[i64],
    question: &str,
) -> Result<Vec<Source>, ApiError> {
    let mut hits = Vec::new();
    for &workspace in workspaces {
        for hit in retrieve(state, tx, workspace, user, question, MAX_SOURCES).await? {
            hits.push((hit.score, hit.page_id.0));
        }
    }
    hits.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut sources = Vec::new();
    for (score, page) in hits.into_iter().take(MAX_SOURCES) {
        let mut source = load(tx, page).await?;
        source.score = Some(score);
        sources.push(source);
    }
    Ok(sources)
}

async fn member(db: &mut PgConnection, workspace: i64, user: i64) -> Result<(), ApiError> {
    let found: Option<i64> = sqlx::query_scalar(
        "SELECT workspace_id FROM workspace_members WHERE workspace_id = $1 AND user_id = $2",
    )
    .bind(workspace)
    .bind(user)
    .fetch_optional(db)
    .await?;
    // Người ngoài nhận NotFound, không lộ cả sự tồn tại của không gian.
    found.map(|_| ()).ok_or(ApiError::NotFound)
}

/// Nội dung một trang dưới dạng Markdown, cắt ở `PAGE_CHARS` ký tự.
async fn load(db: &mut PgConnection, page: i64) -> Result<Source, ApiError> {
    let (title, workspace, workspace_name): (String, i64, String) = sqlx::query_as(
        "SELECT p.title, w.id, w.name FROM pages p JOIN workspaces w ON w.id = p.workspace_id
          WHERE p.id = $1",
    )
    .bind(page)
    .fetch_one(&mut *db)
    .await?;
    let rows: Vec<(i64, String, String)> = sqlx::query_as(
        "SELECT id, block_type, content FROM page_blocks WHERE page_id = $1
          ORDER BY position, id",
    )
    .bind(page)
    .fetch_all(&mut *db)
    .await?;
    // Trang là một hàng của bảng dữ liệu: thêm các ô, chiếu đúng như chỉ mục tìm kiếm chiếu.
    let cells: Option<String> = sqlx::query_scalar(&format!(
        "SELECT {} FROM pages p WHERE p.id = $1",
        crate::search_data::retrieval::ROW_CELLS_SQL
    ))
    .bind(page)
    .fetch_one(&mut *db)
    .await?;
    // Khung viết tay chỉ vào ngữ cảnh mô hình nếu có chú thích; khi đó chú thích là nội dung.
    let mut blocks: Vec<(Option<i64>, String)> = rows
        .into_iter()
        .filter(|(_, kind, content)| {
            !content.trim().is_empty()
                && !(kind == "handwriting" && content.starts_with("Ghi chép viết tay ("))
                && !(kind == "canvas" && content.starts_with("Bảng vẽ tự do ("))
        })
        .map(|(id, _, content)| (Some(id), content))
        .collect();
    if let Some(cells) = cells.filter(|cells| !cells.trim().is_empty()) {
        blocks.push((None, cells));
    }
    let mut text = String::new();
    for line in blocks.iter().map(|(_, line)| line) {
        if text.chars().count() + line.chars().count() > PAGE_CHARS {
            break;
        }
        text.push_str(line);
        text.push('\n');
    }
    Ok(Source {
        page,
        title,
        workspace,
        workspace_name,
        text,
        blocks,
        score: None,
    })
}

/// Âm tiết không dấu, chữ thường, bỏ dấu câu.
fn syllables(text: &str) -> Vec<String> {
    vn_text::fold_diacritics(text)
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(page: i64, title: &str, blocks: Vec<(Option<i64>, &str)>) -> Source {
        Source {
            page,
            title: title.into(),
            workspace: 1,
            workspace_name: "KG".into(),
            text: String::new(),
            blocks: blocks.into_iter().map(|(id, t)| (id, t.to_string())).collect(),
            score: None,
        }
    }

    fn order(question: &str, sources: &[Source]) -> Vec<i64> {
        passages(question, sources)
            .iter()
            .map(|r| r["page_id"].as_i64().unwrap())
            .collect()
    }

    #[test]
    fn trang_dung_chu_de_len_tren_trang_chi_co_mot_dong_bang_khop() {
        // Tầng truy xuất đưa trang bảng lên trước; trang viết riêng về chủ đề phải đứng trên.
        let sources = vec![
            source(1, "Danh bạ nhân sự", vec![(None, "Nghỉ phép năm: Bình, 12 ngày")]),
            source(
                2,
                "Quy trình nghỉ phép",
                vec![(Some(7), "Nghỉ phép năm được duyệt bởi quản lý trực tiếp.")],
            ),
        ];
        assert_eq!(order("quy trình nghỉ phép năm", &sources), vec![2, 1]);
    }

    #[test]
    fn chi_trung_tu_chung_chung_thi_khong_coi_la_tim_thay() {
        // Không gian không có trang nào về nghỉ phép; một tiêu đề "Quy trình" ở trang khác chỉ phủ
        // hai trên bốn từ có nghĩa và thiếu hẳn chủ đề, nên phải trả "không tìm thấy".
        let sources = vec![source(
            1,
            "Che thông tin định danh (PII) cho tiếng Việt",
            vec![(Some(1), "Quy trình"), (Some(2), "Nhận dạng số căn cước và số điện thoại.")],
        )];
        assert!(passages("Quy trình nghỉ phép thế nào?", &sources).is_empty());
        assert!(passages("quy trinh nghi phep", &sources).is_empty());
        // Trang đúng chủ đề vẫn được tìm thấy, có dấu hay không dấu.
        let leave = vec![source(
            2,
            "Quy trình nghỉ phép",
            vec![(Some(3), "Gửi yêu cầu trước ít nhất 3 ngày làm việc")],
        )];
        assert_eq!(order("Quy trình nghỉ phép thế nào?", &leave), vec![2]);
        assert_eq!(order("quy trinh nghi phep", &leave), vec![2]);
    }

    #[test]
    fn diem_bang_nhau_thi_giu_thu_tu_cua_tang_truy_xuat() {
        let sources = vec![
            source(1, "Ghi chú A", vec![(Some(1), "Chính sách làm việc từ xa")]),
            source(2, "Ghi chú B", vec![(Some(2), "Chính sách làm việc từ xa")]),
        ];
        assert_eq!(order("chính sách làm việc từ xa", &sources), vec![1, 2]);
    }
}
