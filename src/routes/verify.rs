use crate::config::Config;
use crate::error::AppError;
use crate::models::document::Document;
use crate::services::blockchain;
use axum::{Extension, Json, Router, response::IntoResponse, routing::post};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;

#[derive(Deserialize)]
pub struct VerifyReq {
    pub file_hash: String,
}

#[derive(Serialize)]
pub struct VerifyResp {
    pub tx_hash: String,
    pub block_number: u64,
    pub explorer_url: String,
}

#[derive(Deserialize)]
pub struct CheckVerifyQuery {
    pub file_hash: String,
}

#[derive(Serialize)]
pub struct CheckVerifyResp {
    pub verified: bool,
    pub document: Option<Document>,
    pub tx_hash: Option<String>,
    pub block_number: Option<u64>,
}

pub fn router() -> Router {
    Router::new()
        .route("/submit", post(submit))
        .route("/check", post(check_verification))
}

async fn submit(
    Extension(db): Extension<PgPool>,
    Extension(config): Extension<Config>,
    Json(req): Json<VerifyReq>,
) -> Result<impl IntoResponse, AppError> {
    // Find the document by file_hash
    let document = sqlx::query_as::<_, Document>(
        "SELECT id, user_id, file_name, file_hash, document_type, verified, created_at FROM documents WHERE file_hash = $1"
    )
    .bind(&req.file_hash)
    .fetch_optional(&db)
    .await?;

    let doc_id = document
        .map(|doc| doc.id)
        .ok_or_else(|| AppError::NotFound("Document not found".into()))?;

    // Submit to blockchain
    let res = blockchain::submit_proof(
        req.file_hash,
        config.blockchain.node_url.clone(),
        config.blockchain.signer_seed.clone(),
    )
    .await?;

    // Update document as verified
    sqlx::query(
        "UPDATE documents SET verified = true, tx_hash = $1, block_number = $2 WHERE id = $3",
    )
    .bind(&res.tx_hash)
    .bind(res.block_number as i64)
    .bind(doc_id)
    .execute(&db)
    .await?;

    Ok(Json(VerifyResp {
        tx_hash: res.tx_hash,
        block_number: res.block_number,
        explorer_url: res.explorer_url,
    }))
}

async fn check_verification(
    Extension(db): Extension<PgPool>,
    Json(req): Json<CheckVerifyQuery>,
) -> Result<impl IntoResponse, AppError> {
    let document = sqlx::query_as::<_, Document>(
        "SELECT id, user_id, file_name, file_hash, document_type, verified, created_at FROM documents WHERE file_hash = $1"
    )
    .bind(&req.file_hash)
    .fetch_optional(&db)
    .await?;

    if let Some(doc) = document {
        let tx_hash = doc.tx_hash.clone();
        let block_number = doc.block_number.map(|n| n as u64);

        Ok(Json(CheckVerifyResp {
            verified: doc.verified,
            document: Some(doc),
            tx_hash,
            block_number,
        }))
    } else {
        Ok(Json(CheckVerifyResp {
            verified: false,
            document: None,
            tx_hash: None,
            block_number: None,
        }))
    }
}
