use alloy::{
    primitives::Address,
    providers::{Provider, ProviderBuilder, RootProvider, WsConnect},
    rpc::types::{BlockNumberOrTag, Filter, Log},
    transports::http::Http,
};
use eyre::Result;
use futures_util::stream::StreamExt;
use reqwest::Client;
use tokio::sync::broadcast;

type HC = Http<Client>;
pub type FP = RootProvider<HC>;

pub async fn get_provider(ws_url: &str) {
    let ws = WsConnect::new(ws_url);

    ProviderBuilder::new().on_ws(ws).await.unwrap();
}

pub async fn listen_event<F>(
    ws: WsConnect,
    contract_addr: Address,
    event_sig: String,
    handler: F,
    rx: &mut broadcast::Receiver<()>,
) -> Result<()>
where
    F: Fn(&Log),
{
    let provider = ProviderBuilder::new().on_ws(ws).await?;

    let filter = Filter::new()
        .address(contract_addr)
        .event(event_sig.as_str())
        .from_block(BlockNumberOrTag::Latest);

    // Subscribe to logs.
    let sub = provider.subscribe_logs(&filter).await?;
    let mut stream = sub.into_stream();
    loop {
        tokio::select! {
            _ = rx.recv() => {
                break;
            },
            Some(log) = stream.next() => {
                handler(&log);
            }
        }
    }

    Ok(())
}
