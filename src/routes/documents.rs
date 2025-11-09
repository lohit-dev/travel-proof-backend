use crate::models::document::DocumentType;
use axum::{Extension, Json, Router, routing::post};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;
#[derive(Deserialize)]
pub struct UploadReq {
    pub file_name: String,
    pub file_hash: String,
    pub document_type: DocumentType,
}

#[derive(Serialize)]
pub struct UploadResp {
    pub id: Uuid,
    pub status: String,
}

pub fn router() -> Router {
    Router::new().route("/upload", post(upload))
}

async fn upload(Extension(_db): Extension<PgPool>, Json(req): Json<UploadReq>) -> Json<UploadResp> {
    Json(UploadResp {
        id: Uuid::new_v4(),
        status: format!("Hash {} accepted", req.file_hash),
    })
}
