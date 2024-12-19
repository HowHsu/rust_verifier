mod chain;
mod config;
mod node;
mod s3;
mod services;
mod vote;

use alloy::signers::local::PrivateKeySigner;
use chain::{node::ServiceNodeCall, service::ServiceCall, utils, verify::VerifierCon};
use config::Network;
use env_logger;
use log::*;
use node::Node;
use std::sync::Arc;
use std::thread;
use tokio::runtime::Runtime;

async fn network_handler(net: Network) {
    let chain_http_api_end = net.http_api_end;
    let service_timeout = net.service_timeout;
    let scan_block_interval = net.scan_block_interval;
    let verifier_contract = net.verifier_contract;
    let verifier_node_contract = net.verifier_node_contract;
    let data_node_contract = net.data_node_contract;
    let seckey = net.verifier_seckey;
    let verifier_id_str = net.verifier_id;
    let name = net.verifier_name;
    let bio = net.verifier_bio;
    let url = net.verifier_url;
    let staking_amount = net.verifier_stake_amount;
    let concurrent_nr = net.concurrent_nr;
    let aggregation = net.aggregation;
    let signer: PrivateKeySigner = seckey.parse().unwrap();

    info!("blockchain http api end: {}", chain_http_api_end);
    info!("service timeout: {}", service_timeout);
    info!("contract addresses:");
    info!("\tverify contract address: {}", verifier_contract);
    info!(
        "\tverifier node contract address: {}",
        verifier_node_contract
    );
    info!(
        "verifier id: {}, name: {}, bio: {}, url: {}, staking amount: {}",
        verifier_id_str, name, bio, url, staking_amount
    );
    info!("seckey: {}", seckey);

    info!("concurrent number is: {}", concurrent_nr);
    info!("aggregation status: {}", aggregation);

    let fp = utils::create_http_provider(seckey.clone(), chain_http_api_end.as_str());
    let service_call = ServiceCall::new(fp.clone());
    let service_node_call = ServiceNodeCall::new(fp.clone());
    let verify_con = VerifierCon::new(verifier_contract, fp.clone());

    let verifier_id = if verifier_id_str == "".to_owned() {
        info!("verifier id is not provided, start registering this node!");
        match utils::register_verifier_node(
            service_node_call.clone(),
            verifier_node_contract,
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
        let (valid, w_verifier_id) = utils::verify_verifier_id(
            verifier_id_str,
            seckey,
            service_node_call.clone(),
            verifier_node_contract.clone(),
        )
        .await;
        if !valid {
            error!("verifier id is invalid");
            return;
        }

        let verifier_id = w_verifier_id.unwrap();
        let active = service_node_call
            .is_active(verifier_node_contract, verifier_id)
            .await;
        if !active {
            error!("inactive node!");
            return;
        }

        verifier_id
    };

    info!("verifier id is: {}", verifier_id);
    let verifier_node = Arc::new(
        Node::new(
            verifier_id,
            verify_con,
            service_call,
            service_node_call,
            fp,
            service_timeout,
            scan_block_interval,
            data_node_contract,
            concurrent_nr,
            aggregation,
            signer,
        )
        .await,
    );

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

fn main() {
    env_logger::init();

    let mut handles = vec![];

    let networks = match config::load_config() {
        Ok(config) => config.networks,
        Err(e) => {
            error!("load config error: {}", e);
            return;
        }
    };

    for network in networks {
        if network.enabled == false {
            continue;
        }
        let handle = thread::spawn(move || {
            let rt = Runtime::new().expect("Failed to create runtime");
            rt.block_on(async move {
                network_handler(network).await;
            });
        });
        handles.push(handle);
    }

    // Wait for all threads to complete
    for handle in handles {
        handle.join().unwrap();
    }

    return;
}
