use crate::node::Node;
use log::*;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

pub async fn listen_loop(node: Arc<Node>) -> tokio::io::Result<()> {
    let listener = TcpListener::bind("0.0.0.0:8080").await?;
    info!("Server listening on 8080 port");

    loop {
        let (mut socket, addr) = listener.accept().await?;
        debug!("Accepted connection from {:?}", addr);

        tokio::spawn(async move {
            let mut buffer = [0u8; 1024];

            match socket.read(&mut buffer).await {
                Ok(n) if n > 0 => {
                    let received_msg = String::from_utf8_lossy(&buffer[..n]);
                    debug!("Received from client: {}", received_msg);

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
