#![allow(non_snake_case)] // Tên bài kiểm trùng khóa tình huống trong đặc tả.

mod support;

use std::{sync::Arc, time::Duration};

use axum::http::StatusCode;
use serde_json::json;
use support::pages::Fixture;
use vietnotion_server::pages::{diagram, PlantUmlRenderer};

async fn setup(db: sqlx::PgPool) -> (Fixture, String, i64, i64) {
    let f = Fixture::new(db).await;
    let owner = f.login("chủ").await;
    let workspace = f.workspace("Nhóm", &[1]).await;
    let page = f.root_page(workspace, "Trang", 1).await;
    (f, owner, workspace, page)
}

#[tokio::test]
async fn pages_diagram_blocks__dung_so_do_khoi() {
    support::with_database(|db| async move {
        let (f, owner, _workspace, page) = setup(db).await;
        let source = "graph TD\n  A[Nhận đề] --> B{Đủ dữ liệu?}\n  \
                      B -- Có --> C[Giải]\n  B -- Chưa --> D[Hỏi lại]";
        let block = f
            .block(
                page,
                &owner,
                json!({"type": "diagram", "content": source, "props": {"engine": "mermaid"}}),
            )
            .await;

        let saved = f.blocks(page, &owner).await;
        let diagram_block = saved.iter().find(|b| b["id"] == block).unwrap();
        // Sơ đồ có đúng bốn nút, và đó là bốn nút mà khối sẽ dựng.
        assert_eq!(diagram_block["props"]["error"], json!(null));
        assert_eq!(diagram_block["props"]["kind"], "graph");
        assert_eq!(
            diagram_block["props"]["nodes"],
            json!(["A", "B", "C", "D"]),
            "sơ đồ bốn nút"
        );
        // Nguyên văn chữ vẫn nằm trong dữ liệu trang, không phải ảnh đã dựng.
        assert_eq!(diagram_block["content"], source);
        let stored: String = sqlx::query_scalar("SELECT content FROM page_blocks WHERE id = $1")
            .bind(block)
            .fetch_one(&f.db)
            .await
            .unwrap();
        assert_eq!(stored, source);
        assert!(
            !stored.contains("<svg"),
            "dữ liệu trang giữ chữ, không giữ hình đã dựng"
        );
    })
    .await;
}

/// Phần "các khối khác vẫn hiện bình thường" của tình huống cùng tên được kiểm ở giao diện
/// (`web/src/editor/diagramBlock.test.tsx`), nơi có khung soạn thảo thật để thấy khối hỏng
/// không kéo đổ khối bên cạnh. Ở đây kiểm phần máy chủ: khối sai cú pháp vẫn được lưu nguyên
/// văn và mang theo lý do, chứ không bị từ chối.
#[tokio::test]
async fn a_diagram_that_does_not_parse_is_still_stored_with_its_reason() {
    support::with_database(|db| async move {
        let (f, owner, _workspace, page) = setup(db).await;
        let before = f
            .block(
                page,
                &owner,
                json!({"type": "paragraph", "content": "Đoạn trước"}),
            )
            .await;
        let broken = "graph TD\n  A[Chưa đóng ngoặc --> B";
        let block = f
            .block(page, &owner, json!({"type": "diagram", "content": broken}))
            .await;
        let after = f
            .block(
                page,
                &owner,
                json!({"type": "paragraph", "content": "Đoạn sau"}),
            )
            .await;

        let blocks = f.blocks(page, &owner).await;
        let diagram_block = blocks.iter().find(|b| b["id"] == block).unwrap();
        assert_eq!(diagram_block["content"], broken);
        assert!(diagram_block["props"]["error"]
            .as_str()
            .unwrap()
            .contains("["));
        let ids: Vec<i64> = blocks.iter().map(|b| b["id"].as_i64().unwrap()).collect();
        assert_eq!(ids, vec![before, block, after]);
        assert!(blocks
            .iter()
            .filter(|b| b["id"] != block)
            .all(|b| b["props"]["error"].is_null()));
    })
    .await;
}

