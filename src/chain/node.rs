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
    contract ServiceNode {
        function getUrl(uint256 nodeId) public view returns (string memory);
        function getDataNodeId(uint256 nodeId) public view returns (uint256);
        function getOwner(uint256 nodeId) public view returns (address);
    }
);

#[derive(Clone)]
pub struct ServiceNodeCall {
    sp: FP,
}

impl ServiceNodeCall {
    pub fn new() -> Self {
        let http_provider = ProviderBuilder::new().on_http(Url::parse(CHAIN_HTTP_API_END).unwrap());

        Self { sp: http_provider }
    }

    pub async fn get_url(&self, con_addr: Address, node_id: U256) -> String {
        let service_node = ServiceNode::new(con_addr, self.sp.clone());

        let ServiceNode::getUrlReturn { _0 } = service_node.getUrl(node_id).call().await.unwrap();

        _0
    }

    pub async fn get_data_node_id(&self, con_addr: Address, node_id: U256) -> U256 {
        let service_node = ServiceNode::new(con_addr, self.sp.clone());

        let ServiceNode::getDataNodeIdReturn { _0 } =
            service_node.getDataNodeId(node_id).call().await.unwrap();

        _0
    }

    pub async fn is_nodeid_valid(&self, con_addr: Address, nodeid: U256, owner: Address) -> bool {
        let service_node = ServiceNode::new(con_addr, self.sp.clone());

        let ServiceNode::getOwnerReturn { _0 } =
            service_node.getOwner(nodeid).call().await.unwrap();

        _0 == owner
    }
}
