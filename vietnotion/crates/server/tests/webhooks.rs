#![allow(non_snake_case)]
//! Webhook của không gian (NOT-18.1) với một bên nhận thật chạy cùng máy.

#[path = "support/databases.rs"]
mod harness;
mod support;

use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::http::StatusCode;
use harness::{Harness, OWNER, VIEWER};
use hmac::{Hmac, Mac};
use serde_json::{json, Value};
use sha2::Sha256;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

type Received = Arc<Mutex<Vec<(String, String)>>>;

/// Bên nhận tối giản: ghi lại (tiêu đề, thân) của mỗi yêu cầu rồi trả `status`.
async fn receiver(status: u16) -> (String, Received) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/hook", listener.local_addr().unwrap());
    let got: Received = Arc::default();
    let sink = got.clone();
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else { return };
            let sink = sink.clone();
            tokio::spawn(async move {
                let mut data = Vec::new();
                let mut buffer = [0u8; 4096];
                loop {
                    let n = socket.read(&mut buffer).await.unwrap_or(0);
                    if n == 0 {
                        break;
                    }
                    data.extend_from_slice(&buffer[..n]);
                    let text = String::from_utf8_lossy(&data).to_string();
                    if let Some((head, body)) = text.split_once("\r\n\r\n") {
                        let length = head
                            .lines()
                            .find_map(|l| l.to_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0)))
                            .unwrap_or(0);
                        if body.len() >= length {
                            sink.lock().unwrap().push((head.to_string(), body.to_string()));
                            break;
                        }
                    }
                }
                let reply = format!("HTTP/1.1 {status} X\r\ncontent-length: 0\r\nconnection: close\r\n\r\n");
                let _ = socket.write_all(reply.as_bytes()).await;
            });
        }
    });
    (url, got)
}

async fn wait_for(got: &Received, count: usize) -> bool {
    for _ in 0..40 {
        if got.lock().unwrap().len() >= count {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    false
}

fn header<'a>(head: &'a str, name: &str) -> Option<&'a str> {
    head.lines().find_map(|l| l.to_lowercase().starts_with(&format!("{name}:")).then(|| l.split_once(':').unwrap().1.trim()))
}

fn allow_local() {
    // Chỉ trong tiến trình kiểm này: cho phép đích là máy cục bộ. Bản chạy thật không đặt biến này.
    std::env::set_var("VIETNOTION_WEBHOOK_ALLOW_PRIVATE", "true");
}

async fn register(api: &Harness, url: &str, events: Value) -> (i64, String) {
    let (code, body) = api.post("/api/workspaces/1/webhooks", OWNER, json!({"url": url, "events": events})).await;
    assert_eq!(code, StatusCode::OK, "{body}");
    (body["id"].as_i64().unwrap(), body["secret"].as_str().unwrap().to_string())
}

#[tokio::test]
async fn webhooks__chi_quan_tri_quan_ly_bi_mat_chi_hien_mot_lan_va_kiem_tra_dau_vao() {
    support::with_database(|pool| async move {
        allow_local();
        let api = Harness::new(pool).await;
        assert_eq!(api.post("/api/workspaces/1/webhooks", VIEWER, json!({"url": "http://127.0.0.1:9/x"})).await.0, StatusCode::FORBIDDEN);
        assert_eq!(api.get("/api/workspaces/1/webhooks", VIEWER).await.0, StatusCode::FORBIDDEN);
        let (code, _) = api.post("/api/workspaces/1/webhooks", OWNER, json!({"url": "ftp://x.y/z"})).await;
        assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY);
        let (code, _) = api.post("/api/workspaces/1/webhooks", OWNER, json!({"url": "http://127.0.0.1:9/x", "events": ["khong-co"]})).await;
        assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY);

        let (id, secret) = register(&api, "http://127.0.0.1:9/x", json!(["share"])).await;
        assert!(secret.starts_with("whsec_"));
        let (_, list) = api.get("/api/workspaces/1/webhooks", OWNER).await;
        assert!(!list.to_string().contains(&secret), "bí mật không được hiện lại");
        assert_eq!(list["webhooks"][0]["events"], json!(["share"]));
        assert_eq!(api.delete(&format!("/api/workspaces/1/webhooks/{id}"), VIEWER).await.0, StatusCode::FORBIDDEN);
        assert_eq!(api.delete(&format!("/api/workspaces/1/webhooks/{id}"), OWNER).await.0, StatusCode::OK);
        assert!(api.get("/api/workspaces/1/webhooks", OWNER).await.1["webhooks"].as_array().unwrap().is_empty());
    })
    .await;
}

