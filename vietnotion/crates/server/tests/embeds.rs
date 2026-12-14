#![allow(non_snake_case)] // Tên bài kiểm trùng khóa tình huống trong đặc tả.

mod support;

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};

use axum::{async_trait, http::StatusCode};
use serde_json::json;
use support::pages::Fixture;
use vietnotion_server::pages::{FetchError, FetchedPage, Resolver, UrlFetcher};

/// Một "mạng" giả: bảng tên miền tự khai và sẵn câu trả lời cho từng địa chỉ. Mọi lần máy chủ
/// thật sự gửi yêu cầu đều được ghi lại, nên bài kiểm chứng minh được là **không** có yêu cầu
/// nào đi tới mạng nội bộ.
#[derive(Default)]
struct FakeNet {
    dns: HashMap<String, Vec<IpAddr>>,
    replies: HashMap<String, Reply>,
    sent: Arc<Mutex<Vec<String>>>,
}

#[derive(Clone)]
enum Reply {
    Page(String),
    Redirect(String),
    Timeout,
}

impl FakeNet {
    fn dns(mut self, host: &str, ip: &str) -> Self {
        self.dns.insert(host.to_string(), vec![ip.parse().unwrap()]);
        self
    }

    fn reply(mut self, url: &str, reply: Reply) -> Self {
        self.replies.insert(url.to_string(), reply);
        self
    }

    fn sent(&self) -> Vec<String> {
        self.sent.lock().unwrap().clone()
    }
}

#[async_trait]
impl Resolver for FakeNet {
    async fn lookup(&self, host: &str, port: u16) -> Result<Vec<SocketAddr>, String> {
        if let Ok(ip) = host.parse::<IpAddr>() {
            return Ok(vec![SocketAddr::new(ip, port)]);
        }
        self.dns
            .get(host)
            .map(|ips| ips.iter().map(|ip| SocketAddr::new(*ip, port)).collect())
            .ok_or_else(|| format!("không phân giải được {host}"))
    }
}

#[async_trait]
impl UrlFetcher for FakeNet {
    async fn get(&self, url: &str, addr: SocketAddr) -> Result<FetchedPage, FetchError> {
        self.sent.lock().unwrap().push(url.to_string());
        assert!(
            !addr.ip().is_loopback(),
            "bài kiểm không được gửi tới máy cục bộ: {addr}"
        );
        match self.replies.get(url).cloned() {
            Some(Reply::Page(body)) => Ok(FetchedPage {
                status: 200,
                location: None,
                body,
            }),
            Some(Reply::Redirect(to)) => Ok(FetchedPage {
                status: 302,
                location: Some(to),
                body: String::new(),
            }),
            Some(Reply::Timeout) => Err(FetchError::Timeout),
            None => Ok(FetchedPage {
                status: 404,
                location: None,
                body: String::new(),
            }),
        }
    }
}

const META: &str = r#"<html><head>
    <meta property="og:title" content="Bài giảng Giải tích 1">
    <meta property="og:image" content="https://cdn.example.com/bia.png">
</head><body>…</body></html>"#;

async fn fixture(db: sqlx::PgPool, net: FakeNet) -> (Fixture, Arc<FakeNet>, String, i64) {
    let net = Arc::new(net);
    let f = Fixture::with_fetcher(db, net.clone()).await;
    let owner = f.login("chủ").await;
    let workspace = f.workspace("Nhóm", &[1]).await;
    let page = f.root_page(workspace, "Trang", 1).await;
    (f, net, owner, page)
}

#[tokio::test]
async fn pages_embeds__lien_ket_co_sieu_du_lieu() {
    support::with_database(|db| async move {
        let net = FakeNet::default()
            .dns("baigiang.example.com", "93.184.216.34")
            .reply(
                "https://baigiang.example.com/giai-tich",
                Reply::Page(META.into()),
            );
        let (f, _, owner, page) = fixture(db, net).await;

        let block = f
            .ok(
                "POST",
                &format!("/api/pages/{page}/embeds"),
                &owner,
                json!({"url": "https://baigiang.example.com/giai-tich"}),
            )
            .await;
        assert_eq!(block["type"], "embed");
        assert_eq!(block["props"]["title"], "Bài giảng Giải tích 1");
        assert_eq!(block["props"]["image"], "https://cdn.example.com/bia.png");
        assert_eq!(block["props"]["preview"], "ok");
    })
    .await;
}

#[tokio::test]
async fn pages_embeds__may_chu_dich_khong_tra_loi() {
    support::with_database(|db| async move {
        let net = FakeNet::default()
            .dns("cham.example.com", "93.184.216.34")
            .reply("https://cham.example.com/", Reply::Timeout);
        let (f, _, owner, page) = fixture(db, net).await;

        let block = f
            .ok(
                "POST",
                &format!("/api/pages/{page}/embeds"),
                &owner,
                json!({"url": "https://cham.example.com/"}),
            )
            .await;
        // Khối hiện địa chỉ trần, nêu chưa lấy được xem trước…
        assert_eq!(block["props"]["url"], "https://cham.example.com/");
        assert_eq!(block["props"]["title"], json!(null));
        assert_eq!(block["props"]["preview"], "unavailable");
        assert!(block["props"]["unavailable"]
            .as_str()
            .unwrap()
            .contains("không trả lời"));
        // …và không chặn thao tác soạn thảo: khối đã nằm trong trang, vẫn sửa tiếp được.
        let id = block["id"].as_i64().unwrap();
        assert_eq!(f.blocks(page, &owner).await.len(), 1);
        let (status, _) = f
            .post(
                &format!("/api/pages/{page}/content"),
                &owner,
                json!({"type": "paragraph", "content": "Gõ tiếp bình thường", "after": id}),
            )
            .await;
        assert_eq!(status, StatusCode::OK);
    })
    .await;
}

