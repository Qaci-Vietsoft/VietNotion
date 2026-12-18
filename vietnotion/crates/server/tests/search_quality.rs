//! Đo chất lượng tìm kiếm trên bộ câu hỏi chuẩn (`tools/search-eval/cau_hoi.tsv`).
//!
//! Dữ liệu: trang mẫu demo (`tools/demo/seed.sql`) cộng 45 mẫu trang (`tools/demo/templates.sql`),
//! mẫu được chuyển thành trang thường để vào chỉ mục. Mỗi câu hỏi đi qua đúng API tìm kiếm mà
//! giao diện gọi (`GET /api/workspaces/:id/search`), với tài khoản quản trị An.
//!
//! In ra Recall@5 và MRR (theo thứ hạng trong 10 kết quả đầu) cho từng loại câu hỏi:
//!
//! ```sh
//! cargo test -p vietnotion-server --test search_quality -- --nocapture
//! ```
//!
//! Bài kiểm chặn hai điều: mọi trang đáp án phải có thật trong dữ liệu (bộ câu hỏi không lệch
//! khỏi dữ liệu mẫu), và điểm không được tụt dưới mức sàn đã đo (tìm kiếm không xấu đi).

mod support;

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use axum::{
    body::Body,
    http::{Request, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;
use vietnotion_server::{app, auth::DevAuthProvider, AppState};

const QUESTIONS: &str = include_str!("../../../../tools/search-eval/cau_hoi.tsv");
const SEED: &str = include_str!("../../../../tools/demo/seed.sql");
const TEMPLATES: &str = include_str!("../../../../tools/demo/templates.sql");

/// Số kết quả lấy về cho mỗi câu hỏi; MRR tính trên chừng này, Recall tính trên `TOP_K` đầu.
const FETCH: usize = 10;
const TOP_K: usize = 5;

/// Mức sàn: điểm đo được lúc lập bộ câu hỏi (18/12/2026, tìm theo từ khóa: Recall@5 0,932,
/// MRR 0,868), trừ một khoảng nhỏ. Tìm kiếm tốt lên thì nâng sàn theo.
const FLOOR_RECALL_AT_5: f64 = 0.90;
const FLOOR_MRR: f64 = 0.84;

struct Question {
    text: String,
    answers: Vec<String>,
    kind: String,
}

fn questions() -> Vec<Question> {
    QUESTIONS
        .lines()
        .skip(1)
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let cols: Vec<&str> = line.split('\t').collect();
            assert_eq!(
                cols.len(),
                3,
                "mỗi dòng cần đúng 3 cột (câu hỏi, trang đúng, loại): {line}"
            );
            Question {
                text: cols[0].trim().to_string(),
                answers: cols[1].split('|').map(|t| t.trim().to_string()).collect(),
                kind: cols[2].trim().to_string(),
            }
        })
        .collect()
}

#[derive(Default)]
struct Score {
    count: usize,
    recall: f64,
    reciprocal_rank: f64,
}

impl Score {
    fn add(&mut self, recall: f64, reciprocal_rank: f64) {
        self.count += 1;
        self.recall += recall;
        self.reciprocal_rank += reciprocal_rank;
    }

    fn recall(&self) -> f64 {
        self.recall / self.count.max(1) as f64
    }

    fn mrr(&self) -> f64 {
        self.reciprocal_rank / self.count.max(1) as f64
    }
}

async fn login(router: &Router, name: &str) -> String {
    let request = Request::builder()
        .method("POST")
        .uri("/api/auth/login")
        .header("content-type", "application/json")
        .body(Body::from(json!({ "subject": name }).to_string()))
        .unwrap();
    let bytes = router
        .clone()
        .oneshot(request)
        .await
        .unwrap()
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes();
    serde_json::from_slice::<Value>(&bytes).unwrap()["token"]
        .as_str()
        .unwrap()
        .to_string()
}

