use super::utils::Vote;
use crate::node::Node;
use log::*;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

pub async fn listen_loop(node: Arc<Node>) -> tokio::io::Result<()> {
    let listener = TcpListener::bind("0.0.0.0:8080").await?;
    info!("Server listening on 8080 port");

    const sz: usize = 1000;

    loop {
        let (mut socket, addr) = listener.accept().await?;
        debug!("Accepted connection from {:?}", addr);

        let cur_node = node.clone();
        tokio::spawn(async move {
            let mut buffer = [0u8; sz];

            match socket.read(&mut buffer).await {
                Ok(n) if n > 0 => {
                    let vote: Vote = match bincode::deserialize(&buffer[..n]) {
                        Ok(v) => v,
                        Err(e) => {
                            error!("Failed to deserialize Vote: {}", e);
                            return;
                        }
                    };

                    let req_id = vote.req_id;
                    let done = cur_node.verify_con.get_request_status(req_id).await;
                    if done {
                        debug!("request {} has been done", req_id);
                        return;
                    }

                    let res = vote.res;
                    let sig = vote.signature;
                    let ver_id = vote.ver_id;
                    let inner_msg = res.to_string() + &req_id.to_string();
                    let msg = inner_msg.as_bytes();
                    let rec_addr = match sig.recover_address_from_msg(msg) {
                        Ok(addr) => addr,
                        Err(e) => {
                            error!(
                                "recover vote signature failed, ver_id: {}, req_id: {}, error: {}",
                                ver_id, req_id, e
                            );
                            return;
                        }
                    };

                    let av_set = cur_node.active_ver.read().await;
                    if av_set.get(&ver_id).unwrap().owner != rec_addr {
                        error!("verifier {}'s owner is not {}", ver_id, rec_addr);
                        return;
                    }

                    let reply = b"Message received";
                    if socket.write_all(reply).await.is_ok() {
                        debug!("Reply sent to client");
                    }
                }
                Ok(_) => warn!("Client sent an empty message"),
                Err(e) => error!("Failed to read from socket: {}", e),
            }

            if let Err(e) = socket.shutdown().await {
                error!("Failed to close connection: {}", e);
            }
        });
    }
}
