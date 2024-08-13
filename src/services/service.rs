use alloy::primitives::U256;
use async_trait::async_trait;
use tokio;

#[async_trait]
pub trait Service: Send + Sync {
    fn service_name(&self) -> String;
    async fn service_handler(&self, req_id: U256, report: String) -> u32;
}
