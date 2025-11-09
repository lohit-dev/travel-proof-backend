use crate::config::Config;
use crate::models::document::{Document, DocumentType};
use axum::{
    Extension, Json, Router,
    extract::{Multipart, Path, Query},
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Row};
use uuid::Uuid;

#[derive(Deserialize)]
pub struct UploadReq {
    pub file_name: String,
    pub file_hash: String,
    pub document_type: DocumentType,
    pub user_address: String,
}

#[derive(Serialize)]
pub struct UploadResp {
    pub id: Uuid,
    pub status: String,
    pub file_hash: String,
}

#[derive(Serialize)]
pub struct DocumentListResp {
    pub documents: Vec<Document>,
}

#[derive(Serialize)]
pub struct DocumentDetailResp {
    pub document: Document,
    pub tx_hash: Option<String>,
    pub block_number: Option<u64>,
    pub explorer_url: Option<String>,
}

#[derive(Deserialize)]
pub struct ListQuery {
    pub user_address: Option<String>,
}

#[derive(Serialize)]
pub struct StatsResp {
    pub total_documents: i64,
    pub verified_documents: i64,
    pub pending_documents: i64,
}

pub fn router() -> Router {
    Router::new()
        .route("/upload", post(upload))
        .route("/upload-file", post(upload_file))
        .route("/", get(list_documents))
        .route("/stats", get(get_stats))
        .route("/{id}", get(get_document))
}

async fn upload(
    Extension(db): Extension<PgPool>,
    Json(req): Json<UploadReq>,
) -> Result<impl IntoResponse, (StatusCode, String)> {
    // Get or create user
    let user = sqlx::query_as::<_, crate::models::user::User>(
        "SELECT id, address, created_at FROM users WHERE address = $1",
    )
    .bind(&req.user_address)
    .fetch_optional(&db)
    .await
    .map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Database error: {}", e),
        )
    })?;

    let user_id = if let Some(user) = user {
        user.id
    } else {
        let new_user_id = Uuid::new_v4();
        let row = sqlx::query(
            "INSERT INTO users (id, address) VALUES ($1, $2) ON CONFLICT (address) DO UPDATE SET address = $2 RETURNING id"
        )
        .bind(new_user_id)
        .bind(&req.user_address)
        .fetch_one(&db)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("Failed to create user: {}", e)))?;
        row.try_get::<Uuid, _>("id").map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Failed to get user id: {}", e),
            )
        })?
    };

    // Insert document
    let doc_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO documents (id, user_id, file_name, file_hash, document_type, verified) VALUES ($1, $2, $3, $4, $5, false)"
    )
    .bind(doc_id)
    .bind(user_id)
    .bind(&req.file_name)
    .bind(&req.file_hash)
    .bind(req.document_type.to_string())
    .execute(&db)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("Failed to insert document: {}", e)))?;

    Ok(Json(UploadResp {
        id: doc_id,
        status: "uploaded".to_string(),
        file_hash: req.file_hash,
    }))
}

async fn upload_file(
    Extension(db): Extension<PgPool>,
    mut multipart: Multipart,
) -> Result<impl IntoResponse, (StatusCode, String)> {
    let mut file_name = String::new();
    let mut file_data = Vec::new();
    let mut document_type = DocumentType::Other;
    let mut user_address = String::new();

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, format!("Multipart error: {}", e)))?
    {
        let name = field.name().unwrap_or("");

        match name {
            "file" => {
                if let Some(name) = field.file_name() {
                    file_name = name.to_string();
                }
                let mut data = Vec::new();
                let bytes = field
                    .bytes()
                    .await
                    .map_err(|e| (StatusCode::BAD_REQUEST, format!("File read error: {}", e)))?;
                bytes.iter().for_each(|b| data.push(*b));
                file_data = data;
            }
            "document_type" => {
                let value = field
                    .text()
                    .await
                    .map_err(|e| (StatusCode::BAD_REQUEST, format!("Field read error: {}", e)))?;
                document_type =
                    serde_json::from_str(&format!("\"{}\"", value)).unwrap_or(DocumentType::Other);
            }
            "user_address" => {
                user_address = field
                    .text()
                    .await
                    .map_err(|e| (StatusCode::BAD_REQUEST, format!("Field read error: {}", e)))?;
            }
            _ => {}
        }
    }

    if file_data.is_empty() || user_address.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            "Missing file or user_address".to_string(),
        ));
    }

    // Generate hash
    let mut hasher = Sha256::new();
    hasher.update(&file_data);
    let file_hash = format!("{:x}", hasher.finalize());

    // Get or create user
    let user = sqlx::query_as::<_, crate::models::user::User>(
        "SELECT id, address, created_at FROM users WHERE address = $1",
    )
    .bind(&user_address)
    .fetch_optional(&db)
    .await
    .map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Database error: {}", e),
        )
    })?;

    let user_id = if let Some(user) = user {
        user.id
    } else {
        let new_user_id = Uuid::new_v4();
        let row = sqlx::query(
            "INSERT INTO users (id, address) VALUES ($1, $2) ON CONFLICT (address) DO UPDATE SET address = $2 RETURNING id"
        )
        .bind(new_user_id)
        .bind(&user_address)
        .fetch_one(&db)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("Failed to create user: {}", e)))?;
        row.try_get::<Uuid, _>("id").map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Failed to get user id: {}", e),
            )
        })?
    };

    // Insert document
    let doc_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO documents (id, user_id, file_name, file_hash, document_type, verified) VALUES ($1, $2, $3, $4, $5, false)"
    )
    .bind(doc_id)
    .bind(user_id)
    .bind(&file_name)
    .bind(&file_hash)
    .bind(document_type.to_string())
    .execute(&db)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("Failed to insert document: {}", e)))?;

    Ok(Json(UploadResp {
        id: doc_id,
        status: "uploaded".to_string(),
        file_hash,
    }))
}

