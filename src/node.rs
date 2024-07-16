use crate::chain::{inference::InferenceCon, verifier::VerifierCon};
use alloy::rpc::types::Log;
use anyhow::Result;
use tokio::{self, sync::broadcast};

pub struct Node {
    verifier_con: VerifierCon,
    inference_con: InferenceCon,
}

impl Node {
    pub fn new(vc: VerifierCon, ic: InferenceCon) -> Self {
        Self {
            verifier_con: vc,
            inference_con: ic,
        }
    }

    pub async fn vote_for_inference(&self) {
        //self.chain.contract.submitInference(U256::from(7_u8), "test".to_owned()).call().await.unwrap();
        //        let Inference::nextRequestIdReturn { _0 } = self.chain.contract.nextRequestId().call().await.unwrap();
        //        println!("nextRequestId: {_0}");
        //        let call_builder = self
        //            .chain
        //            .contract
        //            .stakeVerifiers()
        //            .value(parse_ether("33").unwrap());
        //        let Inference::setIdReturn { requestId } = call_builder.call().await.unwrap();
        //        println!("nextRId: {:?}", requestId);
        //        let pending_tx = call_builder.send().await.unwrap();
        //        let receipt = pending_tx.get_receipt().await;
        //        println!("tx receipt: {:?}", receipt)
    }

    fn run_inference_verify_service(
        &self,
        tx: broadcast::Sender<()>,
    ) -> tokio::task::JoinHandle<()> {
        let infer_con = self.inference_con.clone();

        tokio::spawn(async move {
            _ = infer_con
                .listen_infer_done(
                    |log: &Log| {
                        println!("Log: {:?}", log);
                    },
                    &mut tx.subscribe(),
                )
                .await;
        })
    }

    fn run_data_sampling_service(&self, tx: broadcast::Sender<()>) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            println!("tx: {:?}", tx.subscribe());
        })
    }

    pub async fn run(&self) -> Result<()> {
        let (tx, _) = broadcast::channel::<()>(1);
        let handle1 = self.run_inference_verify_service(tx.clone());
        let handle2 = self.run_data_sampling_service(tx.clone());
        tokio::signal::ctrl_c()
            .await
            .expect("failed to listen for Ctrl+C signal");
        tx.send(()).expect("failed to send exit signal");
        _ = tokio::join!(handle1, handle2);

        Ok(())
    }
}
