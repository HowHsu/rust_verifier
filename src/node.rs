use crate::chain::{
    node::{ServiceNode::NodeInfo, ServiceNodeCall},
    service::{Service, ServiceCall},
    utils::FP,
    verify::VerifierCon,
};
use crate::s3::data_node::anonymous_get_report;
#[allow(unused_imports)]
use crate::s3::data_node::DataNode;
use crate::services::{init_services, service::Service as VerifiedService};
use crate::vote;
use alloy::{
    primitives::{Address, FixedBytes, U256},
    providers::Provider,
    rpc::types::{Filter, Log},
    signers::local::PrivateKeySigner,
    sol_types::SolEvent,
};
use anyhow::Result;
use futures::future::join_all;
use log::*;
use minio::s3::http::BaseUrl;
use std::collections::VecDeque;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::{
    self,
    sync::{broadcast, Mutex, RwLock, Semaphore},
    task::JoinHandle,
    time::{sleep, Duration},
};

pub struct Req {
    status: u8,
    pub received_time: u128,
    pub inference_done_time: u128,
    pub vote_sent_time: u128,
    pub vote_onchain_time: u128,
}

struct Task {
    tsk_type: u8,
    id: U256,
    index: usize,
    name: String,
    addr: Address,
    node_addr: Address,
    report_hash: Option<FixedBytes<32>>,
}

type ServiceMap = Arc<RwLock<HashMap<String, Box<dyn VerifiedService>>>>;
pub type ReqMap = Arc<RwLock<HashMap<U256, Req>>>;
type TaskQueue = Arc<Mutex<VecDeque<Task>>>;
type VerifierSet = Arc<RwLock<HashMap<U256, NodeInfo>>>;

fn cal_req_id(index: usize, raw_id: U256) -> U256 {
    raw_id + (U256::from(index) << 246)
}

pub struct Node {
    verifier_id: U256,
    service_call: ServiceCall,
    service_node_call: ServiceNodeCall,
    pub verify_con: VerifierCon,
    http_provider: FP,
    services: ServiceMap,
    reqs: ReqMap,
    service_timeout: u64,
    scan_block_interval: u64,
    data_node_con: Address,
    tasks: TaskQueue,
    concurrent_nr: usize,
    aggregation: bool,
    signer: PrivateKeySigner,
    pub active_ver: VerifierSet,
}

impl Node {
    pub async fn new(
        verifier_id: U256,
        verify_con: VerifierCon,
        service_call: ServiceCall,
        service_node_call: ServiceNodeCall,
        http_provider: FP,
        service_timeout: u64,
        scan_block_interval: u64,
        data_node_con: Address,
        concurrent_nr: usize,
        aggregation: bool,
        signer: PrivateKeySigner,
    ) -> Self {
        Self {
            verifier_id,
            verify_con,
            service_call,
            service_node_call,
            http_provider,
            services: init_services().await,
            reqs: Arc::new(RwLock::new(HashMap::new())),
            service_timeout,
            scan_block_interval,
            data_node_con,
            tasks: Arc::new(Mutex::new(VecDeque::new())),
            concurrent_nr,
            aggregation,
            signer,
            active_ver: Arc::new(RwLock::new(HashMap::new())),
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
            .get_url(self.data_node_con, data_nodeid)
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

    async fn run_verify_task(self: Arc<Self>, t: Task, sem: Arc<Semaphore>) -> JoinHandle<()> {
        let this = self.clone();

        let id = t.id;
        let service_name = t.name;
        let service_index = t.index;
        let service_addr = t.addr;
        let service_node_addr = t.node_addr;
        let report_hash = t.report_hash.unwrap();

        let permit = sem.clone().acquire_owned().await.unwrap();
        tokio::spawn(async move {
            let ver_con = &(this.verify_con);
            let req_id = cal_req_id(service_index, id);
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
                    drop(permit);
                    return;
                }
                _ => {}
            };

            let report = this.fetch_report(report_hash, &data_node_url).await;
            if report == "".to_owned() {
                drop(permit);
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
                if this.aggregation == false {
                    ver_con
                        .vote(this.verifier_id, req_id, res == 1, this.reqs.clone())
                        .await;
                } else {
                    let aggregator = "127.0.0.1:8080";
                    match vote::client::send_vote(
                        aggregator,
                        res == 1,
                        req_id,
                        &this.signer,
                        this.verifier_id,
                    )
                    .await
                    {
                        Ok(()) => {
                            debug!(
                                "vote ticket sent, aggregator: {}, res: {}, req_id: {}",
                                aggregator,
                                res == 1,
                                req_id
                            );
                        }
                        Err(e) => {
                            error!("vote ticket sending error: {}", e);
                        }
                    }
                }
            }
            drop(permit);
        })
    }

