mod chain;
mod node;
mod s3;
mod services;

use crate::chain::node::ServiceNodeCall;
use alloy::{primitives::U256, signers::local::PrivateKeySigner};
use anyhow::{anyhow, Result};
use chain::verify::VerifyCon;
use node::Node;
use std::env;
use std::sync::Arc;

async fn register_verifier_node() {}

#[tokio::main]
async fn main() -> Result<()> {
    let chain_http_api_end = env::var("CHAIN_HTTP_API_END").unwrap();
    let chain_ws_api_end = env::var("CHAIN_WS_API_END").unwrap();
    let verify_contract_addr = env::var("VERIFY_CONTRACT_ADDR").unwrap();
    let verifier_node_contract_addr = env::var("VERIFIER_NODE_CONTRACT_ADDR").unwrap();
    let seckey = env::var("PRIVATE_KEY").unwrap();
    let ver_id_str = env::var("VERIFIER_ID").unwrap();
    if ver_id_str == "".to_owned() {
        register_verifier_node();
    } else {
        let verifier_id = U256::from(ver_id_str.parse::<u128>().unwrap());
        let signer: PrivateKeySigner = seckey.parse().unwrap();
        let owner_addr = signer.address();
        let addr_valid = ServiceNodeCall::new()
            .is_nodeid_valid(
                verifier_node_contract_addr.parse().unwrap(),
                verifier_id,
                owner_addr,
            )
            .await;

        if !addr_valid {
            println!("invalid verifier id");
            return Err(anyhow!("invalid verifier id"));
        }
    }

    let verify_con = VerifyCon::new(
        chain_http_api_end.as_str(),
        chain_ws_api_end.as_str(),
        verify_contract_addr.as_str(),
    );
    let verifier_node = Arc::new(Node::new(verify_con, chain_ws_api_end));

    _ = verifier_node.run().await?;

    Ok(())
}
