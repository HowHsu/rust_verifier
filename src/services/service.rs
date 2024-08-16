use crate::chain::node::ServiceNodeCall;
use alloy::primitives::{Address, U256};
use async_trait::async_trait;

#[async_trait]
pub trait Service: Send + Sync {
    fn service_name(&self) -> String;
    async fn service_handler(
        &self,
        snc: ServiceNodeCall,
        service_node_addr: Address,
        req_id: U256,
        service_nodeid: U256,
        report: String,
    ) -> u32;
}
