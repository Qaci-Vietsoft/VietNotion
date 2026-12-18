use std::{sync::Arc, time::Duration};

mod approvals;
mod assistant;
pub mod audit;
mod backups;
mod clip;
pub mod auth;
pub mod google_keys;
pub mod collab;
mod data;
pub mod databases;
mod integrations;
mod invitations;
mod error;
mod mcp;
mod notion_link;
pub mod pages;
pub mod permissions;
mod publish;
mod tokens;
mod webhooks;
mod search_data;
pub mod usage;
pub mod workspaces;
pub mod writing;
pub use error::ApiError;

use axum::extract::State;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{json, Value};
use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;
use tower_http::services::ServeDir;

/// Trạng thái dùng chung cho toàn bộ route.
///
/// `db` là pool kết nối "lazy": tạo được ngay cả khi PostgreSQL chưa chạy, lần kết nối thật chỉ
/// diễn ra ở truy vấn đầu tiên. Nhờ vậy server vẫn khởi động được khi chưa có cơ sở dữ liệu.
#[derive(Clone)]
pub struct AppState {
    db: Option<PgPool>,
    auth: Option<Arc<dyn auth::AuthProvider>>,
    /// Cửa duy nhất tới mô hình ngôn ngữ. Không cấu hình thì các đường AI trả 503.
    ai: Option<Arc<llm_gateway::Gateway>>,
    /// Chỉ mục từ khóa đang nằm trong bộ nhớ, một chỉ mục cho mỗi không gian.
    search: Arc<search_data::retrieval::SearchIndexes>,
    /// Cửa duy nhất để máy chủ tự đi lấy một địa chỉ ngoài (xem trước liên kết nhúng).
    /// Bài kiểm thay bằng một bản giả để không chạm tới mạng thật.
    fetcher: Arc<dyn pages::UrlFetcher>,
    /// Các tài liệu CRDT đang mở, dùng chung giữa kênh thời gian thực và các route HTTP.
    collab: Arc<collab::Registry>,
    /// Bộ dựng PlantUML ở tiến trình riêng. Không cấu hình thì khối PlantUML hiện nguyên văn.
    plantuml: Option<Arc<pages::PlantUmlRenderer>>,
    /// Mô hình thật (llama.cpp nội bộ), để hỏi trạng thái và đánh thức máy mô hình. Văn bản người dùng vẫn chỉ đi
    /// qua `ai` (gateway); bản này không có cách nào gửi văn bản tới mô hình.
    model: Option<ModelHandle>,
    /// Bộ đếm thống kê sử dụng (ngày · người · tính năng), đổ xuống `usage_daily` theo lô.
    usage: usage::UsageCounter,
}

/// Mô hình thật đang cắm, để hỏi trạng thái. Không bản nào gửi được văn bản tới mô hình ngoài gateway.
#[derive(Clone)]
pub(crate) enum ModelHandle {
    /// llama.cpp nội bộ hoặc dịch vụ ngoài chuẩn OpenAI.
    Local(Arc<llm_gateway::LocalModelProvider>),
    /// Công cụ AI dòng lệnh đã đăng nhập trên máy chủ (Claude Code, Codex, Gemini CLI).
    Cli(Arc<llm_gateway::CliModelProvider>),
}

impl AppState {
    pub fn new(db: Option<PgPool>) -> Self {
        Self {
            db,
            auth: None,
            ai: None,
            search: Arc::new(search_data::retrieval::SearchIndexes::default()),
            fetcher: Arc::new(pages::UnconfiguredFetcher),
            collab: Arc::new(collab::Registry::default()),
            plantuml: None,
            model: None,
            usage: usage::UsageCounter::default(),
        }
    }

    /// Cắm bộ dựng PlantUML. Bài kiểm dùng một lệnh giả để không cần cài Java.
    pub fn with_plantuml(mut self, renderer: Arc<pages::PlantUmlRenderer>) -> Self {
        self.plantuml = Some(renderer);
        self
    }

    pub(crate) fn plantuml(&self) -> Option<Arc<pages::PlantUmlRenderer>> {
        self.plantuml.clone()
    }

    /// Thay bộ đi lấy địa chỉ ngoài (bài kiểm dùng bản giả, không ra mạng thật).
    pub fn with_url_fetcher(mut self, fetcher: Arc<dyn pages::UrlFetcher>) -> Self {
        self.fetcher = fetcher;
        self
    }

