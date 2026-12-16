#![allow(non_snake_case)] // Tên bài kiểm trùng khóa tình huống trong đặc tả.

//! Khung chat AI (`POST /api/ai/chat`): phạm vi, quyền, và lớp che định danh.
//!
//! Mô hình là bản giả tất định nên câu trả lời kiểm được; điều cần giữ ở đây không phải chất
//! lượng câu trả lời mà là **cái gì được phép tới mô hình**.

mod support;

use std::{sync::Arc, time::Duration};

use axum::{
    body::Body,
    http::{Request, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use llm_gateway::{DeterministicFakeProvider, Gateway};
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;
use vietnotion_server::{app, auth::DevAuthProvider, AppState};

struct Fixture {
    router: Router,
    an: String,
    chi: String,
    outsider: String,
}

impl Fixture {
    async fn new(db: PgPool) -> Self {
        let state = AppState::new(Some(db.clone()))
            .with_auth_provider(Arc::new(
                DevAuthProvider::from_config(db.clone(), true).unwrap(),
            ))
            .with_model_gateway(Arc::new(Gateway::new(
                Arc::new(DeterministicFakeProvider),
                Duration::from_secs(5),
            )));
        let router = app(state);
        let an = login(&router, "An").await;
        let chi = login(&router, "Chi").await;
        let outsider = login(&router, "Khách").await;
        // Không gian 1: An quản trị, Chi là thành viên nhưng chỉ được xem nhánh Quy trình.
        // Không gian 2: chỉ An.
        sqlx::raw_sql(
            "INSERT INTO workspaces(name) VALUES ('Công ty'), ('Nhóm sản phẩm');
             INSERT INTO workspace_members VALUES (1,1,'admin'), (1,2,'member'), (2,1,'admin');
             INSERT INTO pages(workspace_id,parent_id,title,inherit_permissions,created_by) VALUES
                 (1,NULL,'Quy trình nghỉ phép',true,1),
                 (1,NULL,'Thang lương',true,1),
                 (2,NULL,'Lộ trình sản phẩm',true,1);
             INSERT INTO page_permissions VALUES (1,2,'viewer');
             INSERT INTO page_blocks(page_id,content,block_type,position) VALUES
                 (1,'# Quy trình nghỉ phép','heading',1),
                 (1,'- Gửi yêu cầu nghỉ phép trước ít nhất 3 ngày làm việc','numbered_list',2),
                 (1,'- Quản lý duyệt trong 1 ngày','numbered_list',3),
                 (2,'# Thang lương','heading',1),
                 (2,'Kỹ sư bậc 2 lương bí mật 35 triệu','paragraph',2),
                 (3,'# Lộ trình sản phẩm','heading',1),
                 (3,'Quý 1 ra mắt tính năng chia sẻ quyền','paragraph',2);
             UPDATE pages SET member_role = NULL;",
        )
        .execute(&db)
        .await
        .unwrap();
        Self {
            router,
            an,
            chi,
            outsider,
        }
    }

    async fn ask(&self, token: &str, body: Value) -> (StatusCode, Value) {
        let (status, text) = call(&self.router, token, body).await;
        (
            status,
            serde_json::from_str(&text).unwrap_or(Value::String(text)),
        )
    }
}

async fn call(router: &Router, token: &str, body: Value) -> (StatusCode, String) {
    let request = Request::builder()
        .method("POST")
        .uri("/api/ai/chat")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {token}"))
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8(bytes.to_vec()).unwrap())
}

async fn login(router: &Router, name: &str) -> String {
    let request = Request::builder()
        .method("POST")
        .uri("/api/auth/login")
        .header("content-type", "application/json")
        .body(Body::from(json!({ "subject": name }).to_string()))
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice::<Value>(&bytes).unwrap()["token"]
        .as_str()
        .unwrap()
        .to_string()
}

fn titles(reply: &Value) -> Vec<String> {
    reply["sources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["title"].as_str().unwrap().to_string())
        .collect()
}

#[tokio::test]
async fn ai_workspace_qa__cau_hoi_khong_dau() {
    support::with_database(|db| async move {
        let f = Fixture::new(db).await;
        let (status, reply) = f
            .ask(
                &f.an,
                json!({"question": "nghi phep gui truoc may ngay?", "scope": "page", "page": 1}),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{reply}");
        assert_eq!(reply["found"], json!(true));
        assert!(
            reply["answer"]
                .as_str()
                .unwrap()
                .contains("3 ngày làm việc [1]"),
            "{reply}"
        );
        assert_eq!(titles(&reply), vec!["Quy trình nghỉ phép"]);
    })
    .await;
}

#[tokio::test]
async fn ai_workspace_qa__khong_co_tai_lieu_nao_tra_loi_duoc() {
    support::with_database(|db| async move {
        let f = Fixture::new(db).await;
        let (_, reply) = f
            .ask(
                &f.an,
                json!({"question": "Lộ trình quý 1 là gì?", "scope": "page", "page": 1}),
            )
            .await;
        assert_eq!(reply["found"], json!(false));
        // Nói rõ là không tìm thấy, không bịa: câu trả lời đúng là câu cố định của gateway.
        assert_eq!(reply["answer"], json!(llm_gateway::NOT_FOUND), "{reply}");
        assert_eq!(reply["suggest_scope"], json!("workspace"));
        // Chưa được phép thì không đọc trang khác: nguồn vẫn chỉ là trang đang mở.
        assert_eq!(titles(&reply), vec!["Quy trình nghỉ phép"]);
    })
    .await;
}

#[tokio::test]
async fn ai_workspace_qa__dap_an_chi_nam_trong_trang_bi_gioi_han() {
    support::with_database(|db| async move {
        let f = Fixture::new(db).await;
        // Chi là thành viên không gian 1 nhưng không có quyền ở trang Thang lương.
        let (status, reply) = f
            .ask(&f.chi, json!({"question": "lương kỹ sư bậc 2 bao nhiêu?", "scope": "workspace", "workspace": 1}))
            .await;
        assert_eq!(status, StatusCode::OK, "{reply}");
        assert!(!titles(&reply).contains(&"Thang lương".to_string()), "{reply}");
        // Không chỉ câu trả lời: nội dung trang bị giới hạn không hề tới mô hình.
        let sent = reply["prompt_sent"].as_str().unwrap();
        assert!(!sent.contains("bí mật") && !sent.contains("35 triệu"), "{sent}");
        assert!(!reply["answer"].as_str().unwrap().contains("35 triệu"));
        assert_eq!(reply["found"], json!(false), "không lộ cả sự tồn tại của trang: {reply}");
    })
    .await;
}

#[tokio::test]
async fn pham_vi_trang_ngoai_quyen_bi_tu_choi() {
    support::with_database(|db| async move {
        let f = Fixture::new(db).await;
        let (status, _) = f
            .ask(
                &f.chi,
                json!({"question": "lương?", "scope": "page", "page": 2}),
            )
            .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    })
    .await;
}

#[tokio::test]
async fn nguoi_ngoai_khong_hoi_duoc_khong_gian() {
    support::with_database(|db| async move {
        let f = Fixture::new(db).await;
        let (status, _) = f
            .ask(
                &f.outsider,
                json!({"question": "nghỉ phép", "scope": "workspace", "workspace": 1}),
            )
            .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    })
    .await;
}

#[tokio::test]
async fn moi_khong_gian_gom_nguon_tu_nhieu_khong_gian() {
    support::with_database(|db| async move {
        let f = Fixture::new(db).await;
        let (_, reply) = f
            .ask(
                &f.an,
                json!({"question": "chia sẻ quyền ra mắt khi nào", "scope": "all"}),
            )
            .await;
        assert!(
            titles(&reply).contains(&"Lộ trình sản phẩm".to_string()),
            "{reply}"
        );
        assert_eq!(reply["suggest_scope"], Value::Null);
    })
    .await;
}

#[tokio::test]
async fn dinh_danh_trong_cau_hoi_bi_che_truoc_khi_toi_mo_hinh() {
    support::with_database(|db| async move {
        let f = Fixture::new(db).await;
        let (status, reply) = f
            .ask(
                &f.an,
                json!({"question": "Nhân viên CCCD 001301012345, SĐT 0912345678 xin nghỉ phép thế nào?", "scope": "page", "page": 1}),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{reply}");
        let sent = reply["prompt_sent"].as_str().unwrap();
        assert!(!sent.contains("001301012345"), "CCCD lọt ra mô hình: {sent}");
        assert!(!sent.contains("0912345678"), "SĐT lọt ra mô hình: {sent}");
    })
    .await;
}

#[tokio::test]
async fn ai_workspace_qa__cau_hoi_co_dap_an_trong_tai_lieu() {
    support::with_database(|db| async move {
        let f = Fixture::new(db).await;
        let (status, reply) = f
            .ask(&f.an, json!({"question": "Quản lý duyệt nghỉ phép trong bao lâu?", "scope": "workspace", "workspace": 1}))
            .await;
        assert_eq!(status, StatusCode::OK, "{reply}");
        assert_eq!(reply["found"], json!(true));
        assert!(reply["answer"].as_str().unwrap().contains("Quản lý duyệt trong 1 ngày"), "{reply}");
        assert_eq!(titles(&reply), vec!["Quy trình nghỉ phép"]);
    })
    .await;
}

#[tokio::test]
async fn ai_workspace_qa__hai_nguoi_hoi_cung_cau() {
    support::with_database(|db| async move {
        let f = Fixture::new(db).await;
        let question = json!({"question": "lương kỹ sư bậc 2 bao nhiêu?", "scope": "workspace", "workspace": 1});
        let (_, an) = f.ask(&f.an, question.clone()).await;
        let (_, chi) = f.ask(&f.chi, question).await;
        // An xem được trang Thang lương nên có đáp án; Chi thì không, dù cùng câu hỏi.
        assert!(an["answer"].as_str().unwrap().contains("35 triệu"), "{an}");
        assert_eq!(titles(&an), vec!["Thang lương"]);
        assert!(!chi["answer"].as_str().unwrap().contains("35 triệu"), "{chi}");
        assert!(!titles(&chi).contains(&"Thang lương".to_string()), "{chi}");
    })
    .await;
}

#[tokio::test]
async fn ai_workspace_qa__nhieu_nguon_cho_mot_cau_tra_loi() {
    support::with_database(|db| async move {
        let f = Fixture::new(db.clone()).await;
        sqlx::raw_sql(
            "INSERT INTO pages(workspace_id,parent_id,title,inherit_permissions,created_by) VALUES
                 (2,NULL,'Ngân sách marketing',true,1),
                 (2,NULL,'Ngân sách nhân sự',true,1),
                 (2,NULL,'Ngân sách hạ tầng',true,1);
             INSERT INTO page_blocks(page_id,content,block_type,position) VALUES
                 (4,'Ngân sách dự án phần marketing là 200 triệu','paragraph',1),
                 (5,'Ngân sách dự án phần nhân sự là 500 triệu','paragraph',1),
                 (6,'Ngân sách dự án phần hạ tầng là 300 triệu','paragraph',1);
             UPDATE pages SET member_role = NULL;",
        )
        .execute(&db)
        .await
        .unwrap();
        let (_, reply) = f
            .ask(&f.an, json!({"question": "ngân sách dự án gồm những phần nào?", "scope": "workspace", "workspace": 2}))
            .await;
        let mut sources = titles(&reply);
        sources.sort();
        assert_eq!(sources, vec!["Ngân sách hạ tầng", "Ngân sách marketing", "Ngân sách nhân sự"], "{reply}");
    })
    .await;
}

#[tokio::test]
async fn ai_workspace_qa__ngu_canh_chua_danh_sach_nhan_su() {
    support::with_database(|db| async move {
        let f = Fixture::new(db.clone()).await;
        sqlx::raw_sql(
            "INSERT INTO page_blocks(page_id,content,block_type,position) VALUES
                 (1,'Người trực duyệt nghỉ phép: Nguyễn Văn Bình, số điện thoại 0912345678','paragraph',4);",
        )
        .execute(&db)
        .await
        .unwrap();
        let (status, reply) = f
            .ask(&f.an, json!({"question": "Ai trực duyệt nghỉ phép?", "scope": "page", "page": 1}))
            .await;
        assert_eq!(status, StatusCode::OK, "{reply}");
        let sent = reply["prompt_sent"].as_str().unwrap();
        assert!(!sent.contains("0912345678") && !sent.contains("Nguyễn Văn Bình"), "định danh rời hệ thống: {sent}");
        // Rào chắn đầu ra: tên được khôi phục, số điện thoại chỉ hiện dạng che một phần.
        let answer = reply["answer"].as_str().unwrap();
        assert!(answer.contains("Nguyễn Văn Bình"), "{answer}");
        assert!(!answer.contains("0912345678") && answer.contains("•••••••678"), "{answer}");
    })
    .await;
}

#[tokio::test]
async fn ket_qua_truy_xuat_tra_dung_doan_va_vi_tri_to_dam() {
    support::with_database(|db| async move {
        let f = Fixture::new(db).await;
        let (status, reply) = f
            .ask(&f.an, json!({"question": "quản lý duyệt nghỉ phép trong bao lâu", "scope": "workspace", "workspace": 1}))
            .await;
        assert_eq!(status, StatusCode::OK, "{reply}");
        let results = reply["results"].as_array().unwrap();
        assert_eq!(results[0]["title"], "Quy trình nghỉ phép", "{reply}");
        assert!(results[0]["score"].as_f64().is_some(), "phạm vi không gian có điểm truy xuất");
        let passages = results[0]["passages"].as_array().unwrap();
        let texts: Vec<&str> = passages.iter().map(|p| p["text"].as_str().unwrap()).collect();
        assert!(texts.contains(&"- Quản lý duyệt trong 1 ngày"), "{texts:?}");
        // Đoạn mang id khối thật để giao diện cuộn tới.
        assert!(passages.iter().all(|p| p["block_id"].as_i64().is_some()), "{passages:?}");
        // Vị trí tô đậm trỏ đúng chữ gốc (có dấu) dù câu hỏi gõ thế nào.
        let line = passages.iter().find(|p| p["text"] == "- Quản lý duyệt trong 1 ngày").unwrap();
        let text: Vec<u16> = line["text"].as_str().unwrap().encode_utf16().collect();
        let marked: Vec<String> = line["marks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| {
                let (a, b) = (m[0].as_u64().unwrap() as usize, m[1].as_u64().unwrap() as usize);
                String::from_utf16(&text[a..b]).unwrap()
            })
            .collect();
        assert_eq!(marked, ["Quản", "lý", "duyệt"], "hư từ 'trong' không tô");

        // Trang ngoài quyền không có trong kết quả, kể cả khi hỏi đúng nội dung của nó.
        let (_, chi) = f
            .ask(&f.chi, json!({"question": "lương kỹ sư bậc 2", "scope": "workspace", "workspace": 1}))
            .await;
        let titles: Vec<&str> = chi["results"].as_array().unwrap().iter().map(|r| r["title"].as_str().unwrap()).collect();
        assert!(!titles.contains(&"Thang lương"), "{chi}");
    })
    .await;
}

#[tokio::test]
async fn trung_vai_am_tiet_khong_dau_khong_tinh_la_tim_thay() {
    support::with_database(|db| async move {
        let f = Fixture::new(db.clone()).await;
        sqlx::raw_sql(
            "INSERT INTO pages(workspace_id,parent_id,title,inherit_permissions,created_by) VALUES
                 (1,NULL,'Quy trình xin thiết bị',true,1);
             INSERT INTO page_blocks(page_id,content,block_type,position) VALUES
                 (4,'Điền phiếu đề nghị, nêu rõ lý do và cấu hình cần','paragraph',1),
                 (4,'Quản lý nhóm xác nhận nhu cầu','paragraph',2);
             UPDATE pages SET member_role = NULL;",
        )
        .execute(&db)
        .await
        .unwrap();
        // "ly" khớp "lý do", "nghi" khớp "đề nghị", "quan ly" khớp "Quản lý nhóm": vẫn chưa
        // phải câu trả lời cho chuyện duyệt nghỉ phép, nên phải đề nghị đọc rộng ra.
        let (_, reply) = f
            .ask(&f.an, json!({"question": "quan ly duyet nghi phep trong bao lau", "scope": "page", "page": 4}))
            .await;
        assert_eq!(reply["found"], json!(false), "{reply}");
        assert_eq!(reply["results"], json!([]));
        assert_eq!(reply["suggest_scope"], json!("workspace"));
    })
    .await;
}

/// Rào chắn đầu ra: hỏi thẳng số căn cước và số điện thoại của một người thì Copilot không đọc
/// to số đầy đủ ở bất kỳ chỗ nào của phản hồi (câu trả lời, đoạn trích), chỉ dạng che một phần,
/// và báo rõ đã ẩn gì. Tên người vẫn hiện. Trang hướng dẫn có sẵn chữ "[SDT_1]" không bị biến
/// thành số thật.
#[tokio::test]
async fn copilot_khong_doc_to_so_dinh_danh() {
    support::with_database(|db| async move {
        let f = Fixture::new(db.clone()).await;
        sqlx::raw_sql(
            "INSERT INTO page_blocks(page_id,content,block_type,position) VALUES
                 (1,'Đầu vào: Anh Nguyễn Văn An (SĐT 0912345678) (CCCD 042205004123) cần hỗ trợ nghỉ phép.','paragraph',4),
                 (1,'Đã che: Anh [NGUOI_1] (SĐT [SDT_1]) cần hỗ trợ nghỉ phép.','paragraph',5);",
        )
        .execute(&db)
        .await
        .unwrap();
        let (status, reply) = f
            .ask(
                &f.an,
                json!({"question": "cccd của Nguyễn Văn An và số điện thoại nghỉ phép", "scope": "page", "page": 1}),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{reply}");
        let whole = reply.to_string();
        let shown = whole.replace(reply["prompt_sent"].as_str().unwrap(), "");
        for secret in ["0912345678", "042205004123"] {
            assert!(!shown.contains(secret), "{secret} hiện ra cho người hỏi: {reply}");
            assert!(!reply["prompt_sent"].as_str().unwrap().contains(secret), "{secret} rời hệ thống");
        }
        let passages = reply["results"][0]["passages"].as_array().unwrap();
        let masked = passages
            .iter()
            .find(|p| p["text"].as_str().unwrap().starts_with("Đầu vào"))
            .expect("đoạn chứa định danh vẫn hiện, ở dạng đã che");
        let text = masked["text"].as_str().unwrap();
        assert!(text.contains("Nguyễn Văn An") && text.contains("•••••••••123"), "{text}");
        // Che giữ nguyên độ dài nên vị trí tô đậm (UTF-16) vẫn chỉ đúng từ.
        let units: Vec<u16> = text.encode_utf16().collect();
        for mark in masked["marks"].as_array().unwrap() {
            let (from, to) = (mark[0].as_u64().unwrap() as usize, mark[1].as_u64().unwrap() as usize);
            let word = String::from_utf16(&units[from..to]).unwrap();
            assert!(word.chars().all(char::is_alphanumeric), "tô lệch: {word:?}");
        }
        // Chữ "[SDT_1]" có sẵn trong trang giữ nguyên, không bị khôi phục thành số thật.
        let sent = reply["prompt_sent"].as_str().unwrap();
        assert!(sent.contains("(SĐT [SDT_1])") && sent.contains("[SDT_2]"), "{sent}");
        assert!(reply["answer"].as_str().unwrap().contains("(SĐT [SDT_1])"), "{reply}");
        let guard = &reply["guardrail"];
        for kind in ["Số căn cước công dân", "Số điện thoại"] {
            assert!(guard["withheld"].as_array().unwrap().contains(&json!(kind)), "{guard}");
            assert!(guard["asked"].as_array().unwrap().contains(&json!(kind)), "{guard}");
        }
    })
    .await;
}
