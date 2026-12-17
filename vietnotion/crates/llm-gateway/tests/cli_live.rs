//! Thử thật với công cụ AI dòng lệnh đã đăng nhập trên máy. Mặc định bỏ qua (cần tài khoản và mạng):
//!
//! ```sh
//! VIETNOTION_TEST_CLI=claude cargo test -p llm-gateway --test cli_live -- --ignored --nocapture
//! ```
//!
//! Chỉ gửi một câu thử tự tạo, có tên và số điện thoại giả để thấy lớp che chạy trước khi gửi.

use std::sync::Arc;
use std::time::Duration;

use llm_gateway::{CliModelProvider, CliTool, Gateway, Task};
use pii_shield::ShieldSession;

#[tokio::test]
#[ignore = "cần công cụ AI dòng lệnh đã đăng nhập: đặt VIETNOTION_TEST_CLI=claude|codex|gemini"]
async fn cong_cu_that_tra_loi_qua_gateway() {
    let tool = std::env::var("VIETNOTION_TEST_CLI").expect("đặt VIETNOTION_TEST_CLI");
    let tool = CliTool::parse(&tool).expect("claude, codex hoặc gemini");
    let model = std::env::var("VIETNOTION_TEST_CLI_MODEL").ok();
    let provider = Arc::new(CliModelProvider::new(tool, model.as_deref()).expect("tìm thấy công cụ"));
    println!("{}: đăng nhập = {:?}", provider.model(), provider.status().await);

    let gateway = Gateway::new(provider, Duration::from_secs(180));
    let mut session = ShieldSession::new();
    let raw = "Biên bản: anh Nguyễn Văn An (SĐT 0912345678) chốt lịch họp quý 1 vào thứ Hai lúc 9 giờ, phòng họp tầng 3. Cần chuẩn bị báo cáo doanh thu.";
    let completion = gateway.send(&mut session, Task::Summarize, raw).await.expect("có câu trả lời");
    session.end();

    println!("--- đã gửi ---\n{}\n--- trả lời ---\n{}", completion.prompt_sent, completion.text);
    assert!(!completion.prompt_sent.contains("0912345678"), "số điện thoại phải được che trước khi gửi");
    assert!(!completion.prompt_sent.contains("Nguyễn Văn An"), "tên phải được che trước khi gửi");
    assert!(!completion.text.trim().is_empty());
}
