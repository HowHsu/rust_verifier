use super::node::ServiceNodeCall;
use alloy::{
    network::{Ethereum, EthereumWallet},
    primitives::U256,
    providers::{
        fillers::{ChainIdFiller, FillProvider, GasFiller, JoinFill, NonceFiller, WalletFiller},
        Identity, ProviderBuilder, RootProvider, WsConnect,
    },
    pubsub::PubSubFrontend,
    signers::local::PrivateKeySigner,
    transports::http::Http,
};
use anyhow::Result;
use reqwest::{Client, Url};

type JF1 = JoinFill<Identity, GasFiller>;
type JF2 = JoinFill<JF1, NonceFiller>;
type JF3 = JoinFill<JF2, ChainIdFiller>;
type JF4 = JoinFill<JF3, WalletFiller<EthereumWallet>>;
pub type HC = Http<Client>;
type RP = RootProvider<HC>;
pub type WP = RootProvider<PubSubFrontend>;
pub type FP = FillProvider<JF4, RP, HC, Ethereum>;

pub fn create_http_provider(seckey: String, http_url: &str) -> FP {
    let signer: PrivateKeySigner = seckey.parse().unwrap();
    let _signer_addr = signer.address();
    let wallet = EthereumWallet::from(signer);
    let http_provider = ProviderBuilder::new()
        .with_recommended_fillers()
        .wallet(wallet)
        .on_http(Url::parse(http_url).unwrap());

    http_provider
}

pub async fn create_ws_provider(ws_url: String) -> WP {
    let ws = WsConnect::new(ws_url.clone());
    let provider = ProviderBuilder::new().on_ws(ws).await.unwrap();

    provider
}

pub async fn verify_verifier_id(
    ver_id_str: String,
    seckey: String,
    service_node_call: ServiceNodeCall,
    verifier_node_contract_addr: String,
) -> (bool, Option<U256>) {
    let verifier_id = U256::from(ver_id_str.parse::<u128>().unwrap());
    let signer: PrivateKeySigner = seckey.parse().unwrap();
    let owner_addr = signer.address();
    let addr_valid = service_node_call
        .is_nodeid_valid(
            verifier_node_contract_addr.parse().unwrap(),
            verifier_id,
            owner_addr,
        )
        .await;

    if addr_valid {
        (true, Some(verifier_id))
    } else {
        (false, None)
    }
}

pub async fn register_verifier_node(
    service_node_call: ServiceNodeCall,
    ver_node_contract_addr: String,
    name: String,
    bio: String,
    url: String,
    value: U256,
) -> Result<U256> {
    service_node_call
        .register(
            ver_node_contract_addr.parse().unwrap(),
            name,
            bio,
            url,
            value,
        )
        .await
}