#[tokio::test]
async fn pages_diagram_blocks__dung_hinh_qua_han_thi_dung() {
    support::with_database(|db| async move {
        // Một "PlantUML" giả chạy lâu hơn hạn thời gian rất nhiều. `exec` để chính tiến trình
        // chạy lâu mang cái pid ghi ra tệp, nên bài kiểm xác minh đúng tiến trình đó đã chết.
        let pidfile = std::env::temp_dir().join(format!(
            "vietnotion-plantuml-{}-{:?}.pid",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_file(&pidfile);
        let script = format!("echo $$ > {}; exec sleep 30", pidfile.to_string_lossy());
        let renderer = PlantUmlRenderer::from_command("/bin/sh -c", Duration::from_millis(250))
            .unwrap()
            .with_arg(script);

        let f = Fixture::with_plantuml(db, Arc::new(renderer)).await;
        let owner = f.login("chủ").await;
        let workspace = f.workspace("Nhóm", &[1]).await;
        let page = f.root_page(workspace, "Trang", 1).await;

        let started = std::time::Instant::now();
        let response = f
            .ok(
                "POST",
                &format!("/api/pages/{page}/diagrams/render"),
                &owner,
                json!({"source": "@startuml\nAlice -> Bob\n@enduml"}),
            )
            .await;
        let waited = started.elapsed();

        // Khối báo quá hạn, chứ không treo mãi.
        let error = response["error"].as_str().unwrap_or_default();
        assert!(error.contains("quá hạn"), "{response}");
        assert!(waited < Duration::from_secs(5), "đã chờ {waited:?}");

        // Tiến trình dựng hình thật sự bị dừng, không còn chạy tiếp ở nền.
        let mut pid = None;
        for _ in 0..50 {
            if let Ok(raw) = std::fs::read_to_string(&pidfile) {
                if let Ok(parsed) = raw.trim().parse::<i32>() {
                    pid = Some(parsed);
                    break;
                }
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let pid = pid.expect("tiến trình con phải kịp ghi pid");
        let mut alive = true;
        for _ in 0..50 {
            // `kill -0` chỉ hỏi tiến trình còn sống không, không gửi tín hiệu nào.
            let status = std::process::Command::new("/bin/kill")
                .args(["-0", &pid.to_string()])
                .stderr(std::process::Stdio::null())
                .status()
                .unwrap();
            if !status.success() {
                alive = false;
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let _ = std::fs::remove_file(&pidfile);
        assert!(
            !alive,
            "tiến trình dựng hình {pid} phải bị dừng khi quá hạn"
        );

        // Máy chủ chính không bị ảnh hưởng: yêu cầu kế tiếp vẫn phục vụ bình thường.
        let blocks = f.blocks(page, &owner).await;
        assert!(blocks.is_empty());
        let health = f.ok("GET", "/api/health", &owner, json!({})).await;
        assert_eq!(health["status"], "ok");
    })
    .await;
}

#[tokio::test]
async fn pages_diagram_blocks__quan_tri_vien_tat_plantuml() {
    support::with_database(|db| async move {
        let f = Fixture::new(db).await;
        let admin = f.login("quản trị").await;
        let workspace = f.workspace("Nhóm", &[]).await;
        sqlx::query("INSERT INTO workspace_members VALUES ($1, 1, 'admin')")
            .bind(workspace)
            .execute(&f.db)
            .await
            .unwrap();
        let page = f.root_page(workspace, "Trang", 1).await;

        // Trước khi tắt: lệnh chèn PlantUML có trong danh sách và khối tạo được.
        let before = f
            .ok(
                "GET",
                &format!("/api/workspaces/{workspace}/diagram-settings"),
                &admin,
                json!({}),
            )
            .await;
        assert_eq!(before["plantuml_enabled"], true);
        assert_eq!(before["engines"], json!(["mermaid", "plantuml"]));
        let source = "@startuml\nAlice -> Bob: chào\n@enduml";
        let existing = f
            .block(
                page,
                &admin,
                json!({"type": "diagram", "content": source, "props": {"engine": "plantuml"}}),
            )
            .await;

        // Quản trị viên tắt khối PlantUML cho cả không gian.
        let after = f
            .ok(
                "PUT",
                &format!("/api/workspaces/{workspace}/diagram-settings"),
                &admin,
                json!({"plantuml_enabled": false}),
            )
            .await;
        assert_eq!(after["plantuml_enabled"], false);

        // Lệnh chèn khối PlantUML không còn trong danh sách.
        let settings = f
            .ok(
                "GET",
                &format!("/api/workspaces/{workspace}/diagram-settings"),
                &admin,
                json!({}),
            )
            .await;
        assert_eq!(settings["engines"], json!(["mermaid"]));
        let (status, _) = f
            .send(
                "POST",
                &format!("/api/pages/{page}/content"),
                Some(&admin),
                Some(json!({"type": "diagram", "content": source,
                            "props": {"engine": "plantuml"}})),
            )
            .await;
        assert_eq!(
            status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "không tạo thêm được khối PlantUML"
        );

        // Khối cũ không biến mất mà hiện nguyên văn chữ.
        let blocks = f.blocks(page, &admin).await;
        let old = blocks.iter().find(|b| b["id"] == existing).unwrap();
        assert_eq!(old["content"], source);
        assert_eq!(old["props"]["disabled"], true);

        // Mermaid không bị ảnh hưởng.
        f.block(
            page,
            &admin,
            json!({"type": "diagram", "content": "graph TD\n A --> B"}),
        )
        .await;
    })
    .await;
}

#[tokio::test]
async fn pages_diagram_blocks__chi_quan_tri_vien_doi_duoc_cau_hinh() {
    support::with_database(|db| async move {
        let f = Fixture::new(db).await;
        let _admin = f.login("quản trị").await;
        let member = f.login("thành viên").await;
        let workspace = f.workspace("Nhóm", &[2]).await;
        sqlx::query("INSERT INTO workspace_members VALUES ($1, 1, 'admin')")
            .bind(workspace)
            .execute(&f.db)
            .await
            .unwrap();

        let (status, _) = f
            .send(
                "PUT",
                &format!("/api/workspaces/{workspace}/diagram-settings"),
                Some(&member),
                Some(json!({"plantuml_enabled": false})),
            )
            .await;
        assert_eq!(
            status,
            StatusCode::FORBIDDEN,
            "thành viên thường không tắt được PlantUML"
        );
    })
    .await;
}

#[tokio::test]
async fn pages_diagram_blocks__kiem_giay_phep_khi_dong_goi() {
    support::with_database(|db| async move {
        let f = Fixture::new(db).await;
        let owner = f.login("chủ").await;

        // Danh sách bộ dựng hình kèm giấy phép đi cùng bản phát hành: nó được nhúng vào
        // chính binary máy chủ và công bố ở `/api/renderers`.
        let published = f.ok("GET", "/api/renderers", &owner, json!({})).await;
        let renderers = published["renderers"].as_array().unwrap();
        assert!(!renderers.is_empty());

        let mut names: Vec<&str> = Vec::new();
        for renderer in renderers {
            let name = renderer["name"].as_str().expect("mỗi bộ dựng hình có tên");
            let license = renderer["license"].as_str().expect("và có giấy phép");
            names.push(name);
            if renderer["bundled"].as_bool().unwrap_or(false) {
                assert!(
                    diagram::BUNDLING_ALLOWED_LICENSES.contains(&license),
                    "{name} được đóng gói kèm nhưng giấy phép {license} thuộc nhóm bị cấm"
                );
            }
        }
        assert!(names.contains(&"mermaid") && names.contains(&"plantuml"));

        // PlantUML có giấy phép GPL nên bản phát hành không được mang nó theo.
        let plantuml = renderers.iter().find(|r| r["name"] == "plantuml").unwrap();
        assert_eq!(plantuml["bundled"], false);
        assert!(
            !diagram::BUNDLING_ALLOWED_LICENSES.contains(&plantuml["license"].as_str().unwrap())
        );
    })
    .await;
}