async fn list_documents(
    Extension(db): Extension<PgPool>,
    Query(params): Query<ListQuery>,
) -> Result<impl IntoResponse, (StatusCode, String)> {
    let documents = if let Some(address) = params.user_address {
        // Get user first
        let user = sqlx::query_as::<_, crate::models::user::User>(
            "SELECT id, address, created_at FROM users WHERE address = $1",
        )
        .bind(&address)
        .fetch_optional(&db)
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Database error: {}", e),
            )
        })?;

        if let Some(user) = user {
            sqlx::query_as::<_, Document>(
                "SELECT id, user_id, file_name, file_hash, document_type, verified, created_at, tx_hash, block_number FROM documents WHERE user_id = $1 ORDER BY created_at DESC"
            )
            .bind(user.id)
            .fetch_all(&db)
            .await
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("Database error: {}", e)))?
        } else {
            Vec::new()
        }
    } else {
        sqlx::query_as::<_, Document>(
            "SELECT id, user_id, file_name, file_hash, document_type, verified, created_at, tx_hash, block_number FROM documents ORDER BY created_at DESC LIMIT 100"
        )
        .fetch_all(&db)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("Database error: {}", e)))?
    };

    Ok(Json(DocumentListResp { documents }))
}

async fn get_document(
    Extension(db): Extension<PgPool>,
    Extension(config): Extension<Config>,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, (StatusCode, String)> {
    let document = sqlx::query_as::<_, Document>(
        "SELECT id, user_id, file_name, file_hash, document_type, verified, created_at, tx_hash, block_number FROM documents WHERE id = $1"
    )
    .bind(id)
    .fetch_optional(&db)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("Database error: {}", e)))?
    .ok_or_else(|| (StatusCode::NOT_FOUND, "Document not found".to_string()))?;

    // Use actual tx_hash and block_number from database
    let tx_hash = document.tx_hash.clone();
    let block_number = document.block_number.map(|n| n as u64);

    // Generate explorer URL if we have block_number
    let node_url = config.blockchain.node_url.clone();
    let explorer_url = block_number.map(|block| crate::utils::get_explorer_url(&node_url, block));

    Ok(Json(DocumentDetailResp {
        document,
        tx_hash,
        block_number,
        explorer_url,
    }))
}

async fn get_stats(
    Extension(db): Extension<PgPool>,
    Query(params): Query<ListQuery>,
) -> Result<impl IntoResponse, (StatusCode, String)> {
    let (total, verified, pending) = if let Some(address) = params.user_address {
        let user = sqlx::query_as::<_, crate::models::user::User>(
            "SELECT id, address, created_at FROM users WHERE address = $1",
        )
        .bind(&address)
        .fetch_optional(&db)
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Database error: {}", e),
            )
        })?;

        if let Some(user) = user {
            let total: Option<i64> =
                sqlx::query_scalar("SELECT COUNT(*) FROM documents WHERE user_id = $1")
                    .bind(user.id)
                    .fetch_one(&db)
                    .await
                    .map_err(|e| {
                        (
                            StatusCode::INTERNAL_SERVER_ERROR,
                            format!("Database error: {}", e),
                        )
                    })?;
            let total = total.unwrap_or(0);

            let verified: Option<i64> = sqlx::query_scalar(
                "SELECT COUNT(*) FROM documents WHERE user_id = $1 AND verified = true",
            )
            .bind(user.id)
            .fetch_one(&db)
            .await
            .map_err(|e| {
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("Database error: {}", e),
                )
            })?;
            let verified = verified.unwrap_or(0);

            let pending = total - verified;
            (total, verified, pending)
        } else {
            (0, 0, 0)
        }
    } else {
        let total: Option<i64> = sqlx::query_scalar("SELECT COUNT(*) FROM documents")
            .fetch_one(&db)
            .await
            .map_err(|e| {
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("Database error: {}", e),
                )
            })?;
        let total = total.unwrap_or(0);

        let verified: Option<i64> =
            sqlx::query_scalar("SELECT COUNT(*) FROM documents WHERE verified = true")
                .fetch_one(&db)
                .await
                .map_err(|e| {
                    (
                        StatusCode::INTERNAL_SERVER_ERROR,
                        format!("Database error: {}", e),
                    )
                })?;
        let verified = verified.unwrap_or(0);

        let pending = total - verified;
        (total, verified, pending)
    };

    Ok(Json(StatsResp {
        total_documents: total,
        verified_documents: verified,
        pending_documents: pending,
    }))
}
