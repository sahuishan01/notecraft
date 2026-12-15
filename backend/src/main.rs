use notecraft_server::build_router;
use notecraft_server::db::init_pool;
use std::env;
use std::path::Path;
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bind_addr = env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:8150".to_string());
    let database_url =
        env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite://./data/notecraft.db?mode=rwc".to_string());
    let static_dir = env::var("STATIC_DIR").unwrap_or_else(|_| "../web/dist".to_string());

    if database_url.starts_with("sqlite://./data/") {
        std::fs::create_dir_all("./data")?;
    }

    let pool = init_pool(&database_url).await?;
    let static_opt = if Path::new(&static_dir).exists() {
        Some(static_dir.as_str())
    } else {
        None
    };

    let app = build_router(pool, static_opt);
    let listener = TcpListener::bind(&bind_addr).await?;
    println!("notecraft-server listening on http://{bind_addr}");
    axum::serve(listener, app).await?;
    Ok(())
}
