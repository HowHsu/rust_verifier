use crate::chain::{
    node::ServiceNodeCall,
    service::{Service, ServiceCall},
    utils::{FP, WP},
    verify::VerifyCon,
};
use crate::s3::data_node::anonymous_get_report;
#[allow(unused_imports)]
use crate::s3::data_node::DataNode;
use crate::services::{init_services, service::Service as VerifiedService};
use alloy::{
    primitives::{Address, FixedBytes, U256},
    providers::Provider,
    rpc::types::{Filter, Log},
    sol_types::SolEvent,
};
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
    http_provider: FP,
    #[allow(unused)]
    ws_provider: WP,
    services: ServiceMap,
    reqs: ReqMap,
    service_timeout: u64,
    scan_block_interval: u64,
    data_node_con_addr: String,
}

impl Node {
    pub fn new(
        verifier_id: U256,
        verify_con: VerifyCon,
        service_call: ServiceCall,
        service_node_call: ServiceNodeCall,
        http_provider: FP,
        ws_provider: WP,
        service_timeout: u64,
        scan_block_interval: u64,
        data_node_con_addr: String,
    ) -> Self {
        Self {
            verifier_id,
            verify_con,
            service_call,
            service_node_call,
            http_provider,
            ws_provider,
            services: init_services(),
            reqs: Arc::new(RwLock::new(HashMap::new())),
            service_timeout,
            scan_block_interval,
            data_node_con_addr,
        }
    }

    async fn get_data_node_url(&self, service_nodeid: U256, service_node_addr: &Address) -> String {
        let data_nodeid = self
            .service_node_call
            .get_data_node_id(service_node_addr.to_owned(), service_nodeid)
            .await;
        info!("data_nodeid: {}", data_nodeid);
        let data_node_url = self
            .service_node_call
            .get_url(self.data_node_con_addr.parse().unwrap(), data_nodeid)
            .await;
        info!("data_node_url: {}", data_node_url);

        data_node_url
    }

    async fn fetch_report(&self, report_hash: FixedBytes<32>, data_node_url: &str) -> String {
        let report_hash: [u8; 32] = report_hash.into();
        let mut report_hash_string: String = report_hash
            .iter()
            .map(|byte| format!("{:02x}", byte))
            .collect();
        report_hash_string = "0x".to_owned() + report_hash_string.as_str();
        info!("report_hash_string: {}", report_hash_string);

        let res = anonymous_get_report(data_node_url, report_hash_string.clone()).await;

        match res {
            Ok(r) => {
                info!("report: {}", &r);
                r
            }
            Err(e) => {
                info!(
                    "get report error: data_node_url: {}, report_hash: {}, error: {}",
                    data_node_url, report_hash_string, e
                );
                "".to_owned()
            }
        }
    }

    fn create_verify_task(
        self: Arc<Self>,
        log: Log,
        service_name: String,
        service_index: usize,
        service_addr: Address,
        service_node_addr: Address,
        ver_con: VerifyCon,
    ) -> JoinHandle<()> {
        let this = self.clone();
        tokio::spawn(async move {
            let Service::ResultSubmit {
                id,
                reportHash,
                timestamp,
                ..
            } = log.log_decode().unwrap().inner.data;
            info!("[spwan work]: ResultSubmit event: service: {}, reqId: {}, reportHash: {}, timestamp: {}", &service_name, id, reportHash, timestamp);
            let req_id = cal_req_id(service_index, id);
            let exists = this.reqs.read().await.contains_key(&req_id);
            if !exists {
                this.reqs.write().await.insert(req_id, true);
            } else {
                return;
            }

            let service_nodeid = this.service_call.get_nodeid(service_addr, id).await;
            info!("service_nodeid: {}", service_nodeid);

            let data_node_url = this
                .get_data_node_url(service_nodeid, &service_node_addr)
                .await;
            // TODO: use this BaseUrl in DataNode::new()
            match data_node_url.parse::<BaseUrl>() {
                Err(e) => {
                    error!(
                        "parse data node url error: {}, service: {}, request: {}",
                        e, &service_name, id
                    );
                    return;
                }
                _ => {}
            };

            let report = this.fetch_report(reportHash, &data_node_url).await;
            if report == "".to_owned() {
                return;
            }

            let res = this
                .services
                .read()
                .await
                .get(&service_name)
                .unwrap()
                .service_handler(
                    this.service_node_call.clone(),
                    service_node_addr,
                    req_id,
                    service_nodeid,
                    report,
                )
                .await;

            info!("verify res: {}", res);
            if res != 2 {
                info!("voting starts");
                ver_con.vote(this.verifier_id, req_id, res == 1).await;
                info!("voting ends");
            }
        })
    }

