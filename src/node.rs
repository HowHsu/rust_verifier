use crate::chain::{inference::InferenceCon, verifier::VerifierCon};
use alloy::{primitives::U256, rpc::types::BlockNumberOrTag};
use anyhow::anyhow;
use anyhow::Result;
use common::tee::{verifier::TEEVerifier, TEEType};
use futures_util::stream::StreamExt;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::{self, sync::broadcast};
use verifier::gcp_verifier::GcpVerifier;

pub struct Node {
    verifier_con: VerifierCon,
    inference_con: InferenceCon,
    // should be HashMap<i32, dyn TeeVerifier>, but cannot 'cause return value of verify
    verifiers: HashMap<u32, GcpVerifier>,
}

impl Node {
    pub fn new(vc: VerifierCon, ic: InferenceCon) -> Self {
        let mut verifiers = HashMap::new();
        let image_reference =
            "asia-docker.pkg.dev/bionic-mercury-421809/aizel/aizel_inference:0.1.0";
        let image_digest =
            "sha256:01070a858de7f4874b3bbf69c0ab42862342b39d5c1b48c7ef55fb84231f8d31";
        let audience = "https://sts.googleapis.com";
        let issuer = "https://confidentialcomputing.googleapis.com";
        let gcp_verifier = GcpVerifier::new(
            image_reference.to_string(),
            image_digest.to_string(),
            audience.to_string(),
            issuer.to_string(),
        );
        verifiers.insert(
            i32::from(gcp_verifier.get_type().unwrap()) as u32,
            gcp_verifier,
        );

        Self {
            verifier_con: vc,
            inference_con: ic,
            verifiers,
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

    fn infer_handler(
        &self,
        req_id: U256,
        tee_type: u32,
        report: String,
    ) -> tokio::task::JoinHandle<()> {
        let ver_con = self.verifier_con.clone();

        let verifier_runner = match self.verifiers.get(&tee_type) {
            Some(&ref runner) => runner.clone(),
            None => {
                return tokio::spawn(async {});
            }
        };

        tokio::spawn(async move {
            println!("report is: {}", report.clone());
            let verify_res = match verifier_runner.verify(report, false).await {
                Ok(res) => {
                    println!("no error");
                    res
                }
                Err(e) => {
                    println!("verify error: {:?}", e);
                    false
                }
            };

            println!("the verify res is: {}", verify_res);
            ver_con.vote(req_id, verify_res).await
        })
    }

    fn run_inference_verify_service(
        self: Arc<Self>,
        tx: broadcast::Sender<()>,
    ) -> tokio::task::JoinHandle<()> {
        let self2 = self.clone();
        let infer_con = self.inference_con.clone();

        println!("begin run_inference");
        tokio::spawn(async move {
            let mut tasks = Vec::<tokio::task::JoinHandle<()>>::new();
            let mut rx = tx.subscribe();
            let sub = infer_con
                .contract_ws
                .InferenceCompleted_filter()
                .from_block(BlockNumberOrTag::Latest)
                .subscribe()
                .await
                .unwrap();
            let mut stream = sub.into_stream();

            println!("before loop");
            loop {
                tokio::select! {
                    _ = rx.recv() => {
                        for t in tasks {
                            _ = t.await;
                        }

                        break;
                    },
                    Some(log) = stream.next() => {
                        let log = log.unwrap();
                        let req_id = log.0.requestId;
                        let tee_type = log.0.teeType;
                        let report = log.0.output;
                        println!("req_id: {}", req_id);
                        let new_task = self2.infer_handler(req_id, tee_type, report);
                        tasks.push(new_task);

                    }
                }
            }
        })
    }

    fn run_data_sampling_service(&self, tx: broadcast::Sender<()>) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            println!("this is data sampling service");
            println!("tx: {:?}", tx.subscribe());
        })
    }

    async fn check_staking(&self) -> bool {
        let ver_con = self.verifier_con.clone();

        ver_con.is_active_verifier().await
    }

    pub async fn run(self: Arc<Self>) -> Result<()> {
        if !self.check_staking().await {
            println!("failed check_staking");
            return Err(anyhow!(
                "A verifier must first stake 32 ether to join the network"
            ));
        }
        let (tx, _) = broadcast::channel::<()>(1);
        println!("run_inference_verify");
        let handle1 = self.clone().run_inference_verify_service(tx.clone());
        let handle2 = self.clone().run_data_sampling_service(tx.clone());
        tokio::signal::ctrl_c()
            .await
            .expect("failed to listen for Ctrl+C signal");
        tx.send(()).expect("failed to send exit signal");
        _ = tokio::join!(handle1, handle2);

        Ok(())
    }
}
