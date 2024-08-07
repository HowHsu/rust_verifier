use super::utils::{CHAIN_HTTP_API_END, FP};
use alloy::{
    primitives::{Address, U256},
    providers::ProviderBuilder,
    sol,
};
use reqwest::Url;

sol!(
    #[allow(missing_docs)]
    #[sol(rpc)]
    contract Service {
        event ResultSubmit(uint256 indexed id, bytes32 resHash, bytes32 reportHash, uint256 timestamp);
        event RequestSubmit(uint256 indexed id, uint256 timestamp);

        function getNodeIdByReqId(uint256 reqId) public view returns (uint256);
    }
);

#[derive(Clone)]
pub struct ServiceCall {
    sp: FP,
}

impl ServiceCall {
    pub fn new() -> Self {
        let http_provider = ProviderBuilder::new().on_http(Url::parse(CHAIN_HTTP_API_END).unwrap());

        Self { sp: http_provider }
    }

    pub async fn get_nodeid(&self, con_addr: Address, req_id: U256) -> U256 {
        let service = Service::new(con_addr, self.sp.clone());

        let Service::getNodeIdByReqIdReturn { _0 } =
            service.getNodeIdByReqId(req_id).call().await.unwrap();

        _0
    }
}
