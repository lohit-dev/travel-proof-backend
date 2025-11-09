use crate::services::blockchain;
use axum::{Json, Router, routing::post};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
pub struct VerifyReq {
    pub file_hash: String,
}

#[derive(Serialize)]
pub struct VerifyResp {
    pub tx_hash: String,
    pub block_number: u64,
}

pub fn router() -> Router {
    Router::new().route("/submit", post(submit))
}

async fn submit(Json(req): Json<VerifyReq>) -> Json<VerifyResp> {
    let res = blockchain::submit_proof(req.file_hash).await;
    Json(VerifyResp {
        tx_hash: res.tx_hash,
        block_number: res.block_number,
    })
}
