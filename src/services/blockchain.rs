use crate::error::AppError;
use crate::utils::get_explorer_url;
use bip39::{Language, Mnemonic};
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

/// Create keypair from seed phrase, derivation path, or hex seed
fn create_keypair(seed: &str) -> Result<(sr25519::Keypair, String), AppError> {
    let pair = if seed.starts_with("//") {
        // Derivation path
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
    } else if seed.split_whitespace().count() >= 12 {
        // Mnemonic phrase
        create_keypair_from_mnemonic(seed)?
    } else {
        // Hex seed
        create_keypair_from_hex(seed)?
    };

    let public_key = pair.public_key();
    let account_id = sp_core::crypto::AccountId32::from(public_key.0);
    let address = account_id.to_ss58check();
    Ok((pair, address))
}

fn create_keypair_from_mnemonic(seed: &str) -> Result<sr25519::Keypair, AppError> {
    // Try SecretUri first
    if let Ok(uri) = SecretUri::from_str(seed) {
        if let Ok(pair) = sr25519::Keypair::from_uri(&uri) {
            return Ok(pair);
        }
    }

    // Fallback: Parse with bip39
    let mnemonic = Mnemonic::parse_in(Language::English, seed)
        .map_err(|e| AppError::Blockchain(format!("Invalid mnemonic: {}", e)))?;

    let seed_bytes = mnemonic.to_seed("");
    let seed_array: [u8; 32] = seed_bytes[..32]
        .try_into()
        .map_err(|_| AppError::Blockchain("Failed to extract seed".into()))?;

    let seed_hex = hex::encode(&seed_array);
    let uri = format!("0x{}", seed_hex);
    let secret_uri = SecretUri::from_str(&uri)
        .map_err(|e| AppError::Blockchain(format!("Failed to create SecretUri: {}", e)))?;

    sr25519::Keypair::from_uri(&secret_uri)
        .map_err(|e| AppError::Blockchain(format!("Failed to create keypair: {}", e)))
}

fn create_keypair_from_hex(seed: &str) -> Result<sr25519::Keypair, AppError> {
    let seed_str = seed.strip_prefix("0x").unwrap_or(seed);
    let seed_bytes = hex::decode(seed_str)
        .map_err(|e| AppError::Blockchain(format!("Invalid hex seed: {}", e)))?;

    if seed_bytes.len() != 32 {
        return Err(AppError::Blockchain(
            "Seed must be 32 bytes (64 hex chars)".into(),
        ));
    }

    let seed_array: [u8; 32] = seed_bytes
        .try_into()
        .map_err(|_| AppError::Blockchain("Failed to convert seed".into()))?;

    let seed_hex = hex::encode(&seed_array);
    let uri = format!("0x{}", seed_hex);
    let secret_uri = SecretUri::from_str(&uri)
        .map_err(|e| AppError::Blockchain(format!("Failed to create SecretUri: {}", e)))?;

    sr25519::Keypair::from_uri(&secret_uri)
        .map_err(|e| AppError::Blockchain(format!("Failed to create keypair: {}", e)))
}

pub async fn submit_proof(
    file_hash: String,
    node_url: String,
    signer_seed: Option<String>,
) -> Result<BlockchainResp, AppError> {
    submit_proof_internal(file_hash, node_url, signer_seed).await
}

async fn submit_proof_internal(
    file_hash: String,
    node_url: String,
    signer_seed: Option<String>,
) -> Result<BlockchainResp, AppError> {
    let api = OnlineClient::<PolkadotConfig>::from_url(&node_url)
        .await
        .map_err(|e| AppError::Blockchain(format!("Failed to connect to blockchain: {}", e)))?;

    // Create keypair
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

    // Create remark extrinsic
    let remark_call = subxt::dynamic::tx(
        "System",
        "remark",
        vec![subxt::dynamic::Value::from_bytes(
            file_hash.as_bytes().to_vec(),
        )],
    );

    // Submit transaction
    let tx_progress = api
        .tx()
        .sign_and_submit_then_watch_default(&remark_call, &keypair)
        .await
        .map_err(|e| {
            AppError::Blockchain(format!(
                "Failed to submit transaction. Check account balance for {}: {}",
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
        .map_err(|e| AppError::Blockchain(format!("Failed to get latest block: {}", e)))?
        .number()
        .into();

    let tx_hash = format!("0x{:x}", tx_event.extrinsic_hash());
    let explorer_url = get_explorer_url(&node_url, block_number);

    println!("✅ Submitted hash {} at block {}", file_hash, block_number);
    println!("   Transaction: {}", tx_hash);
    println!("   Explorer: {}", explorer_url);

    Ok(BlockchainResp {
        tx_hash,
        block_number: block_number.into(),
        explorer_url,
    })
}
