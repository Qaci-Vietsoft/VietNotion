use std::time::Duration;

use vietnotion_server::{app, collab, usage, AppState};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();

    let state = AppState::from_env();
    if let Ok(pool) = state.pool_for_workers() {
        // Tiến trình nền gửi thông báo trong hộp thư đi.
        collab::spawn_worker(pool.clone(), Duration::from_secs(1));
        // Đổ số đếm thống kê sử dụng xuống cơ sở dữ liệu theo lô.
        usage::spawn_flusher(state.usage(), pool, usage::FLUSH_EVERY);
    }
    let router = app(state);

    let addr = std::env::var("LISTEN_ADDR").unwrap_or_else(|_| "127.0.0.1:3000".to_string());
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    println!("vietnotion-server đang chạy tại http://{addr}");

    axum::serve(listener, router).await?;
    Ok(())
}
