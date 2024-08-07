mod chain;
mod node;
mod s3;
mod services;

use anyhow::Result;
use chain::verify::VerifyCon;
use node::Node;
use std::env;
use std::sync::Arc;

static CHAIN_WS_API_END: &str = "wss://sepolia.infura.io/ws/v3/250605a02ea74576bb2ab22f863a0ff8";
static CHAIN_HTTP_API_END: &str = "https://sepolia.infura.io/v3/250605a02ea74576bb2ab22f863a0ff8";
//static CHAIN_WS_API_END: &str = "ws://34.124.144.235:9944";
//static CHAIN_HTTP_API_END: &str = "http://34.124.144.235:9944";

#[tokio::main]
async fn main() -> Result<()> {
    let verify_contract_addr = env::var("VERIFY_CONTRACT_ADDR").unwrap();
    let verify_con = VerifyCon::new(
        CHAIN_HTTP_API_END,
        CHAIN_WS_API_END,
        verify_contract_addr.as_str(),
    );
    let verifier_node = Arc::new(Node::new(verify_con, CHAIN_WS_API_END.to_owned()));

    _ = verifier_node.run().await?;

    Ok(())
}