    pub(crate) fn url_fetcher(&self) -> Result<Arc<dyn pages::UrlFetcher>, ApiError> {
        Ok(self.fetcher.clone())
    }

    /// Pool kết nối, hoặc lỗi "chưa cấu hình" nếu chạy không có cơ sở dữ liệu.
    pub(crate) fn pool(&self) -> Result<&PgPool, ApiError> {
        self.db.as_ref().ok_or(ApiError::Unavailable)
    }

    /// Đổi khoảng làm mới chỉ mục tìm kiếm. Bài kiểm dùng `Duration::ZERO` để diễn lại cảnh
    /// "một phút sau" mà không phải chờ thật.
    pub fn with_search_refresh(mut self, interval: Duration) -> Self {
        self.search = Arc::new(search_data::retrieval::SearchIndexes::new(interval));
        self
    }

    /// Cắm cửa gọi mô hình ngôn ngữ. Mọi văn bản đi qua cửa này đều được che định danh.
    /// Mô hình thật (llama.cpp nội bộ): gateway gọi nó để sinh chữ, máy chủ giữ thêm một tham chiếu
    /// để hỏi trạng thái và đánh thức máy mô hình.
    pub fn with_local_model(mut self, provider: Arc<llm_gateway::LocalModelProvider>) -> Self {
        self.ai = Some(Arc::new(llm_gateway::Gateway::new(provider.clone(), writing::REAL_MODEL_TIMEOUT)));
        self.model = Some(ModelHandle::Local(provider));
        self
    }

    /// Cắm công cụ AI dòng lệnh đã đăng nhập trên máy (`VIETNOTION_LLM_CLI`). Văn bản vẫn chỉ đi qua gateway.
    pub fn with_cli_model(mut self, provider: Arc<llm_gateway::CliModelProvider>) -> Self {
        self.ai = Some(Arc::new(llm_gateway::Gateway::new(provider.clone(), writing::REAL_MODEL_TIMEOUT)));
        self.model = Some(ModelHandle::Cli(provider));
        self
    }

    /// Bộ đếm thống kê sử dụng dùng chung.
    pub fn usage(&self) -> usage::UsageCounter {
        self.usage.clone()
    }

    pub(crate) fn model(&self) -> Option<&ModelHandle> {
        self.model.as_ref()
    }

    /// Cửa gọi mô hình cho một yêu cầu.
    ///
    /// Người dùng tự chọn dịch vụ AI bằng khoá của chính họ (tiêu đề `x-vietnotion-ai-vendor`,
    /// `-model`, `-key`, khoá chỉ giữ ở trình duyệt): dựng một gateway riêng cho đúng yêu cầu này
    /// rồi bỏ — văn bản vẫn qua lớp che định danh như mọi đường khác. Khoá không được lưu hay ghi
    /// nhật ký ở đâu. Không có tiêu đề thì dùng mô hình mặc định của máy chủ.
    pub(crate) fn gateway_for(&self, headers: &axum::http::HeaderMap) -> Result<Arc<llm_gateway::Gateway>, ApiError> {
        let header = |name: &str| headers.get(name).and_then(|value| value.to_str().ok()).map(str::trim);
        let Some(vendor) = header("x-vietnotion-ai-vendor").filter(|value| !value.is_empty()) else {
            return self.ai.clone().ok_or(ApiError::Unavailable);
        };
        let vendor = llm_gateway::HostedVendor::parse(vendor)
            .ok_or_else(|| ApiError::Rejected("Dịch vụ AI không được hỗ trợ: chọn Claude, OpenAI hoặc Gemini".into()))?;
        let model = header("x-vietnotion-ai-model").unwrap_or_default();
        let key = header("x-vietnotion-ai-key").unwrap_or_default();
        if key.is_empty() {
            return Err(ApiError::Rejected(format!("Chưa nhập khoá API cho {}", vendor.label())));
        }
        let provider = llm_gateway::HostedModelProvider::new(vendor, model, key)
            .map_err(|error| ApiError::Rejected(format!("{}: {error}", vendor.label())))?;
        Ok(Arc::new(llm_gateway::Gateway::new(Arc::new(provider), writing::REAL_MODEL_TIMEOUT)))
    }