    async fn run_verify_timeout_task(
        self: Arc<Self>,
        t: Task,
        sem: Arc<Semaphore>,
    ) -> JoinHandle<()> {
        let this = self.clone();

        let id = t.id;
        let service_name = t.name;
        let service_index = t.index;

        let permit = sem.clone().acquire_owned().await.unwrap();
        tokio::spawn(async move {
            let ver_con = &(this.verify_con);
            let service_timeout = this.service_timeout;
            info!(
                "spwan a work to handle timeout: service: {}, request id: {}",
                &service_name, id
            );
            sleep(Duration::from_secs(service_timeout)).await;
            let req_id = cal_req_id(service_index, id);
            let req_status = this.reqs.read().await.get(&req_id).unwrap().status;
            if req_status == 1 {
                info!(
                    "timeout voting triggered! serive: {}, request id: {}",
                    &service_name, id
                );
                if this.aggregation == false {
                    ver_con
                        .vote(this.verifier_id, req_id, false, this.reqs.clone())
                        .await;
                } else {
                    let aggregator = "127.0.0.1:8080";
                    match vote::client::send_vote(
                        aggregator,
                        false,
                        req_id,
                        &this.signer,
                        this.verifier_id,
                    )
                    .await
                    {
                        Ok(()) => {
                            debug!(
                                "timeout ticket sent, aggregator: {}, res: {}, req_id: {}",
                                aggregator, false, req_id
                            );
                        }
                        Err(e) => {
                            error!("timeout ticket sending error: {}", e);
                        }
                    }
                }
            }
            drop(permit);
        })
    }

    async fn add_task(
        self: Arc<Self>,
        tsk_type: u8,
        id: U256,
        index: usize,
        name: String,
        addr: Address,
        node_addr: Address,
        report_hash: Option<FixedBytes<32>>,
    ) {
        info!("add task: type: {}, id: {}, index: {}", tsk_type, id, index);
        let req_id = cal_req_id(index, id);
        {
            let mut reqs = self.reqs.write().await;
            if reqs.get(&req_id).is_none() {
                reqs.insert(
                    req_id,
                    Req {
                        status: 0,
                        received_time: 0,
                        inference_done_time: 0,
                        vote_sent_time: 0,
                        vote_onchain_time: 0,
                    },
                );
            }
            let req = reqs.get_mut(&req_id).unwrap();
            if tsk_type <= req.status {
                return;
            }
            req.status = tsk_type;
            if tsk_type == 1 {
                req.received_time = get_ms_timestamp();
            } else {
                req.inference_done_time = get_ms_timestamp();
            }
        }

        let mut q = self.tasks.lock().await;
        let tsk = Task {
            tsk_type,
            id,
            name,
            index,
            addr,
            node_addr,
            report_hash,
        };
        q.push_back(tsk);
    }

    async fn process_queue(self: Arc<Self>, sem: Arc<Semaphore>) -> Option<JoinHandle<()>> {
        let tsk = {
            let mut q = self.tasks.lock().await;
            q.pop_front()
        };

        let raw_tsk = match tsk {
            Some(t) => t,
            None => {
                return None;
            }
        };

        info!(
            "process task: type: {}, id: {}, index: {}",
            raw_tsk.tsk_type, raw_tsk.id, raw_tsk.index
        );
        if raw_tsk.tsk_type == 2 {
            Some(self.run_verify_task(raw_tsk, sem).await)
        } else {
            Some(self.run_verify_timeout_task(raw_tsk, sem).await)
        }
    }

    async fn handle_log(
        self: Arc<Self>,
        log: Log,
        service_index: usize,
        service_name: &str,
        service_addr: &Address,
        service_node_addr: &Address,
        rcv_reqs: &mut HashSet<(U256, u8)>,
    ) {
        match log.topic0() {
            Some(&Service::ResultSubmit::SIGNATURE_HASH) => {
                let Service::ResultSubmit { id, reportHash, .. } =
                    log.log_decode().unwrap().inner.data;

                if rcv_reqs.get(&(id, 2)).is_none() {
                    rcv_reqs.insert((id, 2));
                } else {
                    return;
                }

                self.add_task(
                    2,
                    id,
                    service_index,
                    service_name.to_owned(),
                    service_addr.to_owned(),
                    service_node_addr.to_owned(),
                    Some(reportHash),
                )
                .await;
            }
            Some(&Service::RequestSubmit::SIGNATURE_HASH) => {
                let Service::RequestSubmit { id, timestamp } = log.log_decode().unwrap().inner.data;

                if rcv_reqs.get(&(id, 1)).is_none() {
                    rcv_reqs.insert((id, 1));
                } else {
                    return;
                }

                self.add_task(
                    1,
                    id,
                    service_index,
                    service_name.to_owned(),
                    service_addr.to_owned(),
                    service_node_addr.to_owned(),
                    None,
                )
                .await;
            }
            _ => (),
        }
    }

