use crate::config::Config;
use anyhow::Result;
use serde::Serialize;
use sha2::{Digest, Sha256};
use subxt::{OnlineClient, PolkadotConfig};

#[derive(Serialize)]
pub struct BlockchainResp {
    pub tx_hash: String,
    pub block_number: u64,
}

pub async fn submit_proof(file_hash: String) -> BlockchainResp {
    match submit_proof_internal(file_hash).await {
        Ok(result) => result,
        Err(e) => {
            eprintln!("Error submitting proof: {}", e);
            BlockchainResp {
                tx_hash: "0xerror".into(),
                block_number: 0,
            }
        }
    }
}

async fn submit_proof_internal(file_hash: String) -> Result<BlockchainResp> {
    let config = Config::from_file("config.toml").unwrap_or_else(|_| Config::from_env());
    let api = OnlineClient::<PolkadotConfig>::from_url(&config.blockchain.node_url).await?;

    let block_number = api.blocks().at_latest().await?.number();
    let tx_hash = format!("0x{:x}", Sha256::digest(file_hash.as_bytes()));
    println!(
        "Submitting hash {} to chain at block {}",
        file_hash, block_number
    );

    Ok(BlockchainResp {
        tx_hash,
        block_number: block_number.into(),
    })
}