async fn search(router: &Router, token: &str, workspace: i64, query: &str) -> Vec<i64> {
    let uri = format!(
        "/api/workspaces/{workspace}/search?q={}&limit={FETCH}",
        urlencode(query)
    );
    let request = Request::builder()
        .uri(uri)
        .header("authorization", format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK, "tìm “{query}”");
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    body["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|hit| hit["page_id"].as_i64().unwrap())
        .collect()
}

fn urlencode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[tokio::test]
async fn bo_cau_hoi_chuan_do_recall_va_mrr() {
    support::with_database(|db| async move {
        sqlx::raw_sql(SEED)
            .execute(&db)
            .await
            .expect("nạp seed.sql");
        sqlx::raw_sql(TEMPLATES)
            .execute(&db)
            .await
            .expect("nạp templates.sql");
        // Mẫu không vào chỉ mục; ở đây chúng đóng vai trang thường để kho đủ lớn mà đo.
        sqlx::query("UPDATE pages SET is_template = false")
            .execute(&db)
            .await
            .unwrap();

        let workspace: i64 = sqlx::query_scalar("SELECT id FROM workspaces ORDER BY id LIMIT 1")
            .fetch_one(&db)
            .await
            .unwrap();
        let pages: Vec<(i64, String)> = sqlx::query_as(
            "SELECT id, title FROM pages WHERE workspace_id = $1 AND deleted_at IS NULL",
        )
        .bind(workspace)
        .fetch_all(&db)
        .await
        .unwrap();
        let by_title: HashMap<String, i64> = pages
            .iter()
            .map(|(id, title)| (title.clone(), *id))
            .collect();

        let state = AppState::new(Some(db.clone())).with_auth_provider(Arc::new(
            DevAuthProvider::from_config(db.clone(), true).unwrap(),
        ));
        let router = app(state);
        let token = login(&router, "An").await;

        let questions = questions();
        let mut by_kind: BTreeMap<String, Score> = BTreeMap::new();
        let mut total = Score::default();
        let mut misses = Vec::new();

        for question in &questions {
            let answers: Vec<i64> = question
                .answers
                .iter()
                .map(|title| {
                    *by_title.get(title).unwrap_or_else(|| {
                        panic!(
                            "trang đáp án “{title}” (câu “{}”) không có trong dữ liệu mẫu",
                            question.text
                        )
                    })
                })
                .collect();
            let hits = search(&router, &token, workspace, &question.text).await;

            let found = answers
                .iter()
                .filter(|id| hits.iter().take(TOP_K).any(|hit| hit == *id))
                .count();
            let recall = found as f64 / answers.len() as f64;
            let first = hits.iter().position(|hit| answers.contains(hit));
            let reciprocal_rank = first.map_or(0.0, |rank| 1.0 / (rank + 1) as f64);

            by_kind
                .entry(question.kind.clone())
                .or_default()
                .add(recall, reciprocal_rank);
            total.add(recall, reciprocal_rank);
            if first.is_none_or(|rank| rank >= TOP_K) {
                let got: Vec<&str> = hits
                    .iter()
                    .take(3)
                    .filter_map(|id| {
                        pages
                            .iter()
                            .find(|(pid, _)| pid == id)
                            .map(|(_, t)| t.as_str())
                    })
                    .collect();
                misses.push(format!(
                    "  [{}] “{}” → cần “{}”, {} ; 3 kết quả đầu: {:?}",
                    question.kind,
                    question.text,
                    question.answers.join(" | "),
                    first.map_or("không có trong 10 kết quả".to_string(), |rank| format!(
                        "ở hạng {}",
                        rank + 1
                    )),
                    got
                ));
            }
        }

        println!(
            "\nĐo tìm kiếm trên {} trang, {} câu hỏi",
            pages.len(),
            questions.len()
        );
        println!(
            "{:<16} {:>6} {:>10} {:>7}",
            "Loại", "Số câu", "Recall@5", "MRR"
        );
        for (kind, score) in &by_kind {
            println!(
                "{:<16} {:>6} {:>10.3} {:>7.3}",
                kind,
                score.count,
                score.recall(),
                score.mrr()
            );
        }
        println!(
            "{:<16} {:>6} {:>10.3} {:>7.3}",
            "TỔNG",
            total.count,
            total.recall(),
            total.mrr()
        );
        if !misses.is_empty() {
            println!("\nCâu chưa có đáp án trong {TOP_K} kết quả đầu:");
            for miss in &misses {
                println!("{miss}");
            }
        }

        assert!(
            total.recall() >= FLOOR_RECALL_AT_5,
            "Recall@5 tụt: {:.3} < sàn {FLOOR_RECALL_AT_5}",
            total.recall()
        );
        assert!(
            total.mrr() >= FLOOR_MRR,
            "MRR tụt: {:.3} < sàn {FLOOR_MRR}",
            total.mrr()
        );
    })
    .await;
}
