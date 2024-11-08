use super::utils::{FP, HC};
use crate::node::{get_ms_timestamp, ReqMap};
use alloy::{
    contract::Error,
    primitives::{Address, U256},
    sol,
    sol_types::{private, SolType},
    transports::TransportError,
};
use log::*;
use tokio::time::{sleep, Duration};

sol!(
    #[allow(missing_docs)]
    #[sol(rpc)]
    Verifier,
    "contracts/abis/Verifier.json"
);

use crate::chain::verify::Verifier::VerifierInstance;

type VerifierContract = VerifierInstance<HC, FP>;

#[derive(Clone)]
pub struct VerifierCon {
    contract: VerifierContract,
}

impl VerifierCon {
    pub fn new(contract_addr: Address, http_provider: FP) -> Self {
        Self {
            contract: Verifier::new(contract_addr, http_provider),
        }
    }

    pub fn get_con_addr(&self) -> Address {
        *self.contract.address()
    }

    pub async fn get_request_status(&self, id: U256) -> bool {
        let Verifier::getRequestStatusReturn { _0 } =
            self.contract.getRequestStatus(id).call().await.unwrap();

        _0
    }

    async fn get_all_services(
        &self,
    ) -> private::Vec<<Verifier::VerifiedService as SolType>::RustType> {
        let Verifier::getAllServicesReturn { _0 } =
            self.contract.getAllServices().call().await.unwrap();

        _0
    }

    pub async fn get_all_service_addr_and_name(&self) -> Vec<(String, Address, Address)> {
        let res = self.get_all_services().await;
        let mut ser_addrs: Vec<(String, Address, Address)> = vec![];
        for ser in res {
            ser_addrs.push((ser.name, ser.serviceAddr, ser.serviceNodeAddr));
        }

        ser_addrs
    }

    pub async fn vote(&self, ver_id: U256, req_id: U256, res: bool, reqs: ReqMap) {
        let call_builder = self.contract.vote(ver_id, req_id, res).gas(1000000);
        loop {
            match call_builder.send().await {
                Ok(tx) => {
                    {
                        let mut wreqs = reqs.write().await;
                        let req = wreqs.get_mut(&req_id).unwrap();
                        req.vote_sent_time = get_ms_timestamp();
                    }

                    let receipt = tx.get_receipt().await;

                    {
                        let mut wreqs = reqs.write().await;
                        let req = wreqs.get_mut(&req_id).unwrap();
                        req.vote_onchain_time = get_ms_timestamp();
                    }

                    info!("vote tx receipt: {:?}", receipt);
                    cal_latency(req_id, reqs.clone()).await;
                    return;
                }
                Err(e) => match e {
                    Error::TransportError(TransportError::ErrorResp(ref error_payload)) => {
                        let code = error_payload.code;
                        if code != -32603 {
                            error!("send vote tx: got error: {}", e);
                            return;
                        } else {
                            sleep(Duration::from_secs(2)).await;
                            info!("send vote tx: the previous one hasnt been onchain, trying again...");
                        }
                    }
                    _ => {
                        error!("send vote tx: An unexpected error occurred: {:?}", e);
                        return;
                    }
                },
            }
        }
    }
}

async fn cal_latency(req_id: U256, reqs: ReqMap) {
    let (rt, it, vst, vot) = {
        let wreqs = reqs.read().await;
        let req = wreqs.get(&req_id).unwrap();
        (
            req.received_time,
            req.inference_done_time,
            req.vote_sent_time,
            req.vote_onchain_time,
        )
    };

    info!("latency of request: {}", req_id);
    info!("\trequest onchain --> inference done: {} ms", it - rt);
    info!("\tinference done --> vote sent: {} ms", vst - it);
    info!("\tvote sent --> vote onchain: {} ms", vot - vst);
    info!("\ttotal latency: {} ms", vot - rt);
}