#[tokio::test]
async fn pages_embeds__dia_chi_tro_thang_vao_mang_noi_bo() {
    support::with_database(|db| async move {
        let (f, net, owner, page) = fixture(db, FakeNet::default()).await;
        // Dải nội bộ viết đủ kiểu: IPv4, máy cục bộ, IPv6, IPv4 bọc trong IPv6, siêu dữ liệu
        // của nhà cung cấp hạ tầng, và cả kiểu viết số thập phân/bát phân của 127.0.0.1.
        for raw in [
            "http://10.1.2.3/bi-mat",
            "http://127.0.0.1:8080/",
            "http://192.168.1.1/",
            "http://172.16.0.9/",
            "http://169.254.169.254/latest/meta-data/iam/",
            "http://[::1]/",
            "http://[fd00:ec2::254]/",
            "http://[::ffff:169.254.169.254]/",
            "http://[64:ff9b::a00:1]/",
            "http://2130706433/",
            "http://0177.0.0.1/",
            "file:///etc/passwd",
        ] {
            let (status, body) = f
                .post(
                    &format!("/api/pages/{page}/embeds"),
                    &owner,
                    json!({"url": raw}),
                )
                .await;
            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{raw}: {body}");
        }
        assert!(
            net.sent().is_empty(),
            "không gửi yêu cầu nào tới địa chỉ đó: {:?}",
            net.sent()
        );
        assert_eq!(f.blocks(page, &owner).await.len(), 0);
    })
    .await;
}

#[tokio::test]
async fn pages_embeds__chuyen_huong_vao_mang_noi_bo() {
    support::with_database(|db| async move {
        let net = FakeNet::default()
            .dns("congkhai.example.com", "93.184.216.34")
            .reply(
                "https://congkhai.example.com/di",
                Reply::Redirect("http://169.254.169.254/latest/meta-data/".into()),
            )
            .reply(
                "http://169.254.169.254/latest/meta-data/",
                Reply::Page("bí mật của máy chủ".into()),
            );
        let (f, net, owner, page) = fixture(db, net).await;

        let (status, body) = f
            .post(
                &format!("/api/pages/{page}/embeds"),
                &owner,
                json!({"url": "https://congkhai.example.com/di"}),
            )
            .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        assert_eq!(
            net.sent(),
            vec!["https://congkhai.example.com/di".to_string()],
            "dừng tại bước chuyển hướng, không lấy nội dung"
        );
    })
    .await;
}

#[tokio::test]
async fn pages_embeds__ten_mien_phan_giai_ra_dia_chi_noi_bo() {
    support::with_database(|db| async move {
        let net = FakeNet::default()
            .dns("noi-bo.example.com", "10.0.0.7")
            .dns("metadata.example.com", "169.254.169.254")
            .reply("https://noi-bo.example.com/", Reply::Page(META.into()));
        let (f, net, owner, page) = fixture(db, net).await;

        for raw in [
            "https://noi-bo.example.com/",
            "https://metadata.example.com/",
        ] {
            let (status, body) = f
                .post(
                    &format!("/api/pages/{page}/embeds"),
                    &owner,
                    json!({"url": raw}),
                )
                .await;
            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{raw}: {body}");
            assert!(body.as_str().unwrap().contains("mạng nội bộ"), "{body}");
        }
        assert!(
            net.sent().is_empty(),
            "từ chối trước khi gửi: {:?}",
            net.sent()
        );
    })
    .await;
}

#[tokio::test]
async fn pages_embeds__nguon_nam_trong_danh_sach_cho_phep() {
    support::with_database(|db| async move {
        let net = FakeNet::default()
            .dns("www.youtube.com", "142.250.1.1")
            .reply(
                "https://www.youtube.com/watch?v=abc",
                Reply::Page(META.into()),
            );
        let (f, _, owner, page) = fixture(db, net).await;

        let block = f
            .ok(
                "POST",
                &format!("/api/pages/{page}/embeds"),
                &owner,
                json!({"url": "https://www.youtube.com/watch?v=abc"}),
            )
            .await;
        assert_eq!(block["props"]["interactive"], true);
        let sandbox = block["props"]["sandbox"].as_str().unwrap();
        assert!(
            !sandbox.contains("allow-same-origin"),
            "khung hạn chế quyền không được chạm vào phiên đăng nhập: {sandbox}"
        );
        assert!(sandbox.contains("allow-scripts"));
    })
    .await;
}

#[tokio::test]
async fn pages_embeds__nguon_ngoai_danh_sach() {
    support::with_database(|db| async move {
        let net = FakeNet::default()
            .dns("notyoutube.com", "93.184.216.34")
            .reply("https://notyoutube.com/xem", Reply::Page(META.into()));
        let (f, _, owner, page) = fixture(db, net).await;

        let block = f
            .ok(
                "POST",
                &format!("/api/pages/{page}/embeds"),
                &owner,
                json!({"url": "https://notyoutube.com/xem"}),
            )
            .await;
        assert_eq!(
            block["props"]["interactive"], false,
            "không có khung tương tác"
        );
        assert_eq!(block["props"]["sandbox"], json!(null));
        // Vẫn là liên kết kèm xem trước.
        assert_eq!(block["props"]["url"], "https://notyoutube.com/xem");
        assert_eq!(block["props"]["title"], "Bài giảng Giải tích 1");
        assert_eq!(block["props"]["image"], "https://cdn.example.com/bia.png");
    })
    .await;
}
