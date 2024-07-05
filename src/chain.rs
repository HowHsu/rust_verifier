use alloy::{
    network::{Ethereum, EthereumWallet},
    primitives::Address,
    providers::{
        fillers::{ChainIdFiller, FillProvider, GasFiller, JoinFill, NonceFiller, WalletFiller},
        Identity, Provider, ProviderBuilder, RootProvider, WsConnect,
    },
    rpc::types::{BlockNumberOrTag, Filter, Log},
    signers::local::PrivateKeySigner,
    sol,
    transports::http::Http,
};
use eyre::Result;
use futures_util::stream::StreamExt;
use reqwest::{Client, Url};

sol!(
    #[allow(missing_docs)]
    #[sol(rpc)]
    Verifier,
    "contracts/abis/verifier.json"
);

use crate::chain::Verifier::VerifierInstance;
type HC = Http<Client>;
type JF1 = JoinFill<Identity, GasFiller>;
type JF2 = JoinFill<JF1, NonceFiller>;
type JF3 = JoinFill<JF2, ChainIdFiller>;
type JF4 = JoinFill<JF3, WalletFiller<EthereumWallet>>;
type FP = FillProvider<JF4, RootProvider<HC>, HC, Ethereum>;
type VerifierContract = VerifierInstance<HC, FP>;

pub struct ChainRpc {
    _http_url: String,
    ws: WsConnect,
    pub contract: VerifierContract,
}

impl ChainRpc {
    pub fn new(ws_url: &str, http_url: &str) -> Self {
        let ws = WsConnect::new(ws_url);
        let signer: PrivateKeySigner = "".parse().unwrap();
        let wallet = EthereumWallet::from(signer);
        let http_provider = ProviderBuilder::new()
            .with_recommended_fillers()
            .wallet(wallet)
            .on_http(Url::parse(http_url).unwrap());
        let contract = Verifier::new(
            "0x4bcb0ae76f7ce023c4d6a600ac817c7ce0eeb3c8"
                .parse()
                .unwrap(),
            http_provider,
        );
        Self {
            _http_url: http_url.to_owned(),
            ws: ws,
            contract,
        }
    }

    pub async fn listen_event<F>(
        &self,
        contract_addr: Address,
        event_sig: String,
        handler: F,
    ) -> Result<()>
    where
        F: Fn(&Log),
    {
        let provider = ProviderBuilder::new().on_ws(self.ws.clone()).await?;

        let filter = Filter::new()
            .address(contract_addr)
            .event(event_sig.as_str())
            .from_block(BlockNumberOrTag::Latest);

        // Subscribe to logs.
        let sub = provider.subscribe_logs(&filter).await?;
        let mut stream = sub.into_stream();
        while let Some(log) = stream.next().await {
            handler(&log);
        }

        Ok(())
    }
}
