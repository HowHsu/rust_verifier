use super::utils::listen_event;
use alloy::{
    network::{Ethereum, EthereumWallet},
    primitives::{address, Address},
    providers::{
        fillers::{ChainIdFiller, FillProvider, GasFiller, JoinFill, NonceFiller, WalletFiller},
        Identity, ProviderBuilder, RootProvider, WsConnect,
    },
    rpc::types::Log,
    signers::local::PrivateKeySigner,
    sol,
    transports::http::Http,
};
use anyhow::{anyhow, Result};
use reqwest::{Client, Url};
use tokio::sync::broadcast;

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
type InferenceContract = InferenceInstance<HC, FP>;

#[derive(Clone)]
pub struct InferenceCon {
    ws: WsConnect,
    addr: Address,
    _contract: InferenceContract,
}

impl InferenceCon {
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
            addr: contract_addr.parse().unwrap(),
            _contract: Inference::new(contract_addr.parse().unwrap(), http_provider),
        }
    }

    pub async fn listen_infer_done<F>(
        &self,
        handler: F,
        rx: &mut broadcast::Receiver<()>,
    ) -> Result<()>
    where
        F: Fn(&Log),
    {
        let ev_sig = "InferenceDone()";
        listen_event(self.ws.clone(), self.addr, ev_sig.to_owned(), handler, rx)
            .await
            .map_err(|e| anyhow!("listen_event: {:?}", e))?;

        Ok(())
    }
}
