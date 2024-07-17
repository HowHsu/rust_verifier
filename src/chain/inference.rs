use alloy::{
    network::{Ethereum, EthereumWallet},
    providers::{
        fillers::{ChainIdFiller, FillProvider, GasFiller, JoinFill, NonceFiller, WalletFiller},
        Identity, ProviderBuilder, RootProvider, WsConnect,
    },
    pubsub::PubSubFrontend,
    signers::local::PrivateKeySigner,
    sol,
    transports::http::Http,
};
use reqwest::{Client, Url};

sol!(
    #[allow(missing_docs)]
    #[sol(rpc)]
    Inference,
    "contracts/abis/inference.json"
);

use crate::chain::inference::Inference::InferenceInstance;
type HC = Http<Client>;
type JF1 = JoinFill<Identity, GasFiller>;
type JF2 = JoinFill<JF1, NonceFiller>;
type JF3 = JoinFill<JF2, ChainIdFiller>;
type JF4 = JoinFill<JF3, WalletFiller<EthereumWallet>>;
type FP = FillProvider<JF4, RootProvider<HC>, HC, Ethereum>;
type InferenceContractHttp = InferenceInstance<HC, FP>;
type InferenceContractWs = InferenceInstance<PubSubFrontend, RootProvider<PubSubFrontend>>;

#[derive(Clone)]
pub struct InferenceCon {
    _contract_http: InferenceContractHttp,
    pub contract_ws: InferenceContractWs,
}

impl InferenceCon {
    pub async fn new(http_url: &str, ws_url: &str, contract_addr: &str) -> Self {
        let signer: PrivateKeySigner =
            "dc9b0465bf27c020013fe3208dfbe48ce5a6b84f988ad89e0fc8fbb341a721c6"
                .parse()
                .unwrap();
        let wallet = EthereumWallet::from(signer);
        let http_provider = ProviderBuilder::new()
            .with_recommended_fillers()
            .wallet(wallet)
            .on_http(Url::parse(http_url).unwrap());

        let ws = WsConnect::new(ws_url);
        let ws_provider = ProviderBuilder::new().on_ws(ws).await.unwrap();

        Self {
            _contract_http: Inference::new(contract_addr.parse().unwrap(), http_provider),
            contract_ws: Inference::new(contract_addr.parse().unwrap(), ws_provider),
        }
    }
}