#[tokio::test]
async fn webhooks__gui_dung_su_kien_co_chu_ky_va_khong_mang_noi_dung_trang() {
    support::with_database(|pool| async move {
        allow_local();
        let api = Harness::new(pool).await;
        sqlx::query("INSERT INTO page_blocks (page_id, content) VALUES (1, 'NỘI DUNG BÍ MẬT CỦA TRANG')").execute(&api.pool).await.unwrap();
        let (url, got) = receiver(200).await;
        let (_, secret) = register(&api, &url, json!(["rename"])).await;
        let (other_url, other_got) = receiver(200).await;
        register(&api, &other_url, json!(["share"])).await;

        assert!(api.patch("/api/pages/1/title", OWNER, json!({"title": "Kế hoạch Q1"})).await.0.is_success());
        assert!(wait_for(&got, 1).await, "bên nhận phải nhận được gói tin");
        let (head, body) = got.lock().unwrap()[0].clone();
        assert_eq!(header(&head, "x-vietnotion-event"), Some("rename"));
        let payload: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(payload["event"], "rename");
        assert_eq!(payload["page"]["id"], 1);
        assert_eq!(payload["page"]["title"], "Kế hoạch Q1");
        assert_eq!(payload["actor"]["id"], OWNER);
        // Siêu dữ liệu thôi: không có nội dung trang.
        assert!(!body.contains("BÍ MẬT"), "{body}");

        // Chữ ký đúng: HMAC-SHA256(secret, "<t>.<thân>").
        let signature = header(&head, "x-vietnotion-signature").unwrap();
        let (t, v1) = signature.split_once(",v1=").unwrap();
        let t = t.strip_prefix("t=").unwrap();
        let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).unwrap();
        mac.update(format!("{t}.{body}").as_bytes());
        let expected: String = mac.finalize().into_bytes().iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(v1, expected);

        // Webhook chỉ đăng ký `share` không nhận sự kiện `rename`…
        tokio::time::sleep(Duration::from_millis(500)).await;
        assert!(other_got.lock().unwrap().is_empty());
        // …nhưng nhận khi có sự kiện `share` (kiểm đường nhận có chạy, nên "không nhận" ở trên có nghĩa).
        sqlx::query("INSERT INTO users(subject) VALUES ('nguoi-moi')").execute(&api.pool).await.unwrap();
        sqlx::query("INSERT INTO workspace_members VALUES (1, 3, 'member')").execute(&api.pool).await.unwrap();
        assert!(api.send_put("/api/pages/1/permissions/3", OWNER, json!("viewer")).await.0.is_success());
        assert!(wait_for(&other_got, 1).await, "webhook đăng ký share phải nhận sự kiện share");
        assert_eq!(header(&other_got.lock().unwrap()[0].0, "x-vietnotion-event"), Some("share"));
    })
    .await;
}

#[tokio::test]
async fn webhooks__gui_thu_bao_ket_qua_va_loi_cua_ben_nhan() {
    support::with_database(|pool| async move {
        allow_local();
        let api = Harness::new(pool).await;
        let (ok_url, got) = receiver(200).await;
        let (bad_url, _) = receiver(500).await;
        let (good, _) = register(&api, &ok_url, json!([])).await;
        let (bad, _) = register(&api, &bad_url, json!([])).await;

        let (code, reply) = api.post(&format!("/api/workspaces/1/webhooks/{good}/test"), OWNER, json!({})).await;
        assert_eq!(code, StatusCode::OK);
        assert_eq!(reply["ok"], true, "{reply}");
        assert!(wait_for(&got, 1).await);
        assert_eq!(header(&got.lock().unwrap()[0].0, "x-vietnotion-event"), Some("ping"));

        let (_, reply) = api.post(&format!("/api/workspaces/1/webhooks/{bad}/test"), OWNER, json!({})).await;
        assert_eq!(reply["ok"], false);
        assert_eq!(reply["status"], 500);
        let (_, list) = api.get("/api/workspaces/1/webhooks", OWNER).await;
        let row = list["webhooks"].as_array().unwrap().iter().find(|w| w["id"] == bad).unwrap();
        assert_eq!(row["last_status"], 500);
        assert!(row["last_error"].as_str().unwrap().contains("500"));
        assert_eq!(api.post(&format!("/api/workspaces/1/webhooks/{good}/test"), VIEWER, json!({})).await.0, StatusCode::FORBIDDEN);
    })
    .await;
}
