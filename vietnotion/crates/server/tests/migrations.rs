mod support;

use sqlx::PgPool;
use vietnotion_server::migrations;

/// Thư mục `vietnotion/migrations`, tính từ gốc crate này.
const MIGRATIONS_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../migrations");

/// Mọi phiên bản di trú, lấy từ chính bộ di trú đã nhúng — không chép tay danh sách nào,
/// nên mỗi vùng chức năng thêm một di trú mới không phải sửa bài kiểm này.
fn versions() -> Vec<i64> {
    migrations::migrator()
        .iter()
        .filter(|migration| !migration.migration_type.is_down_migration())
        .map(|migration| migration.version)
        .collect()
}

/// Mọi đối tượng lược đồ do di trú tạo ra: bảng, kiểu liệt kê, hàm, khung nhìn, chuỗi.
/// Chỉ đếm bảng là không đủ — một di trú quên `DROP TYPE` vẫn để lại rác.
async fn schema_objects(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT format('%s %s', 'table', tablename)::text
           FROM pg_tables WHERE schemaname = current_schema()
         UNION ALL
         SELECT format('%s %s', 'view', viewname)::text
           FROM pg_views WHERE schemaname = current_schema()
         UNION ALL
         SELECT format('%s %s', 'sequence', sequencename)::text
           FROM pg_sequences WHERE schemaname = current_schema()
         UNION ALL
         SELECT format('%s %s', 'type', t.typname)::text
           FROM pg_type t JOIN pg_namespace n ON n.oid = t.typnamespace
          WHERE n.nspname = current_schema() AND t.typtype = 'e'
         UNION ALL
         SELECT format('%s %s', 'function', p.proname)::text
           FROM pg_proc p JOIN pg_namespace n ON n.oid = p.pronamespace
          WHERE n.nspname = current_schema()
         ORDER BY 1",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

/// Thuộc tính, không phải danh sách: mỗi `*.up.sql` phải có đúng một `*.down.sql` cùng tên.
#[test]
fn every_migration_can_be_reverted() {
    let mut ups: Vec<String> = Vec::new();
    let mut downs: Vec<String> = Vec::new();
    for entry in std::fs::read_dir(MIGRATIONS_DIR).unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if let Some(stem) = name.strip_suffix(".up.sql") {
            ups.push(stem.to_string());
        } else if let Some(stem) = name.strip_suffix(".down.sql") {
            downs.push(stem.to_string());
        } else {
            panic!("tệp di trú phải là `*.up.sql` hoặc `*.down.sql`: {name}");
        }
    }
    ups.sort();
    downs.sort();
    assert!(
        !ups.is_empty(),
        "không tìm thấy di trú nào trong {MIGRATIONS_DIR}"
    );
    assert_eq!(ups, downs, "mỗi di trú đi lên phải có một di trú đi xuống");
    assert_eq!(
        ups.len(),
        versions().len(),
        "bộ di trú đã nhúng và thư mục di trú phải khớp nhau"
    );
}

#[tokio::test]
async fn migrations_run_up_and_down_cleanly() {
    support::with_database(|pool| async move {
        let versions = versions();
        assert!(
            versions.len() >= 3,
            "phải có ít nhất ba di trú: {versions:?}"
        );
        // `with_database` đã chạy hết di trú; ghi lại lược đồ đầy đủ để so lại sau.
        let full = schema_objects(&pool).await;
        assert!(full.len() > 1, "lược đồ đầy đủ phải có đối tượng: {full:?}");

        // Lùi hết: từng di trú lùi đúng thứ tự ngược, và chỉ còn lại bảng ghi di trú.
        for version in versions.iter().rev() {
            assert_eq!(migrations::down_one(&pool).await.unwrap(), Some(*version));
        }
        assert_eq!(migrations::down_one(&pool).await.unwrap(), None);
        assert_eq!(
            schema_objects(&pool).await,
            ["table _sqlx_migrations"],
            "lùi hết di trú phải để lại lược đồ rỗng — kể cả kiểu liệt kê và hàm"
        );

        // Áp dụng lại từ đầu phải cho đúng lược đồ cũ, và lùi lại lần nữa vẫn sạch.
        migrations::up(&pool).await.unwrap();
        assert_eq!(schema_objects(&pool).await, full);
        for version in versions.iter().rev() {
            assert_eq!(migrations::down_one(&pool).await.unwrap(), Some(*version));
        }
        assert_eq!(
            schema_objects(&pool).await,
            ["table _sqlx_migrations"],
            "vòng thứ hai cũng phải sạch"
        );
        migrations::up(&pool).await.unwrap();
    })
    .await;
}

#[tokio::test]
async fn membership_and_session_round_trip() {
    support::with_database(|pool| async move {
        sqlx::raw_sql(
            "INSERT INTO users(subject) VALUES ('lan');
                       INSERT INTO workspaces(name) VALUES ('Nhóm');
                       INSERT INTO workspace_members VALUES (1, 1, 'admin');
                       INSERT INTO sessions(user_id) VALUES (1);",
        )
        .execute(&pool)
        .await
        .unwrap();
        let member: (String, String, String) = sqlx::query_as(
            "SELECT u.subject, w.name, m.role FROM sessions s
             JOIN users u ON u.id = s.user_id JOIN workspace_members m ON m.user_id = u.id
             JOIN workspaces w ON w.id = m.workspace_id WHERE s.expires_at > now()",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(member, ("lan".into(), "Nhóm".into(), "admin".into()));
    })
    .await;
}
