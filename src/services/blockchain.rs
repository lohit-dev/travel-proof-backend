use crate::error::AppError;
use crate::utils::get_explorer_url;
use serde::Serialize;
use sp_core::crypto::Ss58Codec;
use std::str::FromStr;
use subxt::{OnlineClient, PolkadotConfig};
use subxt_signer::{SecretUri, sr25519};

#[derive(Serialize)]
pub struct BlockchainResp {
    pub tx_hash: String,
    pub block_number: u64,
    pub explorer_url: String,
}

fn create_keypair(seed: &str) -> Result<(sr25519::Keypair, String), AppError> {
    let pair = if seed.starts_with("//") {
        match seed {
            "//Alice" => sr25519::dev::alice(),
            "//Bob" => sr25519::dev::bob(),
            "//Charlie" => sr25519::dev::charlie(),
            "//Dave" => sr25519::dev::dave(),
            "//Eve" => sr25519::dev::eve(),
            "//Ferdie" => sr25519::dev::ferdie(),
            _ => {
                return Err(AppError::Blockchain(format!(
                    "Unknown derivation path: {}",
                    seed
                )));
            }
        }
    } else {
        // Try SecretUri (works for mnemonic phrases and hex seeds)
        let secret_uri = SecretUri::from_str(seed)
            .map_err(|e| AppError::Blockchain(format!("Invalid seed format: {}", e)))?;
        sr25519::Keypair::from_uri(&secret_uri)
            .map_err(|e| AppError::Blockchain(format!("Failed to create keypair: {}", e)))?
    };

    let public_key = pair.public_key();
    let account_id = sp_core::crypto::AccountId32::from(public_key.0);
    let address = account_id.to_ss58check();
    Ok((pair, address))
}

pub async fn submit_proof(
    file_hash: String,
    node_url: String,
    signer_seed: Option<String>,
) -> Result<BlockchainResp, AppError> {
    let api = OnlineClient::<PolkadotConfig>::from_url(&node_url)
        .await
        .map_err(|e| AppError::Blockchain(format!("Failed to connect: {}", e)))?;

    let (keypair, account_address) = if let Some(seed) = signer_seed {
        create_keypair(&seed)?
    } else {
        let alice = sr25519::dev::alice();
        let public_key = alice.public_key();
        let account_id = sp_core::crypto::AccountId32::from(public_key.0);
        let address = account_id.to_ss58check();
        (alice, address)
    };

    println!("🔗 Connected to: {}", node_url);
    println!("   Using account: {}", account_address);

    let remark_call = subxt::dynamic::tx(
        "System",
        "remark",
        vec![subxt::dynamic::Value::from_bytes(
            file_hash.as_bytes().to_vec(),
        )],
    );

    let tx_progress = api
        .tx()
        .sign_and_submit_then_watch_default(&remark_call, &keypair)
        .await
        .map_err(|e| {
            AppError::Blockchain(format!(
                "Failed to submit. Check balance for {}: {}",
                account_address, e
            ))
        })?;

    let tx_event = tx_progress
        .wait_for_finalized_success()
        .await
        .map_err(|e| AppError::Blockchain(format!("Transaction failed: {}", e)))?;

    let block_number: u64 = api
        .blocks()
        .at_latest()
        .await
        .map_err(|e| AppError::Blockchain(format!("Failed to get block: {}", e)))?
        .number()
        .into();

    let tx_hash = format!("0x{:x}", tx_event.extrinsic_hash());
    let explorer_url = get_explorer_url(&node_url, block_number);

    println!("✅ Submitted {} at block {}", file_hash, block_number);
    println!("   TX: {}", tx_hash);

    Ok(BlockchainResp {
        tx_hash,
        block_number: block_number.into(),
        explorer_url,
    })
}
