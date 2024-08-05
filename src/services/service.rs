use alloy::primitives::U256;

pub trait Service: Send + Sync {
    fn service_name(&self) -> String;
    fn service_handler(&self, req_id: U256, report: String) -> u32;
}
