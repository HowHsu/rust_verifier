mod chain;
mod node;
mod s3;
mod services;

use anyhow::Result;
use chain::verify::VerifyCon;
use node::Node;
use std::env;
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<()> {
    let chain_http_api_end = env::var("CHAIN_HTTP_API_END").unwrap();
    let chain_ws_api_end = env::var("CHAIN_WS_API_END").unwrap();
    let verify_contract_addr = env::var("VERIFY_CONTRACT_ADDR").unwrap();
    let verify_con = VerifyCon::new(
        chain_http_api_end.as_str(),
        chain_ws_api_end.as_str(),
        verify_contract_addr.as_str(),
    );
    let verifier_node = Arc::new(Node::new(verify_con, chain_ws_api_end));

    _ = verifier_node.run().await?;

    Ok(())
}
