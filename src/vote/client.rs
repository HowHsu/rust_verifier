use super::utils::Vote;
use alloy::{
    primitives::U256,
    signers::{local::PrivateKeySigner, Signer},
};
use bincode;
use std::error::Error;
use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;

pub async fn send_vote(
    target: &str,
    res: bool,
    req_id: U256,
    signer: &PrivateKeySigner,
    ver_id: U256,
) -> Result<(), Box<dyn Error>> {
    let mut stream = TcpStream::connect(target).await?;
    let signature = signer
        .sign_message((res.to_string() + &req_id.to_string()).as_bytes())
        .await?;

    let vote = Vote {
        res,
        req_id,
        signature,
        ver_id,
    };

    let encoded: Vec<u8> = bincode::serialize(&vote)?;

    stream.write_all(&encoded).await?;

    Ok(())
}
