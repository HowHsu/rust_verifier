use super::node::ServiceNodeCall;
use alloy::{
    network::{Ethereum, EthereumWallet},
    primitives::{Address, U256},
    providers::{
        fillers::{
            BlobGasFiller, ChainIdFiller, FillProvider, GasFiller, JoinFill, NonceFiller,
            WalletFiller,
        },
        Identity, ProviderBuilder, RootProvider,
    },
    signers::local::PrivateKeySigner,
    transports::http::Http,
};
use anyhow::Result;
use reqwest::{Client, Url};

type JF1 = JoinFill<NonceFiller, ChainIdFiller>;
type JF2 = JoinFill<BlobGasFiller, JF1>;
type JF3 = JoinFill<GasFiller, JF2>;
type JF4 = JoinFill<Identity, JF3>;
type WF = WalletFiller<EthereumWallet>;
type JF5 = JoinFill<JF4, WF>;
pub type HC = Http<Client>;
type RP = RootProvider<HC>;
pub type FP = FillProvider<JF5, RP, HC, Ethereum>;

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

pub async fn verify_verifier_id(
    verifier_id_str: String,
    seckey: String,
    service_node_call: ServiceNodeCall,
    verifier_node_contract_addr: Address,
) -> (bool, Option<U256>) {
    let verifier_id = U256::from(verifier_id_str.parse::<u128>().unwrap());
    let signer: PrivateKeySigner = seckey.parse().unwrap();
    let owner_addr = signer.address();
    let addr_valid = service_node_call
        .is_nodeid_valid(verifier_node_contract_addr, verifier_id, owner_addr)
        .await;

    if addr_valid {
        (true, Some(verifier_id))
    } else {
        (false, None)
    }
}

pub async fn register_verifier_node(
    service_node_call: ServiceNodeCall,
    ver_node_contract_addr: Address,
    name: String,
    bio: String,
    url: String,
    value: U256,
) -> Result<U256> {
    service_node_call
        .register(ver_node_contract_addr, name, bio, url, value)
        .await
}
