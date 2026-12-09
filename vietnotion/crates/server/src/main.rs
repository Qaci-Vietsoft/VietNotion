use vietnotion_server::{app, AppState};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();

    let state = AppState::from_env();
    let router = app(state);

    let addr = std::env::var("LISTEN_ADDR").unwrap_or_else(|_| "127.0.0.1:3000".to_string());
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    println!("vietnotion-server đang chạy tại http://{addr}");

    axum::serve(listener, router).await?;
    Ok(())
}
