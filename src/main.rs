mod chain;
mod node;
mod s3;
mod services;

use alloy::primitives::U256;
use chain::{node::ServiceNodeCall, service::ServiceCall, utils, verify::VerifyCon};
use env_logger;
use log::*;
use node::Node;
use std::env;
use std::sync::Arc;

#[tokio::main]
async fn main() {
    env_logger::init();

    let chain_http_api_end = env::var("AIZEL_CHAIN_HTTP_API_END").unwrap();
    let chain_ws_api_end = env::var("AIZEL_CHAIN_WS_API_END").unwrap();
    let service_timeout_str = env::var("AIZEL_SERVICE_TIMEOUT").unwrap();
    let service_timeout = service_timeout_str.parse::<u64>().unwrap();
    let scan_block_interval_str = env::var("AIZEL_SCAN_BLOCK_INTERVAL").unwrap();
    let scan_block_interval = scan_block_interval_str.parse::<u64>().unwrap();
    let verify_contract_addr = env::var("AIZEL_VERIFY_CONTRACT_ADDR").unwrap();
    let verifier_node_contract_addr = env::var("AIZEL_VERIFIER_NODE_CONTRACT_ADDR").unwrap();
    let data_node_contract_addr = env::var("AIZEL_DATA_NODE_CONTRACT_ADDR").unwrap();
    let seckey = env::var("AIZEL_PRIVATE_KEY").unwrap();
    let ver_id_str = env::var("AIZEL_VERIFIER_ID").unwrap();
    let name = env::var("AIZEL_VERIFIER_NAME").unwrap();
    let bio = env::var("AIZEL_VERIFIER_BIO").unwrap();
    let url = env::var("AIZEL_VERIFIER_URL").unwrap();
    let staking_amount_str = env::var("AIZEL_VERIFIER_STAKING_AMOUNT").unwrap();
    let staking_amount = U256::from(staking_amount_str.parse::<u128>().unwrap());

    let concurrent_nr_str = env::var("AIZEL_VERIFIER_CONCURRENT_NR").unwrap();
    let concurrent_nr = concurrent_nr_str.parse::<usize>().unwrap();

    info!("blockchain http api end: {}", chain_http_api_end);
    info!("blockchain websocket api end: {}", chain_ws_api_end);
    info!("service timeout: {}", service_timeout);
    info!("contract addresses:");
    info!("\tverify contract address: {}", verify_contract_addr);
    info!(
        "\tverifier node contract address: {}",
        verifier_node_contract_addr
    );
    info!(
        "verifier id: {}, name: {}, bio: {}, url: {}, staking amount: {}",
        ver_id_str, name, bio, url, staking_amount
    );
    info!("seckey: {}", seckey);

    info!("concurrent number is: {}", concurrent_nr);

    let fp = utils::create_http_provider(seckey.clone(), chain_http_api_end.as_str());
    let wp = utils::create_ws_provider(chain_ws_api_end).await;
    let service_call = ServiceCall::new(fp.clone());
    let service_node_call = ServiceNodeCall::new(fp.clone());
    let verify_con = VerifyCon::new(verify_contract_addr.as_str(), fp.clone());

    let ver_id = if ver_id_str == "".to_owned() {
        info!("verifier id is not provided, start registering this node!");
        match utils::register_verifier_node(
            service_node_call.clone(),
            verifier_node_contract_addr,
            name,
            bio,
            url,
            staking_amount,
        )
        .await
        {
            Ok(id) => id,
            Err(e) => {
                error!("register verifier node error: {}", e);
                return;
            }
        }
    } else {
        info!("verifier id is provided, start verifying it!");
        let (valid, w_ver_id) = utils::verify_verifier_id(
            ver_id_str,
            seckey,
            service_node_call.clone(),
            verifier_node_contract_addr.clone(),
        )
        .await;
        if !valid {
            error!("verifier id is invalid");
            return;
        }

        let ver_id = w_ver_id.unwrap();
        let active = service_node_call
            .is_active(verifier_node_contract_addr.parse().unwrap(), ver_id)
            .await;
        if !active {
            error!("inactive node!");
            return;
        }

        ver_id
    };

    info!("verifier id is: {}", ver_id);
    let verifier_node = Arc::new(Node::new(
        ver_id,
        verify_con,
        service_call,
        service_node_call,
        fp,
        wp,
        service_timeout,
        scan_block_interval,
        data_node_contract_addr,
        concurrent_nr,
    ));

    match verifier_node.run().await {
        Ok(()) => {
            info!("exiting...")
        }
        Err(e) => {
            error!("error quiting: {}", e);
        }
    }

    return;
}
