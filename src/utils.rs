/// Generate explorer URL using Polkadot.js Apps
pub fn get_explorer_url(node_url: &str, block_number: u64) -> String {
    let encoded_rpc = urlencoding::encode(node_url);
    format!(
        "https://polkadot.js.org/apps/?rpc={}#/explorer/query/{}",
        encoded_rpc, block_number
    )
}
