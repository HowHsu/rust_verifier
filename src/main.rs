mod chain;
mod node;
mod s3_minio;
mod verifier;

use anyhow::Result;
use chain::{inference::InferenceCon, verifier::VerifierCon};
use node::Node;

//static CHAIN_WS_API_END: &str = "wss://mainnet.infura.io/ws/v3/250605a02ea74576bb2ab22f863a0ff8";
static CHAIN_WS_API_END: &str = "ws://34.124.144.235:9944";
static CHAIN_HTTP_API_END: &str = "http://34.124.144.235:9944";

#[tokio::main]
async fn main() -> Result<()> {
    let verifier_con = VerifierCon::new(CHAIN_HTTP_API_END, CHAIN_WS_API_END, "");
    let inference_con = InferenceCon::new(CHAIN_HTTP_API_END, CHAIN_WS_API_END, "");
    let verifier_node = Node::new(verifier_con, inference_con);

    _ = verifier_node.run().await?;

    Ok(())
}
