use alloy::{
    primitives::{address, Address},
    providers::RootProvider,
    transports::http::Http,
};
use reqwest::Client;

type HC = Http<Client>;
pub type FP = RootProvider<HC>;

pub static CHAIN_HTTP_API_END: &str =
    "https://sepolia.infura.io/v3/250605a02ea74576bb2ab22f863a0ff8";
