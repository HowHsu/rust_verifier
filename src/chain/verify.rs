use alloy::{
    network::{Ethereum, EthereumWallet},
    primitives::{utils::parse_ether, Address, U256},
    providers::{
        fillers::{ChainIdFiller, FillProvider, GasFiller, JoinFill, NonceFiller, WalletFiller},
        Identity, ProviderBuilder, RootProvider,
    },
    signers::local::PrivateKeySigner,
    sol,
    sol_types::{private, SolType},
    transports::http::Http,
};
use reqwest::{Client, Url};

sol!(
    #[allow(missing_docs)]
    #[sol(rpc)]
    Verify,
    "contracts/abis/verify.json"
);

use crate::chain::verify::Verify::VerifyInstance;
type HC = Http<Client>;
type JF1 = JoinFill<Identity, GasFiller>;
type JF2 = JoinFill<JF1, NonceFiller>;
type JF3 = JoinFill<JF2, ChainIdFiller>;
type JF4 = JoinFill<JF3, WalletFiller<EthereumWallet>>;
type FP = FillProvider<JF4, RootProvider<HC>, HC, Ethereum>;
type VerifyContract = VerifyInstance<HC, FP>;

#[derive(Clone)]
pub struct VerifyCon {
    contract: VerifyContract,
    signer_addr: Address,
}

impl VerifyCon {
    pub fn new(http_url: &str, _ws_url: &str, contract_addr: &str) -> Self {
        let signer: PrivateKeySigner =
            "dc9b0465bf27c020013fe3208dfbe48ce5a6b84f988ad89e0fc8fbb341a721c6"
                .parse()
                .unwrap();
        let signer_addr = signer.address();
        let wallet = EthereumWallet::from(signer);
        let http_provider = ProviderBuilder::new()
            .with_recommended_fillers()
            .wallet(wallet)
            .on_http(Url::parse(http_url).unwrap());

        Self {
            contract: Verify::new(contract_addr.parse().unwrap(), http_provider),
            signer_addr: signer_addr,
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

    pub async fn vote(&self, req_id: U256, res: bool) {
        let call_builder = self.contract.vote(req_id, res);
        let pending_tx = call_builder.send().await.unwrap();
        let _receipt = pending_tx.get_receipt().await;
    }
}
