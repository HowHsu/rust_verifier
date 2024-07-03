use alloy::{
    primitives::Address,
    providers::{ProviderBuilder, Provider, WsConnect},
    rpc::types::{Log, BlockNumberOrTag, Filter}
};
use eyre::Result;
use futures_util::stream::StreamExt;

pub struct ChainRpc {
	url: String,
	ws: WsConnect,
}

impl ChainRpc {
	pub fn new(rpc_url: &str) -> Self {
		let ws = WsConnect::new(rpc_url);

        println!("ws: {:?}", ws);
		Self {
			url: rpc_url.to_owned(),
			ws: ws,
		}
	}

	pub async fn listen_event<F>(&self, contract_addr: Address, event_sig: String, handler: F) -> Result<()>
    where
        F: Fn(&Log)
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
			println!("Uniswap token logs: {log:?}");
		}

        Ok(())
	}
}

