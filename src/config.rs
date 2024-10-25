use serde::{Deserialize, Serialize};
use alloy::primitives::{U256, Address};
use std::fs;

#[derive(Serialize, Deserialize, Debug)]
pub struct Network {
	enabled: bool,
    id: U256,
    bio: String,
    url: String,
    stake_amount: U256,
    seckey: String,
    verifier_contract: Address,
    data_node_contract: Address,
    verifier_node_contract: Address,
    service_timeout: u32,
    scan_block_interval: u32,
    concurrent_nr: u32,
    network_name: String,
    http_api_end: String,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct Config {
    networks: Vec<Network>,
}

pub fn load_config() -> Result<Config, Box<dyn std::error::Error>> {
    let data = fs::read_to_string("./config.json")?;
    let config: Config = serde_json::from_str(&data)?;

    Ok(config)
}

