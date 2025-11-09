use crate::config::Config;
use anyhow::Result;
use sqlx::{Pool, Postgres, postgres::PgPoolOptions};

pub type Db = Pool<Postgres>;

pub async fn init(config: &Config) -> Result<Db> {
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&config.database.url)
        .await?;

    sqlx::migrate!("./migrations").run(&pool).await?;
    println!("migrations applied and database initialized");
    Ok(pool)
}
