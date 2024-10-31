use alloy::primitives::{Address, U256};
use serde::{Deserialize, Serialize};
use std::fs;

#[derive(Serialize, Deserialize, Debug)]
pub struct Network {
    pub enabled: bool,
    pub verifier_id: String,
    pub verifier_name: String,
    pub verifier_bio: String,
    pub verifier_url: String,
    pub verifier_stake_amount: U256,
    pub verifier_seckey: String,
    pub verifier_contract: Address,
    pub data_node_contract: Address,
    pub verifier_node_contract: Address,
    pub service_timeout: u64,
    pub scan_block_interval: u64,
    pub concurrent_nr: usize,
    pub network_name: String,
    pub http_api_end: String,
    pub aggregation: bool,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct Config {
    pub networks: Vec<Network>,
}

pub fn load_config() -> Result<Config, Box<dyn std::error::Error>> {
    let data = fs::read_to_string("./config.json")?;
    let config: Config = serde_json::from_str(&data)?;

    Ok(config)
}