    pub fn with_model_gateway(mut self, gateway: Arc<llm_gateway::Gateway>) -> Self {
        self.ai = Some(gateway);
        self
    }

    /// Bản sao pool cho các tiến trình nền (gửi thông báo, chốt đợt sửa).
    pub fn pool_for_workers(&self) -> Result<PgPool, ApiError> {
        self.pool().cloned()
    }

    pub fn with_auth_provider(mut self, provider: Arc<dyn auth::AuthProvider>) -> Self {
        self.auth = Some(provider);
        self
    }

    /// Dựng trạng thái từ biến môi trường `DATABASE_URL`. Không có biến này thì bỏ qua cơ sở dữ
    /// liệu, server vẫn chạy được (trạng thái sức khỏe sẽ báo "not_configured").
    pub fn from_env() -> Self {
        let db = std::env::var("DATABASE_URL")
            .ok()
            .and_then(|url| PgPoolOptions::new().connect_lazy(&url).ok());
        let enabled = std::env::var("VIETNOTION_DEV_AUTH").as_deref() == Ok("true");
        // Có FIREBASE_PROJECT_ID thì chỉ đăng nhập qua Firebase; đăng nhập theo tên (không mật
        // khẩu) không bao giờ bật song song trên bản đưa lên mạng.
        let firebase = std::env::var("FIREBASE_PROJECT_ID")
            .ok()
            .filter(|id| !id.trim().is_empty());
        let provider: Option<Arc<dyn auth::AuthProvider>> = match (db.clone(), firebase) {
            (Some(pool), Some(project)) => {
                if enabled {
                    eprintln!("FIREBASE_PROJECT_ID đã đặt: bỏ qua VIETNOTION_DEV_AUTH");
                }
                Some(Arc::new(auth::FirebaseAuthProvider::new(
                    pool,
                    project.trim(),
                    Arc::new(auth::GoogleSigningKeys::new()),
                )))
            }
            (Some(pool), None) => auth::DevAuthProvider::from_config(pool, enabled)
                .map(|provider| Arc::new(provider) as Arc<dyn auth::AuthProvider>),
            (None, _) => None,
        };
        let fake_ai = std::env::var("VIETNOTION_FAKE_AI").as_deref() == Ok("true");
        let llm_url = std::env::var("VIETNOTION_LLM_URL").ok().filter(|url| !url.trim().is_empty());
        let llm_model_set = std::env::var("VIETNOTION_LLM_MODEL").ok().filter(|model| !model.trim().is_empty());
        let llm_model = llm_model_set.clone().unwrap_or_else(|| "gemma3:4b".to_string());
        let llm_cli = std::env::var("VIETNOTION_LLM_CLI").ok().filter(|tool| !tool.trim().is_empty());
        let state = Self::new(db);
        // Công cụ AI dòng lệnh đã đăng nhập trên máy (đặt rõ ràng) được ưu tiên hơn VIETNOTION_LLM_URL.
        let cli = llm_cli.and_then(|name| {
            let Some(tool) = llm_gateway::CliTool::parse(&name) else {
                eprintln!("VIETNOTION_LLM_CLI={name} không hợp lệ (claude, codex hoặc gemini); dùng cấu hình AI còn lại");
                return None;
            };
            match llm_gateway::CliModelProvider::new(tool, llm_model_set.as_deref()) {
                Ok(provider) => Some(Arc::new(provider)),
                Err(error) => {
                    eprintln!("{error}; dùng cấu hình AI còn lại");
                    None
                }
            }
        });
        let real = if cli.is_some() {
            None
        } else {
            llm_url.and_then(|url| match llm_gateway::LocalModelProvider::new(&url, &llm_model) {
                Ok(provider) => Some(Arc::new(match std::env::var("VIETNOTION_LLM_API_KEY") {
                    Ok(key) => provider.with_api_key(&key),
                    Err(_) => provider,
                })),
                Err(error) => {
                    eprintln!("không dựng được kết nối tới mô hình ({error}); dùng cấu hình AI còn lại");
                    None
                }
            })
        };
        let state = if let Some(provider) = cli {
            eprintln!(
                "Copilot dùng {} đã đăng nhập trên máy này (chưa đăng nhập thì chạy: {})",
                provider.model(),
                provider.tool().login_command()
            );
            state.with_cli_model(provider)
        } else if let Some(provider) = real {
            eprintln!("Copilot dùng mô hình {llm_model}");
            state.with_local_model(provider)
        } else if fake_ai {
            state.with_model_gateway(Arc::new(llm_gateway::Gateway::new(
                Arc::new(llm_gateway::DeterministicFakeProvider),
                writing::DEFAULT_MODEL_TIMEOUT,
            )))
        } else {
            state
        };
        let state = match pages::PlantUmlRenderer::from_env() {
            Some(renderer) => state.with_plantuml(Arc::new(renderer)),
            None => state,
        };
        match provider {
            Some(provider) => state.with_auth_provider(provider),
            None => state,
        }
    }
}

