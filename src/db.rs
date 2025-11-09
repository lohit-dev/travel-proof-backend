use crate::config::Config;
use crate::error::AppError;
use sqlx::{Pool, Postgres, postgres::PgPoolOptions};

pub type Db = Pool<Postgres>;

pub async fn init(config: &Config) -> Result<Db, AppError> {
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&config.database.url)
        .await?;

    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .map_err(|e| AppError::Db(sqlx::Error::from(e)))?;
    println!("migrations applied and database initialized");
    Ok(pool)
}
