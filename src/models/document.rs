use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Serialize, Deserialize, FromRow, Debug)]
pub struct Document {
    pub id: Uuid,
    pub user_id: Uuid,
    pub file_name: String,
    pub file_hash: String,
    pub document_type: String,
    pub verified: bool,
    pub created_at: DateTime<Utc>,
    #[sqlx(default)]
    pub tx_hash: Option<String>,
    #[sqlx(default)]
    pub block_number: Option<i64>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy)]
pub enum DocumentType {
    #[serde(rename = "passport")]
    Passport,
    #[serde(rename = "driver_license")]
    DriverLicense,
    #[serde(rename = "national_id")]
    NationalID,
    #[serde(rename = "other")]
    Other,
}

impl ToString for DocumentType {
    fn to_string(&self) -> String {
        match self {
            DocumentType::Passport => "passport".to_string(),
            DocumentType::DriverLicense => "driver_license".to_string(),
            DocumentType::NationalID => "national_id".to_string(),
            DocumentType::Other => "other".to_string(),
        }
    }
}
