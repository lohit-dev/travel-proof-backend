mod config;
mod db;
mod error;
mod models;
mod routes;
mod services;
mod utils;

use crate::error::AppError;
use std::net::SocketAddr;

use axum::{Extension, Router};
use tower_http::cors::{Any, CorsLayer};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), AppError> {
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

    let server_port = config.server.port;
    let app = Router::new()
        .route("/api/health", axum::routing::get(|| async { "OK" }))
        .nest("/api/documents", routes::documents::router())
        .nest("/api/verify", routes::verify::router())
        .layer(Extension(db))
        .layer(Extension(config))
        .layer(
            CorsLayer::new()
                .allow_origin(Any)
                .allow_methods(Any)
                .allow_headers(Any),
        );

    let addr = SocketAddr::from(([0, 0, 0, 0], server_port));
    println!("🚀 Server running on http://{}", addr);
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}