/// Đường dẫn tới thư mục chứa trang tĩnh, tính từ gốc crate `vietnotion-server`.
pub const STATIC_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/static");

pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/api/health", get(health))
        .route("/api/auth/login", post(auth::login))
        .route("/api/auth/me", get(auth::current))
        .route("/api/auth/logout", post(auth::logout))
        .merge(data::router())
        .merge(assistant::router())
        .merge(writing::router())
        .merge(search_data::router())
        .merge(pages::router())
        .merge(databases::router())
        .merge(collab::router())
        .merge(workspaces::router())
        .merge(audit::router())
        .merge(publish::router())
        .merge(approvals::router())
        .merge(backups::router())
        .merge(tokens::router())
        .merge(clip::router())
        .merge(mcp::router())
        .merge(webhooks::router())
        .fallback_service(ServeDir::new(STATIC_DIR))
        .layer(axum::middleware::from_fn_with_state(state.clone(), audit::layer))
        .layer(axum::middleware::from_fn_with_state(state.clone(), usage::layer))
        .layer(axum::middleware::from_fn_with_state(state.clone(), tokens::layer))
        .layer(axum::middleware::from_fn(clip::cors_layer))
        .with_state(state)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum DatabaseStatus {
    NotConfigured,
    Connected,
    Unreachable,
}

impl DatabaseStatus {
    fn as_str(self) -> &'static str {
        match self {
            DatabaseStatus::NotConfigured => "not_configured",
            DatabaseStatus::Connected => "connected",
            DatabaseStatus::Unreachable => "unreachable",
        }
    }
}

async fn database_status(db: &Option<PgPool>) -> DatabaseStatus {
    let Some(pool) = db else {
        return DatabaseStatus::NotConfigured;
    };

    let ping = sqlx::query("SELECT 1").execute(pool);
    match tokio::time::timeout(Duration::from_secs(2), ping).await {
        Ok(Ok(_)) => DatabaseStatus::Connected,
        _ => DatabaseStatus::Unreachable,
    }
}

async fn health(State(state): State<AppState>) -> Json<Value> {
    let database = database_status(&state.db).await;
    Json(json!({
        "status": "ok",
        "database": database.as_str(),
    }))
}

/// Công cụ di trú lược đồ, dùng chung bởi binary `migrate` và test tích hợp.
pub mod migrations {
    use sqlx::migrate::Migrator;
    use sqlx::PgPool;

    /// Nhúng các tệp trong `vietnotion/migrations` vào lúc biên dịch.
    pub fn migrator() -> Migrator {
        sqlx::migrate!("../../migrations")
    }

    /// Chạy mọi di trú chưa áp dụng.
    pub async fn up(pool: &PgPool) -> anyhow::Result<()> {
        migrator().run(pool).await?;
        Ok(())
    }

    /// Lùi lại đúng một di trú gần nhất đã áp dụng. Không làm gì nếu chưa có di trú nào chạy.
    pub async fn down_one(pool: &PgPool) -> anyhow::Result<Option<i64>> {
        let applied: Vec<i64> =
            sqlx::query_scalar("SELECT version FROM _sqlx_migrations ORDER BY version")
                .fetch_all(pool)
                .await?;

        let Some(&current) = applied.last() else {
            return Ok(None);
        };
        let target = applied
            .get(applied.len().saturating_sub(2))
            .copied()
            .filter(|&v| v != current)
            .unwrap_or(0);

        migrator().undo(pool, target).await?;
        Ok(Some(current))
    }
}
