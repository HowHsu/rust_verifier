use super::utils::FP;
use alloy::{
    primitives::{Address, U256},
    sol,
};
use anyhow::{anyhow, Result};

sol!(
    #[allow(missing_docs)]
    #[sol(rpc)]
    contract ServiceNode {
        function getUrl(uint256 nodeId) public view returns (string memory);
        function getDataNodeId(uint256 nodeId) public view returns (uint256);
        function getOwner(uint256 nodeId) public view returns (address);
        function register(string memory name, string memory bio, string memory url) external payable returns (uint256 id);
    }
);

#[derive(Clone)]
pub struct ServiceNodeCall {
    sp: FP,
}

impl ServiceNodeCall {
    pub fn new(http_provider: FP) -> Self {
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

    pub async fn register(
        &self,
        con_addr: Address,
        name: String,
        bio: String,
        url: String,
        value: U256,
    ) -> Result<U256> {
        let service_node = ServiceNode::new(con_addr, self.sp.clone());
        let call_builder = service_node.register(name, bio, url).value(value);
        let pending_tx = call_builder.send().await.unwrap();
        let _receipt = pending_tx.get_receipt().await.unwrap();
        match _receipt.status() {
            true => Ok(U256::ZERO),
            false => Err(anyhow!("transaction error")),
        }
    }
}
