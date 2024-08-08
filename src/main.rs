mod chain;
mod node;
mod s3;
mod services;

use alloy::primitives::U256;
use anyhow::{anyhow, Result};
use chain::{node::ServiceNodeCall, service::ServiceCall, utils, verify::VerifyCon};
use node::Node;
use std::env;
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<()> {
    let chain_http_api_end = env::var("CHAIN_HTTP_API_END").unwrap();
    let chain_ws_api_end = env::var("CHAIN_WS_API_END").unwrap();
    let service_timeout_str = env::var("SERVICE_TIMEOUT").unwrap();
    let service_timeout = service_timeout_str.parse::<u64>().unwrap();
    let verify_contract_addr = env::var("VERIFY_CONTRACT_ADDR").unwrap();
    let verifier_node_contract_addr = env::var("VERIFIER_NODE_CONTRACT_ADDR").unwrap();
    let seckey = env::var("PRIVATE_KEY").unwrap();
    let ver_id_str = env::var("VERIFIER_ID").unwrap();
    let name = env::var("VERIFIER_NAME").unwrap();
    let bio = env::var("VERIFIER_BIO").unwrap();
    let url = env::var("VERIFIER_URL").unwrap();
    let staking_amount_str = env::var("VERIFIER_STAKING_AMOUNT").unwrap();
    let staking_amount = U256::from(staking_amount_str.parse::<u128>().unwrap());

    let fp = utils::create_http_provider(seckey.clone(), chain_http_api_end.as_str());
    let wp = utils::create_ws_provider(chain_ws_api_end).await;
    let service_call = ServiceCall::new(fp.clone());
    let service_node_call = ServiceNodeCall::new(fp.clone());
    let verify_con = VerifyCon::new(verify_contract_addr.as_str(), fp);

    let ver_id = if ver_id_str == "".to_owned() {
        utils::register_verifier_node(
            service_node_call.clone(),
            verifier_node_contract_addr,
            name,
            bio,
            url,
            staking_amount,
        )
        .await
    } else {
        let (valid, w_ver_id) = utils::verify_verifier_id(
            ver_id_str,
            seckey,
            service_node_call.clone(),
            verifier_node_contract_addr,
        )
        .await;
        if !valid {
            return Err(anyhow!("verifier node id not valid"));
        }
        w_ver_id.unwrap()
    };

    let verifier_node = Arc::new(Node::new(
        ver_id,
        verify_con,
        service_call,
        service_node_call,
        wp,
        service_timeout,
    ));

    _ = verifier_node.run().await?;

    Ok(())
}
