use super::utils::{FP, HC};
use alloy::{
    primitives::{Address, U256},
    sol,
    sol_types::{private, SolType},
};

sol!(
    #[allow(missing_docs)]
    #[sol(rpc)]
    Verify,
    "contracts/abis/verify.json"
);

use crate::chain::verify::Verify::VerifyInstance;
use log::*;

type VerifyContract = VerifyInstance<HC, FP>;

#[derive(Clone)]
pub struct VerifyCon {
    contract: VerifyContract,
}

impl VerifyCon {
    pub fn new(contract_addr: &str, http_provider: FP) -> Self {
        Self {
            contract: Verify::new(contract_addr.parse().unwrap(), http_provider),
        }
    }

    async fn get_all_services(
        &self,
    ) -> private::Vec<<Verify::VerifiedService as SolType>::RustType> {
        let Verify::getAllServicesReturn { _0 } =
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

    pub async fn vote(&self, ver_id: U256, req_id: U256, res: bool) {
        let call_builder = self.contract.vote(ver_id, req_id, res).gas(1000000);
        let pending_tx = call_builder.send().await.unwrap();
        let receipt = pending_tx.get_receipt().await;
        info!("vote tx receipt: {:?}", receipt);
    }
}
