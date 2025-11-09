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
    /// Can be either a file hash or transaction hash
    pub query: String,
}

#[derive(Serialize)]
pub struct CheckVerifyResp {
    pub verified: bool,
    pub document: Option<Document>,
    pub transaction: Option<TransactionDetails>,
    pub query_type: String, // "file_hash" or "tx_hash"
}

#[derive(Serialize)]
pub struct TransactionDetails {
    pub tx_hash: String,
    pub block_number: u64,
    pub explorer_url: String,
    pub pallet: String,
    pub method: String,
    pub status: String, // "success" or "failed"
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
    Extension(config): Extension<Config>,
    Json(req): Json<CheckVerifyQuery>,
) -> Result<impl IntoResponse, AppError> {
    let query = req.query.trim();

    // Determine if it's a transaction hash (starts with 0x and is 66 chars) or file hash
    let is_tx_hash = query.starts_with("0x") && query.len() == 66;

    if is_tx_hash {
        // Query by transaction hash - search database for matching tx_hash
        let document = sqlx::query_as::<_, Document>(
            "SELECT id, user_id, file_name, file_hash, document_type, verified, created_at, tx_hash, block_number FROM documents WHERE tx_hash = $1"
        )
        .bind(query)
        .fetch_optional(&db)
        .await?;

        if let Some(doc) = document {
            let block_number = doc.block_number.map(|n| n as u64);
            let explorer_url = block_number
                .map(|block| crate::utils::get_explorer_url(&config.blockchain.node_url, block));

            let transaction =
                if let (Some(block_num), Some(explorer)) = (block_number, explorer_url) {
                    Some(TransactionDetails {
                        tx_hash: query.to_string(),
                        block_number: block_num,
                        explorer_url: explorer,
                        pallet: "System".to_string(),
                        method: "remark".to_string(),
                        status: if doc.verified {
                            "success".to_string()
                        } else {
                            "pending".to_string()
                        },
                    })
                } else {
                    None
                };

            Ok(Json(CheckVerifyResp {
                verified: doc.verified,
                document: Some(doc),
                transaction,
                query_type: "tx_hash".into(),
            }))
        } else {
            // Transaction hash not found in database
            Ok(Json(CheckVerifyResp {
                verified: false,
                document: None,
                transaction: None,
                query_type: "tx_hash".into(),
            }))
        }
    } else {
        // Query by file hash
        let document = sqlx::query_as::<_, Document>(
            "SELECT id, user_id, file_name, file_hash, document_type, verified, created_at, tx_hash, block_number FROM documents WHERE file_hash = $1"
        )
        .bind(query)
        .fetch_optional(&db)
        .await?;

        if let Some(doc) = document {
            let tx_hash = doc.tx_hash.clone();
            let block_number = doc.block_number.map(|n| n as u64);
            let explorer_url = block_number
                .map(|block| crate::utils::get_explorer_url(&config.blockchain.node_url, block));

            let transaction = if let (Some(tx), Some(block_num), Some(explorer)) =
                (tx_hash, block_number, explorer_url)
            {
                Some(TransactionDetails {
                    tx_hash: tx,
                    block_number: block_num,
                    explorer_url: explorer,
                    pallet: "System".to_string(),
                    method: "remark".to_string(),
                    status: if doc.verified {
                        "success".to_string()
                    } else {
                        "pending".to_string()
                    },
                })
            } else {
                None
            };

            Ok(Json(CheckVerifyResp {
                verified: doc.verified,
                document: Some(doc),
                transaction,
                query_type: "file_hash".into(),
            }))
        } else {
            Ok(Json(CheckVerifyResp {
                verified: false,
                document: None,
                transaction: None,
                query_type: "file_hash".into(),
            }))
        }
    }
}
