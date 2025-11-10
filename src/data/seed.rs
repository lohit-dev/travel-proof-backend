use crate::config::Config;
use chrono::Utc;
use sqlx::{Row, postgres::PgPoolOptions};
use uuid::Uuid;

/// Intended to be run seperately - add --bin tag to run this

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Load config
    let config =
        Config::from_file("config.toml").map_err(|e| format!("Failed to load config: {}", e))?;

    // Connect to database
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&config.database.url)
        .await?;

    println!("🌱 Starting seed data insertion...");

    // Create or get a test user
    let test_user_address = "0x1234567890123456789012345678901234567890";
    let user_id = Uuid::new_v4();

    // Insert user (or get existing)
    let user = sqlx::query(
        "INSERT INTO users (id, address) VALUES ($1, $2) 
         ON CONFLICT (address) DO UPDATE SET address = $2 
         RETURNING id",
    )
    .bind(user_id)
    .bind(test_user_address)
    .fetch_optional(&pool)
    .await?;

    let final_user_id = if let Some(row) = user {
        row.try_get::<Uuid, _>("id")?
    } else {
        // If no row returned, fetch the existing user
        let existing_user = sqlx::query("SELECT id FROM users WHERE address = $1")
            .bind(test_user_address)
            .fetch_one(&pool)
            .await?;
        existing_user.try_get::<Uuid, _>("id")?
    };

    println!("✅ User created/found: {}", final_user_id);

    // Document 1: Verified document
    let verified_doc_id = Uuid::new_v4();
    let verified_file_hash = "a1b2c3d4e5f6789012345678901234567890abcdef1234567890abcdef123456";
    let verified_tx_hash = "0x1234567890123456789012345678901234567890123456789012345678901234";
    let verified_block_number: i64 = 12345;

    sqlx::query(
        "INSERT INTO documents (id, user_id, file_name, file_hash, document_type, verified, tx_hash, block_number, created_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
         ON CONFLICT (file_hash) DO NOTHING"
    )
    .bind(verified_doc_id)
    .bind(final_user_id)
    .bind("passport_verified.pdf")
    .bind(verified_file_hash)
    .bind("passport")
    .bind(true)
    .bind(verified_tx_hash)
    .bind(verified_block_number)
    .bind(Utc::now())
    .execute(&pool)
    .await?;

    println!("✅ Verified document inserted: {}", verified_doc_id);

    // Document 2: Not verified document
    let unverified_doc_id = Uuid::new_v4();
    let unverified_file_hash = "f1e2d3c4b5a6789012345678901234567890abcdef1234567890abcdef123456";

    sqlx::query(
        "INSERT INTO documents (id, user_id, file_name, file_hash, document_type, verified, created_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         ON CONFLICT (file_hash) DO NOTHING"
    )
    .bind(unverified_doc_id)
    .bind(final_user_id)
    .bind("driver_license_pending.pdf")
    .bind(unverified_file_hash)
    .bind("driver_license")
    .bind(false)
    .bind(Utc::now())
    .execute(&pool)
    .await?;

    println!("✅ Unverified document inserted: {}", unverified_doc_id);

    println!("🎉 Seed data insertion complete!");
    println!("\nSummary:");
    println!("  - User address: {}", test_user_address);
    println!("  - Verified document ID: {}", verified_doc_id);
    println!("  - Unverified document ID: {}", unverified_doc_id);
    println!("\nYou can now view these documents in your UI!");

    Ok(())
}
