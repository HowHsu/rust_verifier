use crate::chain::{
    node::ServiceNodeCall,
    service::{Service, ServiceCall},
    utils::WP,
    verify::VerifyCon,
};
use crate::s3::data_node::anonymous_get_report;
#[allow(unused_imports)]
use crate::s3::data_node::DataNode;
use crate::services::{init_services, service::Service as VerifiedService};
use alloy::{primitives::U256, providers::Provider, rpc::types::Filter, sol_types::SolEvent};
use anyhow::Result;
use futures::future::join_all;
use log::*;
use minio::s3::http::BaseUrl;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::{
    self,
    sync::{broadcast, RwLock},
    task::JoinHandle,
    time::{sleep, Duration},
};

type ServiceMap = Arc<RwLock<HashMap<String, Box<dyn VerifiedService>>>>;
type ReqMap = Arc<RwLock<HashMap<U256, bool>>>;

fn cal_req_id(index: usize, raw_id: U256) -> U256 {
    raw_id + (U256::from(index) << 246)
}

pub struct Node {
    verifier_id: U256,
    service_call: ServiceCall,
    service_node_call: ServiceNodeCall,
    verify_con: VerifyCon,
    ws_provider: WP,
    services: ServiceMap,
    reqs: ReqMap,
    service_timeout: u64,
    data_node_con_addr: String,
}

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

impl Node {
    pub fn new(
        verifier_id: U256,
        verify_con: VerifyCon,
        service_call: ServiceCall,
        service_node_call: ServiceNodeCall,
        ws_provider: WP,
        service_timeout: u64,
        data_node_con_addr: String,
    ) -> Self {
        Self {
            verifier_id,
            verify_con,
            service_call,
            service_node_call,
            ws_provider,
            services: init_services(),
            reqs: Arc::new(RwLock::new(HashMap::new())),
            service_timeout,
            data_node_con_addr,
        }
    }

