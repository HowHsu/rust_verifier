use crate::chain::ChainRpc;
use crate::chain::Inference;
use crate::chain::Verifier;
use alloy::{primitives::address, rpc::types::Log};
use alloy::{
    primitives::{address, utils::parse_ether, U256},
    rpc::types::Log,
};
use anyhow::{anyhow, Result};

pub struct Node {
    chain: ChainRpc,
}

impl Node {
    pub fn new(chain: ChainRpc) -> Self {
        Self { chain }
    }

    pub async fn listen_inference_done(&self) -> Result<()> {
        let addr = address!("1f9840a85d5aF5bf1D1762F925BDADdC4201F984");
        let ev_sig = "InferenceDone()";
        self.chain
            .listen_event(addr, ev_sig.to_owned(), Self::handler as fn(&Log))
            .await
            .map_err(|e| anyhow!("listen_event: {:?}", e))?;

        Ok(())
    }

    pub fn handler(_log: &Log) {}

    pub async fn vote_for_inference(&self) {
        //self.chain.contract.submitInference(U256::from(7_u8), "test".to_owned()).call().await.unwrap();
        //        let Inference::nextRequestIdReturn { _0 } = self.chain.contract.nextRequestId().call().await.unwrap();
        //        println!("nextRequestId: {_0}");
        let call_builder = self
            .chain
            .contract
            .stakeVerifiers()
            .value(parse_ether("33").unwrap());
        //        let Inference::setIdReturn { requestId } = call_builder.call().await.unwrap();
        //        println!("nextRId: {:?}", requestId);
        let pending_tx = call_builder.send().await.unwrap();
        let receipt = pending_tx.get_receipt().await;
        println!("tx receipt: {:?}", receipt)
    }
    pub async fn run(&self) -> Result<()> {
        self.vote_for_inference().await;
        //        self.listen_inference_done().await?;

        Ok(())
    }
}
