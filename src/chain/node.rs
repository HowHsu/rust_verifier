use super::utils::FP;
use alloy::{
    primitives::{Address, U256},
    sol,
    sol_types::SolEvent,
};
use anyhow::{anyhow, Result};
use log::*;

sol!(
    #[allow(missing_docs)]
    #[sol(rpc)]
    contract ServiceNode {
        struct NodeInfo {
          uint256 nodeId;
          string name;
          string bio;
          string url;
          address owner;
          uint256 stake;
          uint256 busy;
        }

        event NodeRegistered(
            uint256 indexed nodeId,
            string name,
            string bio,
            string url,
            address owner,
            uint256 stakeAmount
        );

        function getUrl(uint256 nodeId) public view returns (string memory);
        function getStake(uint256 nodeId) public view returns (uint256);
        function getMinStake(uint256 nodeId) public view returns (uint256);
        function getDataNodeId(uint256 nodeId) public view returns (uint256);
        function getOwner(uint256 nodeId) public view returns (address);
        function getTeeType(uint256 nodeId) public view returns (uint32);
        function isActive(uint256 nodeId) public view returns (bool);
        function register(string memory name, string memory bio, string memory url) external payable returns (uint256 id);
        function getAllActiveNodes() public view returns (NodeInfo[] memory);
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

    pub async fn _get_stake(&self, con_addr: Address, node_id: U256) -> U256 {
        let service_node = ServiceNode::new(con_addr, self.sp.clone());

        let ServiceNode::getStakeReturn { _0 } =
            service_node.getStake(node_id).call().await.unwrap();

        _0
    }

    pub async fn _get_min_stake(&self, con_addr: Address, node_id: U256) -> U256 {
        let service_node = ServiceNode::new(con_addr, self.sp.clone());

        let ServiceNode::getMinStakeReturn { _0 } =
            service_node.getMinStake(node_id).call().await.unwrap();

        _0
    }

    pub async fn get_data_node_id(&self, con_addr: Address, node_id: U256) -> U256 {
        let service_node = ServiceNode::new(con_addr, self.sp.clone());

        let ServiceNode::getDataNodeIdReturn { _0 } =
            service_node.getDataNodeId(node_id).call().await.unwrap();

        _0
    }

    pub async fn inference_node_get_tee_type(&self, con_addr: Address, node_id: U256) -> u32 {
        let service_node = ServiceNode::new(con_addr, self.sp.clone());

        let ServiceNode::getTeeTypeReturn { _0 } =
            service_node.getTeeType(node_id).call().await.unwrap();

        _0 as u32
    }

    pub async fn is_nodeid_valid(&self, con_addr: Address, nodeid: U256, owner: Address) -> bool {
        let service_node = ServiceNode::new(con_addr, self.sp.clone());

        let ServiceNode::getOwnerReturn { _0 } =
            service_node.getOwner(nodeid).call().await.unwrap();

        _0 == owner
    }

    pub async fn is_active(&self, con_addr: Address, node_id: U256) -> bool {
        let service_node = ServiceNode::new(con_addr, self.sp.clone());

        let ServiceNode::isActiveReturn { _0 } =
            service_node.isActive(node_id).call().await.unwrap();

        _0
    }

    pub async fn get_active_nodes(&self, con_addr: Address) -> Vec<ServiceNode::NodeInfo> {
        let service_node = ServiceNode::new(con_addr, self.sp.clone());

        let ServiceNode::getAllActiveNodesReturn { _0 } =
            service_node.getAllActiveNodes().call().await.unwrap();

        _0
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
        let receipt = pending_tx.get_receipt().await.unwrap();
        match receipt.status() {
            true => {
                let log = receipt.inner.as_receipt().unwrap().logs.first().unwrap();
                match log.topic0() {
                    Some(&ServiceNode::NodeRegistered::SIGNATURE_HASH) => {
                        let ServiceNode::NodeRegistered {
                            nodeId,
                            name,
                            bio,
                            url,
                            owner,
                            stakeAmount,
                        } = log.log_decode().unwrap().inner.data;
                        info!("node registered: nodeId: {}, name: {}, bio: {}, url: {}, owner: {}, stakeAmount: {}", nodeId, name, bio, url, owner, stakeAmount);
                        Ok(nodeId)
                    }
                    _ => Err(anyhow!("transaction has no NodeRegistered event error")),
                }
            }
            false => Err(anyhow!("transaction error")),
        }
    }
}