    fn create_verify_timeout_task(
        self: Arc<Self>,
        id: U256,
        req_id: U256,
        service_name: String,
        ver_con: VerifyCon,
    ) -> JoinHandle<()> {
        let this = self.clone();
        tokio::spawn(async move {
            let service_timeout = this.service_timeout;
            info!(
                "spwan a work to handle timeout: service: {}, request id: {}",
                &service_name, id
            );
            sleep(Duration::from_secs(service_timeout)).await;
            let exists = this.reqs.read().await.contains_key(&req_id);
            if !exists {
                info!(
                    "timeout voting triggered! serive: {}, request id: {}",
                    &service_name, id
                );
                ver_con.vote(this.verifier_id, req_id, false).await;
            }
        })
    }

    async fn handle_log(
        self: Arc<Self>,
        log: Log,
        service_index: usize,
        service_name: &str,
        service_addr: &Address,
        service_node_addr: &Address,
        verify_tasks: &mut Vec<JoinHandle<()>>,
    ) {
        let ver_con = self.verify_con.clone();
        match log.topic0() {
            Some(&Service::ResultSubmit::SIGNATURE_HASH) => {
                let new_verify_task = self.create_verify_task(
                    log,
                    service_name.to_owned(),
                    service_index,
                    service_addr.to_owned(),
                    service_node_addr.to_owned(),
                    ver_con,
                );
                verify_tasks.push(new_verify_task);
            }
            Some(&Service::RequestSubmit::SIGNATURE_HASH) => {
                let Service::RequestSubmit { id, timestamp } = log.log_decode().unwrap().inner.data;
                info!(
                    "RequestSubmit event: service: {}, reqId: {}, timestamp: {}",
                    &service_name, id, timestamp
                );
                let req_id = cal_req_id(service_index, id);
                info!("request id after service index merge: {}", req_id);
                let exists = self.clone().reqs.read().await.contains_key(&req_id);
                if !exists {
                    let new_verify_task = self.create_verify_timeout_task(
                        id,
                        req_id,
                        service_name.to_owned(),
                        ver_con,
                    );
                    verify_tasks.push(new_verify_task);
                }
            }
            _ => (),
        }
    }

    async fn run_verify_service(self: Arc<Self>, tx: broadcast::Sender<()>) -> Vec<JoinHandle<()>> {
        info!("begin verify service");
        let ver_con = self.verify_con.clone();
        let provider = &self.http_provider;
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
                let service_index = i;

                let filter = Filter::new().address(service_addr);
                let mut next_block = match get_latest_block_number(&provider_copy).await {
                    Some(nr) => nr,
                    None => return,
                };

                loop {
                    let latest_block = match get_latest_block_number(&provider_copy).await {
                        Some(nr) => nr,
                        None => {
                            break;
                        }
                    };

                    for bnr in next_block..=latest_block - 8 {
                        let filter2 = filter.clone().from_block(bnr);
                        let logs = provider_copy.get_logs(&filter2).await.unwrap();
                        if logs.is_empty() {
                            continue;
                        }
                        info!("found specific logs in block {}", bnr);
                        for log in logs {
                            let self3 = self2.clone();
                            self3
                                .handle_log(
                                    log,
                                    service_index,
                                    &service_name,
                                    &service_addr,
                                    &service_node_addr,
                                    &mut verify_tasks,
                                )
                                .await;
                        }
                    }
                    if latest_block - 7 > next_block {
                        next_block = latest_block - 7;
                    }
                    sleep(Duration::from_secs(self2.scan_block_interval)).await;
                }
                _ = rx.recv().await;
                for t in verify_tasks {
                    _ = t.await;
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

async fn get_latest_block_number(fp: &FP) -> Option<u64> {
    match fp.get_block_number().await {
        Ok(nr) => Some(nr),
        Err(e) => {
            error!("get latest block number error: {}", e);
            None
        }
    }
}
