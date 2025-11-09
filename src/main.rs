mod config;
mod db;
mod error;
mod models;
mod routes;
mod services;
mod utils;

use std::net::SocketAddr;

use axum::{Extension, Router};
use tower_http::cors::{Any, CorsLayer};

#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
    // Try to load config from file first, fallback to environment variables
    let config = match config::Config::from_file("config.toml") {
        Ok(config) => {
            println!("✅ Loaded configuration from config.toml");
            config
        }
        Err(_) => {
            panic!("config.toml is not found")
        }
    };

    let db = db::init(&config).await?;

    let app = Router::new()
        .nest("/api/documents", routes::documents::router())
        .nest("/api/verify", routes::verify::router())
        .layer(Extension(db))
        .layer(CorsLayer::new().allow_origin(Any));

    let addr = SocketAddr::from(([0, 0, 0, 0], config.server.port));
    println!("🚀 Server running on http://{}", addr);
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}