    async fn run_verify_service(self: Arc<Self>, tx: broadcast::Sender<()>) -> Vec<JoinHandle<()>> {
        info!("begin verify service");
        let ver_con = self.verify_con.clone();
        let provider = &self.ws_provider;
        let ser_addrs = ver_con.get_all_service_addr_and_name().await;
        let mut listen_tsks = Vec::<JoinHandle<()>>::new();

        for (i, ser) in ser_addrs.iter().enumerate() {
            let self2 = self.clone();
            let provider_copy = provider.clone();
            let mut rx = tx.subscribe();
            let service_name = ser.0.clone();
            let service_addr = ser.1.clone();
            let service_node_addr = ser.2.clone();
            info!(
                "service registered: name: {}, addr: {}, node_addr: {}",
                &service_name, &service_addr, &service_node_addr
            );
            let handle = tokio::spawn(async move {
                let mut verify_tasks = Vec::<JoinHandle<()>>::new();
                let filter = Filter::new().address(service_addr);
                //let sub = provider_copy.subscribe_blocks().await.unwrap();
                //let mut stream = sub.into_stream();

                let service_index = i;

                let mut child = Command::new("node")
                    .arg("block_watcher.js")
                    .stdout(Stdio::piped())
                    .spawn()
                    .expect("Failed to start node process");

                if let Some(stdout) = child.stdout.take() {
                    let reader = BufReader::new(stdout);

                    for line in reader.lines() {
                        match line {
                            Ok(block_nr) => {
                                debug!("Rust received: {}", block_nr);
                                let bnr: u64 = block_nr.parse().unwrap();
                                let filter2 = filter.clone().from_block(bnr);
                                let logs = provider_copy.get_logs(&filter2).await.unwrap();
                                for log in logs {
                                    let self3 = self2.clone();
                                    match log.topic0() {
                                        Some(&Service::ResultSubmit::SIGNATURE_HASH) => {
                                            let Service::ResultSubmit {
                                                id,
                                                reportHash,
                                                timestamp,
                                                ..
                                            } = log.log_decode().unwrap().inner.data;
                                            self3.reqs.clone().write().await.insert(id, true);
                                            let service_name2 = service_name.clone();

                                            info!("ResultSubmit event: service: {}, reqId: {}, reportHash: {}, timestamp: {}", &service_name2, id, reportHash, timestamp);

                                            let ver_con = self3.verify_con.clone();
                                            let new_verify_task = tokio::spawn(async move {
                                                info!("spawn a work to handle a request: service: {}, request id: {}", &service_name2, id);
                                                let service_nodeid = self3
                                                    .service_call
                                                    .get_nodeid(service_addr.clone(), id)
                                                    .await;

                                                info!("service_nodeid: {}", service_nodeid);
                                                let data_nodeid = self3
                                                    .service_node_call
                                                    .get_data_node_id(
                                                        service_node_addr.clone(),
                                                        service_nodeid,
                                                    )
                                                    .await;
                                                info!("data_nodeid: {}", data_nodeid);
                                                let data_node_url = self3
                                                    .service_node_call
                                                    .get_url(
                                                        self3.data_node_con_addr.parse().unwrap(),
                                                        data_nodeid,
                                                    )
                                                    .await;
                                                info!("data_node_url: {}", data_node_url);
                                                // TODO: use this BaseUrl in DataNode::new()
                                                match data_node_url.parse::<BaseUrl>() {
                                                    Err(e) => {
                                                        error!("parse data node url error: {}, service: {}, request: {}", e, &service_name2, id);
                                                        return;
                                                    }
                                                    _ => {}
                                                };

                                                let report_hash: [u8; 32] = reportHash.into();
                                                let mut report_hash_string: String = report_hash
                                                    .iter()
                                                    .map(|byte| format!("{:02x}", byte))
                                                    .collect();
                                                report_hash_string =
                                                    "0x".to_owned() + report_hash_string.as_str();
                                                info!("report_hash_string: {}", report_hash_string);

                                                let res = anonymous_get_report(
                                                    data_node_url.as_str(),
                                                    report_hash_string.clone(),
                                                )
                                                .await;
                                                let report = match res {
                                                    Ok(r) => r,
                                                    Err(e) => {
                                                        info!("get report error: data_node_url: {}, report_hash: {}, error: {}", data_node_url, report_hash_string, e);
                                                        return;
                                                    }
                                                };

                                                info!("report: {}", report);
                                                let res = self3
                                                    .services
                                                    .read()
                                                    .await
                                                    .get(&service_name2)
                                                    .unwrap()
                                                    .service_handler(
                                                        self3.service_node_call.clone(),
                                                        service_node_addr.clone(),
                                                        id,
                                                        service_nodeid,
                                                        report,
                                                    )
                                                    .await;

                                                info!("verify res: {}", res);
                                                if res != 2 {
                                                    info!("voting starts");
                                                    ver_con
                                                        .vote(
                                                            self3.verifier_id,
                                                            cal_req_id(service_index, id),
                                                            res == 1,
                                                        )
                                                        .await;
                                                    info!("voting ends");
                                                }
                                            });
                                            verify_tasks.push(new_verify_task);
                                        }
                                        Some(&Service::RequestSubmit::SIGNATURE_HASH) => {
                                            let Service::RequestSubmit { id, timestamp } =
                                                log.log_decode().unwrap().inner.data;
                                            let service_name2 = service_name.clone();
                                            info!("RequestSubmit event: service: {}, reqId: {}, timestamp: {}", &service_name2, id, timestamp);
                                            let ver_con = self3.verify_con.clone();
                                            let req_id = cal_req_id(service_index, id);
                                            info!(
                                                "request id after service index merge: {}",
                                                req_id
                                            );
                                            let serviced =
                                                self3.reqs.read().await.get(&req_id) != None;
                                            if !serviced {
                                                let new_verify_task = tokio::spawn(async move {
                                                    let service_timeout = self3.service_timeout;
                                                    info!("spwan a work to handle timeout: service: {}, request id: {}", &service_name2, id);
                                                    sleep(Duration::from_secs(service_timeout))
                                                        .await;
                                                    let serviced =
                                                        self3.reqs.read().await.get(&req_id)
                                                            != None;
                                                    if !serviced {
                                                        info!("timeout voting triggered! serive: {}, request id: {}", &service_name2, id);
                                                        ver_con
                                                            .vote(self3.verifier_id, req_id, false)
                                                            .await;
                                                    }
                                                });
                                                verify_tasks.push(new_verify_task);
                                            }
                                        }
                                        _ => (),
                                    }
                                }
                            }
                            Err(e) => {
                                eprintln!("Error reading line: {}", e);
                            }
                        }
                    }
                    _ = rx.recv().await;
                    for t in verify_tasks {
                        _ = t.await;
                    }
                }
            });

            listen_tsks.push(handle);
        }

        listen_tsks
    }

    fn run_data_sampling_service(&self, tx: broadcast::Sender<()>) -> JoinHandle<()> {
        tokio::spawn(async move {
            info!("begin data sampling service");
            info!("tx: {:?}", tx.subscribe());
            info!("end data sampling service");
        })
    }

    pub async fn run(self: Arc<Self>) -> Result<()> {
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
