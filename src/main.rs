mod chain;
mod node;
use anyhow::Result;
use chain::ChainRpc;
use node::Node;

static CHAIN_WS_API_END: &str = "wss://mainnet.infura.io/ws/v3/250605a02ea74576bb2ab22f863a0ff8";

#[tokio::main]
async fn main() -> Result<()> {
    let chain_rpc = ChainRpc::new(CHAIN_WS_API_END);
    let verifier_node = Node::new(chain_rpc);

    _ = verifier_node.run().await?;

    Ok(())
}
