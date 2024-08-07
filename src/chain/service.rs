use super::utils::FP;
use alloy::{primitives::U256, providers::ProviderBuilder, sol};
use reqwest::Url;

sol!(
    #[allow(missing_docs)]
    #[sol(rpc)]
    contract VerifiedService {
        event ResultSubmit(uint256 indexed id, bytes32 resHash, bytes32 reportHash, uint256 timestamp);
        event RequestSubmit(uint256 indexed id, uint256 timestamp);

        function getNodeIdByReqId(uint256 reqId) external returns (uint256);
    }
);

#[derive(Clone)]
pub struct ServiceCall {
    sp: FP,
}

impl ServiceCall {
    pub fn new(http_url: &str) -> Self {
        let http_provider = ProviderBuilder::new().on_http(Url::parse(http_url).unwrap());

        Self { sp: http_provider }
    }

    pub async fn get_nodeid(&self, con_addr: &str, req_id: U256) -> U256 {
        let service = VerifiedService::new(con_addr.parse().unwrap(), self.sp.clone());

        let VerifiedService::getNodeIdByReqIdReturn { _0 } =
            service.getNodeIdByReqId(req_id).call().await.unwrap();

        _0
    }
}
