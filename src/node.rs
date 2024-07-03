use crate::chain::ChainRpc;
use alloy::{
    primitives::address,
    rpc::types::Log,
};
use anyhow::{Result, anyhow};

pub struct Node {
   chain: ChainRpc,
}

impl Node {
    pub fn new(chain: ChainRpc) -> Self {
        Self {
            chain,
        }
    }

    pub async fn listen_inference_done(&self) -> Result<()> {
        let addr = address!("1f9840a85d5aF5bf1D1762F925BDADdC4201F984");
        let ev_sig = "InferenceDone()";
        self.chain.listen_event(addr, ev_sig.to_owned(), Self::handler as fn(&Log)).await.map_err(|e| {
            anyhow!("listen_event: {:?}", e)
        })?;

        Ok(())
    }

    pub fn handler(_log: &Log) {
    }

    pub async fn run(&self) -> Result<()> {
        self.listen_inference_done().await?;

        Ok(())
    }

}