    async fn queue_worker(self: Arc<Self>, mut rx: broadcast::Receiver<()>) {
        let concurrent_nr = self.concurrent_nr;
        let sem = Arc::new(Semaphore::new(concurrent_nr));
        let mut verify_tsks = Vec::<JoinHandle<()>>::new();
        loop {
            tokio::select! {
                _  = rx.recv() => {
                    info!("[queue worker] received cancel signal, quiting...");
                    for t in verify_tsks {
                        _ = t.await;
                    }
                    break;
                }
                handle = self.clone().process_queue(sem.clone()) => {
                    if handle.is_some() {
                        verify_tsks.push(handle.unwrap());
                    }
                }
            }
        }
    }

    async fn update_active_verifiers_set(self: Arc<Self>) {
        let av_up = self
            .service_node_call
            .get_active_nodes(self.verify_con.get_con_addr())
            .await;
        let mut av_set = self.active_ver.write().await;
        av_set.clear();
        for av in av_up {
            av_set.insert(av.nodeId, av);
        }
    }

    async fn run_verify_service(self: Arc<Self>, tx: broadcast::Sender<()>) -> Vec<JoinHandle<()>> {
        info!("begin verify service");
        let ser_addrs = self.verify_con.get_all_service_addr_and_name().await;
        let mut queue_tsks = Vec::<JoinHandle<()>>::new();

        for (i, ser) in ser_addrs.iter().enumerate() {
            let self2 = self.clone();
            let self3 = self.clone();
            let self5 = self.clone();
            let self6 = self.clone();
            let mut rx = tx.subscribe();
            let rx2 = tx.subscribe();
            let mut rx3 = tx.subscribe();
            let service_name = ser.0.clone();
            let service_addr = ser.1.clone();
            let service_node_addr = ser.2.clone();
            info!(
                "service registered: name: {}, addr: {}, node_addr: {}",
                &service_name, &service_addr, &service_node_addr
            );

            if self2.aggregation == true {
                let vote_listen_handle = tokio::spawn(async move {
                    match vote::server::listen_loop(self5).await {
                        Ok(()) => {}
                        Err(e) => {
                            error!("failed to create vote listen loop: {}", e);
                            panic!("failed to create vote listen loop: {}", e);
                        }
                    }
                });
                queue_tsks.push(vote_listen_handle);

                let active_verifiers_updater_handle = tokio::spawn(async move {
                    loop {
                        match rx3.try_recv() {
                            Err(broadcast::error::TryRecvError::Empty) => {}
                            _ => {
                                break;
                            }
                        }
                        self6.clone().update_active_verifiers_set().await;
                        sleep(Duration::from_secs(6)).await;
                    }
                });

                queue_tsks.push(active_verifiers_updater_handle);
            }

            let worker_handle = tokio::spawn(async move {
                self2.queue_worker(rx2).await;
            });
            queue_tsks.push(worker_handle);

            let listen_handle = tokio::spawn(async move {
                let provider = &self3.http_provider;
                let service_index = i;
                let mut rcv_reqs: HashSet<(U256, u8)> = HashSet::new();

                let filter = Filter::new().address(service_addr);
                let mut next_block = get_latest_block_number(provider).await;

                loop {
                    match rx.try_recv() {
                        Err(broadcast::error::TryRecvError::Empty) => {}
                        _ => {
                            break;
                        }
                    }

                    let latest_block = get_latest_block_number(provider).await;

                    for bnr in next_block..=latest_block - 8 {
                        let filter2 = filter.clone().from_block(bnr);
                        let logs = get_logs(provider, filter2).await;

                        if logs.is_empty() {
                            continue;
                        }
                        for log in logs {
                            let self4 = self3.clone();
                            self4
                                .handle_log(
                                    log,
                                    service_index,
                                    &service_name,
                                    &service_addr,
                                    &service_node_addr,
                                    &mut rcv_reqs,
                                )
                                .await;
                        }
                    }
                    if latest_block - 7 > next_block {
                        next_block = latest_block - 7;
                    }
                    if self3.scan_block_interval != 0 {
                        sleep(Duration::from_secs(self3.scan_block_interval)).await;
                    }
                }
            });

            queue_tsks.push(listen_handle);
        }

        queue_tsks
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

async fn get_latest_block_number(fp: &FP) -> u64 {
    let bnr;
    loop {
        match fp.get_block_number().await {
            Ok(nr) => {
                bnr = nr;
                break;
            }
            Err(e) => {
                error!("get latest block number error: {}", e);
                sleep(Duration::from_millis(100)).await;
                continue;
            }
        }
    }

    bnr
}

async fn get_logs(fp: &FP, flt: Filter) -> Vec<Log> {
    let logs;
    loop {
        match fp.get_logs(&flt).await {
            Ok(filtered_logs) => {
                logs = filtered_logs;
                break;
            }
            Err(e) => {
                error!("get_logs error: {}", e);
                sleep(Duration::from_millis(100)).await;
                continue;
            }
        }
    }

    logs
}

pub fn get_ms_timestamp() -> u128 {
    let now = SystemTime::now();
    // Calculate the time in milliseconds since the UNIX_EPOCH
    let millis_since_epoch = now
        .duration_since(UNIX_EPOCH)
        .expect("Time went backwards")
        .as_millis();

    millis_since_epoch
}
