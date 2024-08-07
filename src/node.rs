use crate::chain::{
    node::ServiceNodeCall,
    service::{Service, ServiceCall},
    utils::DATA_NODE_CONTRACT_ADDR,
    verify::VerifyCon,
};
use crate::services::{init_services, service::Service as VerifiedService};
use alloy::{
    primitives::{Address, U256},
    providers::{Provider, ProviderBuilder, WsConnect},
    rpc::types::{BlockNumberOrTag, Filter},
    sol_types::SolEvent,
};
use anyhow::anyhow;
use anyhow::Result;
use futures::future::join_all;
use futures_util::stream::StreamExt;
use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use tokio::{self, sync::broadcast, task::JoinHandle};

type ServiceMap = Arc<RwLock<HashMap<String, Box<dyn VerifiedService>>>>;

pub struct Node {
    verify_con: VerifyCon,
    ws_url: String,
    services: ServiceMap,
}

impl Node {
    pub fn new(vc: VerifyCon, ws_url: String) -> Self {
        Self {
            verify_con: vc,
            ws_url,
            services: init_services(),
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

    async fn run_verify_service(self: Arc<Self>, tx: broadcast::Sender<()>) -> Vec<JoinHandle<()>> {
        let ver_con = self.verify_con.clone();
        let ws = WsConnect::new(self.ws_url.clone());
        let provider = ProviderBuilder::new().on_ws(ws).await.unwrap();
        let ser_addrs = ver_con.get_all_service_addr_and_name().await;
        let mut listen_tsks = Vec::<JoinHandle<()>>::new();

        for ser in ser_addrs {
            let self2 = self.clone();
            let provider_copy = provider.clone();
            let mut rx = tx.subscribe();
            let service_name = ser.0.clone();
            let service_addr = ser.1.clone();
            let service_node_addr = ser.2.clone();
            let handle = tokio::spawn(async move {
                let mut verify_tasks = Vec::<JoinHandle<()>>::new();
                let filter = Filter::new()
                    .address(service_addr)
                    .from_block(BlockNumberOrTag::Latest);
                let sub = provider_copy.subscribe_logs(&filter).await.unwrap();
                let mut stream = sub.into_stream();

                loop {
                    let self3 = self2.clone();
                    tokio::select! {
                        _ = rx.recv() => {
                            for t in verify_tasks {
                                _ = t.await;
                            }

                            break;
                        },
                        Some(log) = stream.next() => {
                            match log.topic0() {
                                Some(&Service::ResultSubmit::SIGNATURE_HASH) => {
                                    let Service::ResultSubmit {id, resHash, reportHash, timestamp} = log.log_decode().unwrap().inner.data;
                                    let service_nodeid = ServiceCall::new().get_nodeid(service_addr.clone(), id).await;
                                    let data_nodeid = ServiceNodeCall::new().get_data_node_id(service_node_addr.clone(), service_nodeid).await;
                                    let _data_node_url = ServiceNodeCall::new().get_url(DATA_NODE_CONTRACT_ADDR, data_nodeid).await;
                                    let service_name2 = service_name.clone();
                                    let ver_con = self3.verify_con.clone();
                                    let new_verify_task = tokio::spawn(async move {
                                        let report_hash: [u8; 32] = reportHash.into();
                                        let report = "test";
                                        let res = self3.services.read().unwrap().get(&service_name2).unwrap().service_handler(id, report.to_owned());

                                        if res != 2 {
                                            ver_con.vote(id, res == 1).await
                                        }
                                    });
                                    verify_tasks.push(new_verify_task);

                                },
                                Some(&Service::RequestSubmit::SIGNATURE_HASH) => {
                                    let Service::RequestSubmit {id, timestamp} = log.log_decode().unwrap().inner.data;
                                },
                                _=> (),

                            }
                        }
                    }
                }
            });

            listen_tsks.push(handle);
        }

        listen_tsks
    }

    fn run_data_sampling_service(&self, tx: broadcast::Sender<()>) -> JoinHandle<()> {
        tokio::spawn(async move {
            println!("this is data sampling service");
            println!("tx: {:?}", tx.subscribe());
        })
    }

    async fn check_staking(&self) -> bool {
        true
    }

    pub async fn run(self: Arc<Self>) -> Result<()> {
        if !self.check_staking().await {
            println!("failed check_staking");
            return Err(anyhow!(
                "A verifier must first stake 32 ether to join the network"
            ));
        }
        let (tx, _) = broadcast::channel::<()>(1);
        let mut handles = self.clone().run_verify_service(tx.clone()).await;
        handles.push(self.clone().run_data_sampling_service(tx.clone()));
        tokio::signal::ctrl_c()
            .await
            .expect("failed to listen for Ctrl+C signal");
        tx.send(()).expect("failed to send exit signal");

        _ = join_all(handles);

        Ok(())
    }
}
