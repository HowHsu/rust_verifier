use alloy::{
    network::{Ethereum, EthereumWallet},
    primitives::{utils::parse_ether, U256},
    providers::{
        fillers::{ChainIdFiller, FillProvider, GasFiller, JoinFill, NonceFiller, WalletFiller},
        Identity, ProviderBuilder, RootProvider, WsConnect,
    },
    signers::local::PrivateKeySigner,
    sol,
    transports::http::Http,
};
use reqwest::{Client, Url};

sol!(
    #[allow(missing_docs)]
    #[sol(rpc)]
    Verifier,
    "contracts/abis/verifier.json"
);

use crate::chain::verifier::Verifier::VerifierInstance;
type HC = Http<Client>;
type JF1 = JoinFill<Identity, GasFiller>;
type JF2 = JoinFill<JF1, NonceFiller>;
type JF3 = JoinFill<JF2, ChainIdFiller>;
type JF4 = JoinFill<JF3, WalletFiller<EthereumWallet>>;
type FP = FillProvider<JF4, RootProvider<HC>, HC, Ethereum>;
type VerifierContract = VerifierInstance<HC, FP>;

#[derive(Clone)]
pub struct VerifierCon {
    ws: WsConnect,
    contract: VerifierContract,
}

impl VerifierCon {
    pub fn new(http_url: &str, ws_url: &str, contract_addr: &str) -> Self {
        let ws = WsConnect::new(ws_url);
        let signer: PrivateKeySigner = "".parse().unwrap();
        let wallet = EthereumWallet::from(signer);
        let http_provider = ProviderBuilder::new()
            .with_recommended_fillers()
            .wallet(wallet)
            .on_http(Url::parse(http_url).unwrap());

        Self {
            ws: ws,
            contract: Verifier::new(contract_addr.parse().unwrap(), http_provider),
        }
    }

    pub async fn stake(&self, nr_token: &str) {
        let call_builder = self
            .contract
            .stakeVerifiers()
            .value(parse_ether(nr_token).unwrap());
        let pending_tx = call_builder.send().await.unwrap();
        let _receipt = pending_tx.get_receipt().await;
    }

    pub async fn withdraw() {}

    pub async fn vote(&self, req_id: U256, res: bool) {
        let call_builder = self.contract.vote(req_id, res);
        let pending_tx = call_builder.send().await.unwrap();
        let _receipt = pending_tx.get_receipt().await;
    }
}
